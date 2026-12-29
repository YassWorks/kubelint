use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;

use kubelint_source::{TextRange, TextSize};
use saphyr_parser::{Event, Parser, ScalarStyle as SaphyrStyle, Span, Tag};

use crate::comments::{self, Comment, inside_range, to_size};
use crate::limits::{AliasBudget, MAX_DEPTH};
use crate::merge;
use crate::placeholder::has_placeholder;
use crate::quoted;
use crate::{Document, Entry, Node, NodeKind, ResolvedScalar, Scalar, ScalarStyle, ScalarTag};

/// The least number of bytes a probe looks ahead (see [`Rejected::with_later`]).
const MIN_LOOKAHEAD: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// What went wrong, as reported by the parser.
    pub message: String,
    /// Always empty: it marks a position, not a span.
    pub range: TextRange,
    pub kind: ParseErrorKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseErrorKind {
    /// The document is malformed.
    Syntax,
    /// The document is over a limit `kubectl` enforces (aliases, nesting).
    Limit,
    /// The text of a scalar does not match its tag, such as `!!int abc`.
    Tag,
}

/// The result of [`parse`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Parse {
    /// Completed documents in source order.
    pub documents: Vec<Document>,
    /// Syntax errors in source order, at most one per broken document.
    pub errors: Vec<ParseError>,
    /// Comments in source order. Comments between a syntax error and the next document
    /// marker are missing: there a `#` could be inside a scalar the parser never reported.
    pub comments: Vec<Comment>,
    /// The ranges of the anchored nodes that an alias (a `<<` value included) copies,
    /// sorted. A copy keeps its anchor's range, so an edit there changes every copy.
    pub aliased: Vec<TextRange>,
}

/// Parses a YAML stream into documents.
///
/// A syntax error drops the document that contains it. Parsing resumes at the next
/// document marker (`---` at the start of a line), so a file with one broken document
/// still gets its other documents linted. A marker at column 0 always starts a new
/// document in YAML, even inside a block or quoted scalar, which makes this safe.
///
/// ```
/// let parse = kubelint_yaml::parse("a: 1\n---\nb: 2\n");
/// assert_eq!(parse.documents.len(), 2);
/// assert!(parse.errors.is_empty());
///
/// let parse = kubelint_yaml::parse("a: [1\n---\nb: 2\n");
/// assert_eq!(parse.errors.len(), 1);
/// assert_eq!(parse.documents.len(), 1);
///
/// let parse = kubelint_yaml::parse("a: '#1' # note\n");
/// assert_eq!(parse.comments.len(), 1);
/// assert_eq!(parse.comments[0].text, " note");
/// ```
pub fn parse(text: &str) -> Parse {
    let mut out = Parse::default();
    let mut base = 0;
    while let Some(segment) = text.get(base..) {
        let part = parse_segment(segment);
        let delta = TextSize::new(u32::try_from(base).unwrap_or(u32::MAX));
        let error_at = part
            .errors
            .first()
            .map(|e| base + usize::from(e.range.start()));
        out.documents
            .extend(part.documents.into_iter().map(|d| d.shifted(delta)));
        out.errors
            .extend(part.errors.into_iter().map(|e| ParseError {
                message: e.message,
                range: e.range + delta,
                kind: e.kind,
            }));
        out.comments
            .extend(part.comments.into_iter().map(|c| Comment {
                range: c.range + delta,
                text: c.text,
            }));
        out.aliased
            .extend(part.aliased.into_iter().map(|range| range + delta));
        match error_at.and_then(|at| next_document_marker(text, base, at)) {
            Some(next) => base = next,
            None => break,
        }
    }
    // An error on the line of a `---`, after it, is found again by the parse that resumes
    // at that `---`.
    out.errors.dedup();
    out
}

/// The byte offset of the first document marker (`---` at the start of a line, followed
/// by whitespace or the end of the text) after `base`, starting with the line that
/// contains `offset`. The parser often reports an error at the marker that ends the broken
/// document, so that line counts too.
fn next_document_marker(text: &str, base: usize, offset: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let offset = offset.min(bytes.len());
    let mut line_start = bytes[..offset]
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |i| i + 1);
    loop {
        let rest = &bytes[line_start..];
        let is_marker = rest.starts_with(b"---")
            && rest
                .get(3)
                .is_none_or(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'));
        if is_marker && line_start > base {
            return Some(line_start);
        }
        line_start += rest.iter().position(|&b| b == b'\n')? + 1;
    }
}

