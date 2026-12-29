//! The lines of a file that a finding shows. `annotate-snippets` numbers the lines of a
//! snippet one by one and visits all of them, also those it folds to `...`. So the lines
//! far from every label are left out of its input, and [`LineMap`] corrects the line
//! numbers of its output.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::ops::Range;

use kubelint_source::{SourceFile, TextSize};

/// The lines kept before and after the first and the last line of each label. Of a label
/// over several lines, `annotate-snippets` reads the 3 after the first line and the one
/// before the last. It folds two or more lines between those it shows, so a gap needs no
/// more than that to look the same.
pub(crate) const CONTEXT: u32 = 5;

/// Consecutive lines of an excerpt.
#[derive(Debug)]
struct Hunk {
    /// The number of the first line.
    first: usize,
    /// The number of the last line.
    last: usize,
    /// How many lines are left out before this hunk.
    left_out: usize,
    /// The offset of the first line in the file.
    offset: usize,
    /// The offset of the first line in the excerpt.
    at: usize,
}

/// Maps between a file and an excerpt of it.
#[derive(Debug)]
pub(crate) struct LineMap {
    hunks: Vec<Hunk>,
    /// How many lines are left out in total.
    left_out: usize,
}

/// The whole lines that `spans` touch and those between them, without the ones more than
/// `context` lines away from the first and last line of every span.
pub(crate) fn excerpt<'a>(
    file: &'a SourceFile,
    spans: &[Range<usize>],
    context: u32,
) -> (Cow<'a, str>, LineMap) {
    let text = file.text();
    let index = file.line_index();
    // annotate-snippets shows an offset at the end of a text that ends with a newline
    // on its last line, so the excerpt must hold that line.
    let line = |offset: usize| {
        let offset = offset - usize::from(offset == text.len() && text.ends_with('\n'));
        let offset = TextSize::new(u32::try_from(offset).unwrap_or(u32::MAX));
        index.line_col(text, offset).line
    };
    let mut lines: Vec<_> = spans
        .iter()
        .flat_map(|s| [line(s.start), line(s.end)])
        .collect();
    lines.sort_unstable();
    let (first, last) = (
        lines.first().copied().unwrap_or(1),
        lines.last().copied().unwrap_or(1),
    );
    let mut kept: Vec<(u32, u32)> = Vec::new();
    for line in lines {
        let from = line.saturating_sub(context).max(first);
        let to = line.saturating_add(context).min(last);
        match kept.last_mut() {
            Some((_, end)) if from <= *end + 1 => *end = to,
            _ => kept.push((from, to)),
        }
    }

    let line_start = |line| {
        index
            .line_range(text, line)
            .map_or(text.len(), |r| usize::from(r.start()))
    };
    let mut excerpt = Cow::Borrowed("");
    let mut map = LineMap {
        hunks: Vec::new(),
        left_out: 0,
    };
    for (from, to) in kept {
        let (first, last) = (from as usize, to as usize);
        map.left_out += map.hunks.last().map_or(0, |h| first - h.last - 1);
        let offset = line_start(from);
        map.hunks.push(Hunk {
            first,
            last,
            left_out: map.left_out,
            offset,
            at: excerpt.len(),
        });
        // Appending to an empty `Cow` borrows.
        excerpt += &text[offset..line_start(to + 1)];
    }
    (excerpt, map)
}

impl LineMap {
    /// The number to give the first line of the excerpt, so that the last one gets its own.
    pub(crate) fn line_start(&self) -> usize {
        self.hunks.first().map_or(1, |h| h.first + self.left_out)
    }

    /// Where a byte of the file is in the excerpt.
    pub(crate) fn offset(&self, offset: usize) -> usize {
        let hunk = self.hunks.iter().rfind(|h| h.offset <= offset);
        hunk.map_or(offset, |h| offset - h.offset + h.at)
    }

    /// Corrects the line numbers of the excerpt's rendering. `origin` is the index of its
    /// `--> path:line:column` line, which only the lines of the title come before.
    pub(crate) fn renumber(&self, rendered: String, origin: usize) -> String {
        let [_, .., last] = self.hunks.as_slice() else {
            return rendered;
        };
        let gutter = last.last.to_string().len();
        let lines = rendered.split('\n').enumerate().map(|(i, line)| {
            let range = match i.cmp(&origin) {
                Ordering::Less => None,
                Ordering::Equal => origin_number(line),
                Ordering::Greater => gutter_number(line, gutter),
            };
            let Some(range) = range else {
                return Cow::Borrowed(line);
            };
            let Some(number) = self.number(&line[range.clone()]) else {
                return Cow::Borrowed(line);
            };
            let width = if i == origin { 0 } else { range.len() };
            let (before, after) = (&line[..range.start], &line[range.end..]);
            Cow::Owned(format!("{before}{number:>width$}{after}"))
        });
        lines.collect::<Vec<_>>().join("\n")
    }

    /// The line number in the file for one in the rendering.
    fn number(&self, rendered: &str) -> Option<usize> {
        let number = rendered.parse::<usize>().ok()?;
        self.hunks
            .iter()
            .map(|h| (h, self.left_out - h.left_out))
            .find(|(h, added)| number <= h.last + added)
            .and_then(|(_, added)| number.checked_sub(added))
    }
}

/// Where the line number of `--> path:line:column` is.
fn origin_number(line: &str) -> Option<Range<usize>> {
    let (before, _) = line.rsplit_once(':')?;
    Some(before.rfind(':')? + 1..before.len())
}

/// Where the line number of a source line is: right-aligned in the first `width` columns,
/// after the ANSI codes that color it.
fn gutter_number(line: &str, width: usize) -> Option<Range<usize>> {
    let mut visible = line;
    while let Some(code) = visible.strip_prefix("\u{1b}[") {
        visible = code.split_once('m')?.1;
    }
    let number = visible.trim_start_matches(' ');
    let digits = number.bytes().take_while(u8::is_ascii_digit).count();
    let start = line.len() - number.len();
    let column = visible.len() - number.len() + digits;
    (digits > 0 && column <= width).then_some(start..start + digits)
}

#[cfg(test)]
mod tests;