/// Parses `text` until the end or its first syntax error. Where the parser rejects what
/// `kubectl` accepts (see [`Rejected`]), the text is rewritten, byte for byte, and parsed
/// again.
fn parse_segment(text: &str) -> Parse {
    let offsets = ByteOffsets::new(text);
    let mut patched = Cow::Borrowed(text);
    let mut rewritten = Vec::new();
    loop {
        let out = parse_attempt(&patched, &offsets, &rewritten).parse;
        let error = out.errors.first();
        let Some(rejected) =
            error.and_then(|e| Rejected::from_error(e, &patched, &offsets, &rewritten))
        else {
            return out;
        };
        rejected.rewrite(patched.to_mut(), "\\a");
        rewritten.extend(rejected.escapes);
        debug_assert!(rewritten.is_sorted(), "later places come later");
    }
}

/// What `saphyr-parser` rejects and `kubectl` accepts, in source order.
struct Rejected {
    /// The tabs between a mapping's `:` and its value.
    tabs: Vec<Range<usize>>,
    /// The offsets of `\'` escapes in double-quoted scalars.
    escapes: Vec<usize>,
}

impl Rejected {
    /// What `error` is about, and what the parser would reject in the text after it.
    fn from_error(
        error: &ParseError,
        text: &str,
        offsets: &ByteOffsets,
        rewritten: &[usize],
    ) -> Option<Self> {
        Some(Self::at(text, error)?.with_later(text, offsets, rewritten))
    }

    /// The run of tabs or the escapes of the scalar that `error` is about.
    fn at(text: &str, error: &ParseError) -> Option<Self> {
        let at = usize::from(error.range.start());
        if let Some(run) = tabs_after_colon(text, at, &error.message) {
            return Some(Self {
                tabs: vec![run],
                escapes: Vec::new(),
            });
        }
        if text.as_bytes().get(at) != Some(&b'"') {
            return None;
        }
        let (_, escapes) = quoted::scan(text, at)?;
        (!escapes.is_empty()).then_some(Self {
            tabs: Vec::new(),
            escapes,
        })
    }

    /// Every place that the parser would reject in some context.
    fn candidates(text: &str) -> Self {
        let bytes = text.as_bytes();
        let tabs = text.match_indices(':').filter_map(|(colon, _)| {
            let start = colon + 1;
            let end = start + bytes[start..].iter().take_while(|&&b| b == b'\t').count();
            let rejected = bytes
                .get(end)
                .is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
            (end > start && rejected).then_some(start..end)
        });
        let escapes = text.match_indices("\\'").map(|(at, _)| at).filter(|&at| {
            let backslashes = bytes[..=at].iter().rev().take_while(|&&b| b == b'\\');
            backslashes.count() % 2 == 1
        });
        Self {
            tabs: tabs.collect(),
            escapes: escapes.collect(),
        }
    }

    /// Adds the places a probe parse finds in the lines that follow, as many bytes as come
    /// before them. In the probe, `^'` keeps every scalar as long as `\'` does.
    fn with_later(mut self, text: &str, offsets: &ByteOffsets, rewritten: &[usize]) -> Self {
        let tabs_end = self.tabs.last().map_or(0, |run| run.end);
        let from = self.escapes.last().map_or(tabs_end, |at| at + 2);
        let until = text.len().min(from + from.max(MIN_LOOKAHEAD));
        let line_end = text.as_bytes()[until..].iter().position(|&b| b == b'\n');
        let text = &text[..line_end.map_or(text.len(), |i| until + i + 1)];
        let end = non_ascii_directive(text).unwrap_or(text.len());
        if end < from {
            return self;
        }
        let text = &text[..end];
        let mut later = Self::candidates(text);
        let mut probe = text.to_owned();
        later.rewrite(&mut probe, "^'");
        later.tabs.retain(|run| run.start >= from);
        later.escapes.retain(|&at| at >= from);
        if later.tabs.is_empty() && later.escapes.is_empty() {
            return self;
        }
        let mut attempt = parse_attempt(&probe, offsets, rewritten);
        if let Some(error) = attempt.parse.errors.first() {
            // `saphyr-parser` reads a flow collection that may be a key to its end before it
            // reports the scalars in it, and reports none when it finds an error there.
            let end = usize::from(error.range.start());
            attempt = parse_attempt(&probe[..end], offsets, rewritten);
        }
        // The value after rejected tabs is a plain scalar.
        let starts_scalar = |at| {
            let start = |r: &TextRange| r.start();
            attempt.scalars.binary_search_by_key(&to_size(at), start)
        };
        let tabs = later.tabs.into_iter();
        self.tabs
            .extend(tabs.filter(|run| starts_scalar(run.end).is_ok()));
        let escapes = later.escapes.into_iter();
        self.escapes
            .extend(escapes.filter(|&at| inside_range(&attempt.double_quoted, at)));
        self
    }

    /// Writes a space over each tab and `escape`, two bytes, over each `\'`.
    fn rewrite(&self, text: &mut String, escape: &str) {
        for run in &self.tabs {
            text.replace_range(run.clone(), &" ".repeat(run.len()));
        }
        for &at in &self.escapes {
            text.replace_range(at..at + 2, escape);
        }
    }
}

/// The tabs that end at `at`, when they follow a `:` and the parser rejected them.
/// `saphyr-parser` refuses tabs alone between a mapping's `:` and a value starting with
/// an ASCII letter, a digit, `-` or `_` (`name:\tweb`), which YAML 1.2 allows as
/// separation and `kubectl` accepts.
fn tabs_after_colon(text: &str, at: usize, message: &str) -> Option<Range<usize>> {
    if message != "':' must be followed by a valid YAML whitespace" {
        return None;
    }
    let before = text.get(..at)?;
    let start = before.trim_end_matches('\t').len();
    (start < at && before[..start].ends_with(':')).then_some(start..at)
}

/// The start of the first line that may be a directive with non-ASCII text. `saphyr-parser`
/// counts the bytes of a directive as characters, so every later position is wrong.
fn non_ascii_directive(text: &str) -> Option<usize> {
    let mut signs = text.match_indices('%').map(|(at, _)| text.split_at(at));
    let (before, _) = signs.find(|(before, line)| {
        let mut line = line.bytes().take_while(|b| !matches!(b, b'\n' | b'\r'));
        (before.is_empty() || before.ends_with(['\n', '\r', '\u{feff}']))
            && !line.all(|b| b.is_ascii())
    })?;
    Some(before.len())
}

struct Attempt {
    parse: Parse,
    scalars: Vec<TextRange>,
    double_quoted: Vec<TextRange>,
}

fn parse_attempt(text: &str, offsets: &ByteOffsets, rewritten: &[usize]) -> Attempt {
    let mut builder = Builder::new(text, offsets, rewritten);
    let mut out = Parse::default();
    let mut limit = TextSize::new(u32::try_from(text.len()).unwrap_or(u32::MAX));
    for item in Parser::new_from_str(text) {
        match item {
            Ok((event, span)) => match builder.event(event, span) {
                Ok(doc) => out.documents.extend(doc),
                Err(stop) => {
                    out.errors.push(ParseError {
                        message: stop.message,
                        range: TextRange::empty(stop.at),
                        kind: stop.kind,
                    });
                    limit = stop.at;
                    break;
                }
            },
            Err(err) => {
                let at = offsets.get(err.marker().index());
                out.errors.push(ParseError {
                    message: err.info().to_owned(),
                    range: TextRange::empty(at),
                    kind: ParseErrorKind::Syntax,
                });
                limit = at;
                break;
            }
        }
    }
    out.comments = comments::extract(text, &mut builder.scalars, limit);
    builder
        .aliased
        .sort_unstable_by_key(|r| (r.start(), r.end()));
    builder.aliased.dedup();
    out.aliased = builder.aliased;
    Attempt {
        parse: out,
        scalars: builder.scalars,
        double_quoted: builder.double_quoted,
    }
}

/// Maps character indices (what `saphyr-parser` reports) to byte offsets.
struct ByteOffsets {
    /// `None` when the text is ASCII and indices already are byte offsets.
    table: Option<Vec<u32>>,
    len: u32,
}

impl ByteOffsets {
    fn new(text: &str) -> Self {
        let len = u32::try_from(text.len()).unwrap_or(u32::MAX);
        let table = (!text.is_ascii()).then(|| {
            text.char_indices()
                .map(|(i, _)| u32::try_from(i).unwrap_or(u32::MAX))
                .chain(std::iter::once(len))
                .collect()
        });
        Self { table, len }
    }

    /// Out-of-range indices clamp to the end.
    fn get(&self, char_index: usize) -> TextSize {
        let byte = match &self.table {
            None => u32::try_from(char_index).unwrap_or(u32::MAX).min(self.len),
            Some(t) => t.get(char_index).copied().unwrap_or(self.len),
        };
        TextSize::new(byte)
    }

    fn range(&self, span: Span) -> TextRange {
        let start = self.get(span.start.index());
        let end = self.get(span.end.index()).max(start);
        TextRange::new(start, end)
    }
}

/// Why a document stopped, and where.
struct Stop {
    message: String,
    at: TextSize,
    kind: ParseErrorKind,
}

fn at(offset: TextSize) -> impl Fn(&'static str) -> Stop {
    move |message| Stop {
        message: message.to_owned(),
        at: offset,
        kind: ParseErrorKind::Limit,
    }
}

fn too_deep(offset: TextSize) -> Stop {
    Stop {
        message: format!("nesting is deeper than {MAX_DEPTH} levels"),
        at: offset,
        kind: ParseErrorKind::Limit,
    }
}

fn bad_merge(offset: TextSize) -> Stop {
    Stop {
        message: "a merge key needs a mapping or a list of mappings".to_owned(),
        at: offset,
        kind: ParseErrorKind::Syntax,
    }
}

fn bad_tag(offset: TextSize, tag: &str) -> Stop {
    Stop {
        message: format!("the text does not match its `!!{tag}` tag"),
        at: offset,
        kind: ParseErrorKind::Tag,
    }
}

#[derive(Clone, Copy)]
struct Counted {
    /// The decoder's visit count before the collection's own visit.
    from: u64,
    height: usize,
    /// The collection is a `<<` value or an item of one: a merge adds no JSON level.
    merged: bool,
}

enum Frame {
    Seq {
        flow: bool,
        start: TextSize,
        anchor: usize,
        items: Vec<Node>,
        /// What the items cover where they were written.
        written: Option<TextRange>,
    },
    Map {
        flow: bool,
        start: TextSize,
        anchor: usize,
        entries: Vec<Entry>,
        key: Option<Node>,
        /// The pending key is `<<`, which `go-yaml` does not visit.
        merge: bool,
        /// Indices in `entries` of the `<<` entries, each with where its value was written.
        merges: Vec<(usize, TextRange)>,
        /// What the keys and values cover where they were written.
        written: Option<TextRange>,
    },
}

struct Anchored {
    node: Node,
    weight: u64,
    height: usize,
}

struct Builder<'a> {
    text: &'a str,
    offsets: &'a ByteOffsets,
    stack: Vec<Frame>,
    root: Option<Node>,
    doc_range: TextRange,
    anchors: HashMap<usize, Anchored>,
    budget: AliasBudget,
    /// One entry per open collection of `stack`.
    counted: Vec<Counted>,
    /// Open collections that add a nesting level.
    depth: usize,
    /// Ranges of every scalar seen so far, for comment extraction.
    scalars: Vec<TextRange>,
    /// The double-quoted ones of `scalars`, in source order.
    double_quoted: Vec<TextRange>,
    /// Sorted offsets of the `\'` escapes rewritten before parsing.
    rewritten: &'a [usize],
    aliased: Vec<TextRange>,
}

impl<'a> Builder<'a> {
    fn new(text: &'a str, offsets: &'a ByteOffsets, rewritten: &'a [usize]) -> Self {
        Self {
            text,
            offsets,
            stack: Vec::new(),
            root: None,
            doc_range: TextRange::default(),
            anchors: HashMap::new(),
            budget: AliasBudget::default(),
            counted: Vec::new(),
            depth: 0,
            scalars: Vec::new(),
            double_quoted: Vec::new(),
            rewritten,
            aliased: Vec::new(),
        }
    }

    /// Feeds one event; returns a document when it ends, or why the document stopped.
    fn event(&mut self, event: Event<'_>, span: Span) -> Result<Option<Document>, Stop> {
        let range = self.offsets.range(span);
        match event {
            Event::DocumentStart(_) => {
                self.stack.clear();
                self.anchors.clear();
                self.counted.clear();
                self.depth = 0;
                self.budget = AliasBudget::default();
                self.budget.visit().map_err(at(range.start()))?;
                self.root = None;
                self.doc_range = range;
            }
            Event::DocumentEnd => {
                let root = self.root.take();
                let end = root
                    .as_ref()
                    .map_or(self.doc_range.end(), |r| r.range.end());
                let range = TextRange::new(self.doc_range.start(), end.max(self.doc_range.start()));
                return Ok(Some(Document { root, range }));
            }
            Event::Scalar(value, style, anchor, tag) => {
                let start = if anchor == 0 && tag.is_none() {
                    range.start()
                } else if style == SaphyrStyle::Plain && value.is_empty() {
                    // The span covers only the anchor and the tag.
                    range.end()
                } else {
                    self.skip_properties(range.start())
                };
                let end = match style {
                    SaphyrStyle::SingleQuoted | SaphyrStyle::DoubleQuoted => {
                        quoted::scan(self.text, usize::from(start)).map(|(end, _)| to_size(end))
                    }
                    // The span of a missing value can cover the next token (`{a}`).
                    SaphyrStyle::Plain if value.is_empty() => Some(start),
                    _ => None,
                };
                let range = TextRange::new(start, end.unwrap_or(range.end()).max(start));
                let value = if style == SaphyrStyle::DoubleQuoted
                    && self
                        .rewritten
                        .get(self.rewritten.partition_point(|&at| to_size(at) < start))
                        .is_some_and(|&at| range.contains(to_size(at)))
                {
                    let raw = &self.text[range];
                    quoted::restore(&value, raw, usize::from(start), self.rewritten).into()
                } else {
                    value
                };
                self.scalars.push(range);
                if style == SaphyrStyle::DoubleQuoted {
                    self.double_quoted.push(range);
                }
                let before = self.budget.visits();
                if !self.take_merge_key(style, &value, tag.as_deref()) {
                    self.budget.visit().map_err(at(range.start()))?;
                }
                let node = leaf(value.into_owned(), style, tag.as_deref(), range)?;
                let written = node.range;
                self.finish(node, anchor, self.budget.visits() - before, 0, written);
            }
            Event::Alias(id) => self.alias(id, range)?,
            Event::SequenceStart(anchor, tag) => {
                let flow = self.is_flow(range.start(), anchor, tag.is_some());
                self.open(range.start(), self.merge_value())?;
                self.stack.push(Frame::Seq {
                    flow: flow.is_some(),
                    start: flow.unwrap_or(range.start()),
                    anchor,
                    items: Vec::new(),
                    written: None,
                });
            }
            Event::MappingStart(anchor, tag) => {
                let flow = self.is_flow(range.start(), anchor, tag.is_some());
                self.open(range.start(), false)?;
                self.stack.push(Frame::Map {
                    flow: flow.is_some(),
                    start: flow.unwrap_or(range.start()),
                    anchor,
                    entries: Vec::new(),
                    key: None,
                    merge: false,
                    merges: Vec::new(),
                    written: None,
                });
            }
            Event::SequenceEnd | Event::MappingEnd => self.close_collection(range.end())?,
            Event::StreamStart | Event::StreamEnd | Event::Nothing => {}
        }
        Ok(None)
    }

    /// Expands an alias after checking it against the limits, so an expansion that is too
    /// big or too deep is never cloned.
    fn alias(&mut self, id: usize, range: TextRange) -> Result<(), Stop> {
        let (offset, merged) = (range.start(), self.in_merge());
        let before = self.budget.visits();
        self.budget.visit().map_err(at(offset))?;
        let target = self.anchors.get(&id);
        let (weight, height) = target.map_or((0, 0), |a| (a.weight, a.height));
        self.budget.expand(weight).map_err(at(offset))?;
        let height = height.saturating_sub(usize::from(merged));
        if self.depth + height > MAX_DEPTH {
            return Err(too_deep(offset));
        }
        let node = target.map_or(
            Node {
                kind: NodeKind::Null,
                range,
            },
            |a| a.node.clone(),
        );
        if target.is_some() {
            self.aliased.push(node.range);
        }
        self.finish(node, 0, self.budget.visits() - before, height, range);
        Ok(())
    }

    fn close_collection(&mut self, end: TextSize) -> Result<(), Stop> {
        if let (Some(frame), Some(counted)) = (self.stack.pop(), self.counted.pop()) {
            let (node, anchor, written) = close(frame, end)?;
            let weight = self.budget.visits() - counted.from;
            let level = usize::from(!counted.merged);
            self.depth -= level;
            self.finish(node, anchor, weight, counted.height + level, written);
        }
        Ok(())
    }

    /// Counts a collection's visit and nesting. `skipped` is a `<<` sequence: `go-yaml`
    /// merges its items and does not visit it.
    fn open(&mut self, offset: TextSize, skipped: bool) -> Result<(), Stop> {
        let (from, merged) = (self.budget.visits(), self.in_merge());
        if !skipped {
            self.budget.visit().map_err(at(offset))?;
        }
        if !merged {
            if self.depth >= MAX_DEPTH {
                return Err(too_deep(offset));
            }
            self.depth += 1;
        }
        self.counted.push(Counted {
            from,
            height: 0,
            merged,
        });
        Ok(())
    }

    /// Whether the scalar is a `<<` key, which `go-yaml` merges and does not visit. Like
    /// its `isMerge`, a plain `<<` without a tag or any `<<` tagged `!!merge` or `!`.
    fn take_merge_key(&mut self, style: SaphyrStyle, value: &str, tag: Option<&Tag>) -> bool {
        let merge = match tag {
            None => style == SaphyrStyle::Plain,
            Some(tag) => {
                yaml_tag(tag) == Some("merge") || (tag.handle.is_empty() && tag.suffix == "!")
            }
        };
        match self.stack.last_mut() {
            Some(Frame::Map {
                key: None,
                merge: pending,
                ..
            }) if merge && value == "<<" => {
                *pending = true;
                true
            }
            _ => false,
        }
    }

    fn merge_value(&self) -> bool {
        matches!(
            self.stack.last(),
            Some(Frame::Map {
                key: Some(_),
                merge: true,
                ..
            })
        )
    }

    fn in_merge(&self) -> bool {
        match self.stack.last() {
            Some(Frame::Seq { .. }) => self.counted.last().is_some_and(|c| c.merged),
            _ => self.merge_value(),
        }
    }

    /// For a collection start: the start of its `[`/`{` when it is a flow collection.
    fn is_flow(&self, at: TextSize, anchor: usize, tagged: bool) -> Option<TextSize> {
        let at = if anchor != 0 || tagged {
            self.skip_properties(at)
        } else {
            at
        };
        let byte = self.text.as_bytes().get(usize::from(at)).copied();
        matches!(byte, Some(b'[' | b'{')).then_some(at)
    }

    /// Skips `&anchor` and `!tag` prefixes and the comments after them (the parser includes
    /// them in a node's span).
    fn skip_properties(&self, from: TextSize) -> TextSize {
        let bytes = self.text.as_bytes();
        let mut pos = usize::from(from);
        while matches!(bytes.get(pos), Some(b'&' | b'!')) {
            while bytes.get(pos).is_some_and(|b| !b.is_ascii_whitespace()) {
                pos += 1;
            }
            while bytes.get(pos).is_some_and(u8::is_ascii_whitespace) {
                pos += 1;
                if bytes.get(pos) == Some(&b'#') {
                    pos += bytes[pos..].iter().take_while(|&&b| b != b'\n').count();
                }
            }
        }
        TextSize::new(u32::try_from(pos).unwrap_or(u32::MAX))
    }

    /// Attaches a finished node to its parent (or makes it the document root). `written` is
    /// where the node stands in the text: an alias stands at its `*name`.
    fn finish(
        &mut self,
        node: Node,
        anchor: usize,
        weight: u64,
        height: usize,
        written: TextRange,
    ) {
        if anchor != 0 {
            let node = node.clone();
            let anchored = Anchored {
                node,
                weight,
                height,
            };
            self.anchors.insert(anchor, anchored);
        }
        if let Some(counted) = self.counted.last_mut() {
            counted.height = counted.height.max(height);
        }
        match self.stack.last_mut() {
            None => {
                // An empty document is reported as an empty plain scalar.
                let empty = matches!(node.kind, NodeKind::Null);
                self.root = (!empty).then_some(node);
            }
            Some(Frame::Seq {
                items,
                written: cover,
                ..
            }) => {
                *cover = Some(cover.map_or(written, |c| c.cover(written)));
                items.push(node);
            }
            Some(Frame::Map {
                entries,
                key,
                merge,
                merges,
                written: cover,
                ..
            }) => {
                *cover = Some(cover.map_or(written, |c| c.cover(written)));
                match key.take() {
                    None => *key = Some(node),
                    Some(key) => {
                        if std::mem::take(merge) {
                            merges.push((entries.len(), written));
                        }
                        entries.push(Entry {
                            key,
                            value: node,
                            origin: 0,
                        });
                    }
                }
            }
        }
    }
}

/// Flow collections span `[`..`]`; block collections span their children, because the
/// parser reports empty spans for block starts and ends. The third value is where the
/// collection was written: a mapping's range counts a `<<` value there, so a merge from an
/// earlier anchor does not widen it.
fn close(frame: Frame, end_marker: TextSize) -> Result<(Node, usize, TextRange), Stop> {
    let (flow, start, anchor, kind, child_range, written) = match frame {
        Frame::Seq {
            flow,
            start,
            anchor,
            items,
            written,
        } => {
            let r = items.iter().map(|n| n.range).reduce(TextRange::cover);
            (flow, start, anchor, NodeKind::Sequence(items), r, written)
        }
        Frame::Map {
            flow,
            start,
            anchor,
            entries,
            merges,
            written,
            ..
        } => {
            let r = entries
                .iter()
                .enumerate()
                .flat_map(|(i, e)| {
                    let value = merges
                        .binary_search_by_key(&i, |&(at, _)| at)
                        .map_or(e.value.range, |at| merges[at].1);
                    [e.key.range, value]
                })
                .reduce(TextRange::cover);
            let entries = merge::expand(entries, &merges).map_err(bad_merge)?;
            (flow, start, anchor, NodeKind::Mapping(entries), r, written)
        }
    };
    let range = if flow {
        TextRange::new(start, end_marker.max(start))
    } else {
        child_range.unwrap_or_else(|| TextRange::empty(start))
    };
    let written = if flow {
        range
    } else {
        written.unwrap_or_else(|| TextRange::empty(start))
    };
    Ok((Node { kind, range }, anchor, written))
}

/// Fails when the text does not match the tag, unless a template tool may still change it.
fn leaf(
    value: String,
    style: SaphyrStyle,
    tag: Option<&Tag>,
    range: TextRange,
) -> Result<Node, Stop> {
    let scalar = Scalar {
        value,
        style: convert_style(style),
        tag: tag.map(scalar_tag),
    };
    if !scalar.fits_tag() && !has_placeholder(&scalar.value) {
        let tag = tag.and_then(yaml_tag).unwrap_or_default();
        return Err(bad_tag(range.start(), tag));
    }
    let missing = scalar.style == ScalarStyle::Plain
        && scalar.value.is_empty()
        && scalar.resolve_kubernetes() == ResolvedScalar::Null;
    Ok(Node {
        kind: if missing {
            NodeKind::Null
        } else {
            NodeKind::Scalar(scalar)
        },
        range,
    })
}

/// `str` for `!!str` and the verbatim `!<tag:yaml.org,2002:str>`, `None` for a local
/// `!str`.
fn yaml_tag(tag: &Tag) -> Option<&str> {
    const YAML: &str = "tag:yaml.org,2002:";
    match tag.handle.as_str() {
        YAML => Some(&tag.suffix),
        "" => tag.suffix.strip_prefix(YAML),
        _ => None,
    }
}

/// How `resolve.go` of yaml.v2 reads each tag. It keeps the text of a tag it does not
/// know as a string.
fn scalar_tag(tag: &Tag) -> ScalarTag {
    match yaml_tag(tag) {
        Some("int") => ScalarTag::Int,
        Some("float") => ScalarTag::Float,
        Some("bool") => ScalarTag::Bool,
        Some("null") => ScalarTag::Null,
        _ => ScalarTag::String,
    }
}

fn convert_style(style: SaphyrStyle) -> ScalarStyle {
    match style {
        SaphyrStyle::Plain => ScalarStyle::Plain,
        SaphyrStyle::SingleQuoted => ScalarStyle::SingleQuoted,
        SaphyrStyle::DoubleQuoted => ScalarStyle::DoubleQuoted,
        SaphyrStyle::Literal => ScalarStyle::Literal,
        SaphyrStyle::Folded => ScalarStyle::Folded,
    }
}

#[cfg(test)]
mod tests;
