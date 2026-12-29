use std::ops::Range;
use std::time::Duration;

use annotate_snippets::{Annotation, AnnotationKind, Group, Level, Renderer, Snippet};
use kubelint_diagnostics::{Applicability, Diagnostic, Label, Severity};
use kubelint_source::{FileId, SourceFile, TextRange};

use crate::excerpt::{CONTEXT, LineMap, excerpt};
use crate::{file, path_string};

/// Counts for the summary line printed after the diagnostics.
#[derive(Debug, Clone, Copy, Default)]
pub struct Summary {
    pub files_checked: usize,
    pub objects_checked: usize,
    /// Files found but not linted (Helm chart templates).
    pub files_skipped: usize,
    /// Findings whose fix `--fix` applied. Only human and GitHub output show it.
    pub findings_fixed: usize,
    /// `None` leaves the timing out, so the output is the same on every run.
    pub elapsed: Option<Duration>,
}

/// Renders diagnostics for a terminal.
///
/// `files` are the files of the run, indexed by [`FileId`](kubelint_source::FileId).
/// `rule_name` maps a rule code to its name (`KL2001` to `privileged-container`); the
/// renderer cannot look it up itself because rules live in a higher layer.
#[derive(Debug, Clone, Copy)]
pub struct HumanRenderer {
    color: bool,
}

impl HumanRenderer {
    /// A renderer that colors its output with ANSI escape codes when `color` is true.
    pub fn new(color: bool) -> Self {
        Self { color }
    }

    /// Renders every diagnostic, then the summary line.
    ///
    /// ```
    /// use kubelint_diagnostics::{Diagnostic, Label, Severity};
    /// use kubelint_output::{HumanRenderer, Summary};
    /// use kubelint_source::{FileId, SourceFile, TextRange};
    ///
    /// let files = [SourceFile::new("pod.yaml", "kind: Pod\n")];
    /// let range = TextRange::new(0.into(), 9.into());
    /// let diagnostics = [Diagnostic::new(
    ///     "KL1001",
    ///     Severity::Error,
    ///     "`Pod` object has no `apiVersion`",
    ///     Label::new(FileId(0), range),
    /// )];
    /// let summary = Summary { files_checked: 1, objects_checked: 1, files_skipped: 0, findings_fixed: 0, elapsed: None };
    /// let out = HumanRenderer::new(false).render(&files, &diagnostics, |_| None, &summary);
    /// assert!(out.starts_with("error[KL1001]: `Pod` object has no `apiVersion`\n"));
    /// assert!(out.ends_with("Found 1 error. Checked 1 file and 1 object.\n"));
    /// ```
    pub fn render<'n>(
        &self,
        files: &[SourceFile],
        diagnostics: &[Diagnostic],
        rule_name: impl Fn(&str) -> Option<&'n str>,
        summary: &Summary,
    ) -> String {
        let renderer = self.renderer();
        let mut out = String::new();
        for diagnostic in diagnostics {
            let name = rule_name(diagnostic.code);
            out.push_str(&finding(&renderer, files, diagnostic, name, CONTEXT));
            out.push_str("\n\n");
        }
        out.push_str(&summary_line(diagnostics, summary, Fixable::Count));
        out.push('\n');
        out
    }

    /// Renders an error that stops the run before linting, such as an invalid
    /// configuration file: a snippet of `file` pointing at `range`, or just the path and
    /// the message when the position is unknown.
    ///
    /// ```
    /// use kubelint_output::HumanRenderer;
    /// use kubelint_source::{SourceFile, TextRange};
    ///
    /// let file = SourceFile::new("kubelint.toml", "[lnt]\n");
    /// let range = TextRange::new(1.into(), 4.into());
    /// let out = HumanRenderer::new(false).render_error(&file, "unknown field `lnt`", Some(range));
    /// assert!(out.starts_with("error: unknown field `lnt`\n --> kubelint.toml:1:2\n"));
    /// ```
    pub fn render_error(
        &self,
        file: &SourceFile,
        message: &str,
        range: Option<TextRange>,
    ) -> String {
        let path = path_string(file);
        let Some(range) = range else {
            return format!("error: {path}: {message}\n");
        };
        let report = [
            Group::with_title(Level::ERROR.primary_title(message)).element(
                Snippet::source(file.text())
                    .path(path)
                    .fold(true)
                    .annotation(AnnotationKind::Primary.span(span(file, range))),
            ),
        ];
        let mut out = self.renderer().render(&report);
        out.push('\n');
        out
    }

    fn renderer(self) -> Renderer {
        if self.color {
            Renderer::styled()
        } else {
            Renderer::plain()
        }
    }
}

fn level(severity: Severity) -> Level<'static> {
    match severity {
        Severity::Error => Level::ERROR,
        Severity::Warning => Level::WARNING,
        Severity::Info => Level::INFO,
    }
}

/// Renders one diagnostic from the lines at most `context` lines away from its labels,
/// which gives the same text as rendering every line between them.
fn finding(
    renderer: &Renderer,
    files: &[SourceFile],
    diagnostic: &Diagnostic,
    rule_name: Option<&str>,
    context: u32,
) -> String {
    let (group, lines) = group(files, diagnostic, rule_name, context);
    let text = renderer.render(&[group]);
    match lines {
        Some(lines) => lines.renumber(text, diagnostic.message.split('\n').count()),
        None => text,
    }
}

/// One diagnostic as an `annotate-snippets` group: the title, one snippet per file with
/// that file's labels (the primary label's file first), the help and the rule name. The
/// line numbers of its rendering need the [`LineMap`], if there is one.
fn group<'a>(
    files: &'a [SourceFile],
    diagnostic: &'a Diagnostic,
    rule_name: Option<&'a str>,
    context: u32,
) -> (Group<'a>, Option<LineMap>) {
    let labels = std::iter::once((&diagnostic.primary, AnnotationKind::Primary)).chain(
        diagnostic
            .secondary
            .iter()
            .map(|label| (label, AnnotationKind::Context)),
    );
    let mut by_file: Vec<(FileId, Vec<(&'a Label, AnnotationKind)>)> = Vec::new();
    for (label, kind) in labels {
        match by_file.iter_mut().find(|(id, _)| *id == label.file) {
            Some((_, labels)) => labels.push((label, kind)),
            None => by_file.push((label.file, vec![(label, kind)])),
        }
    }
    let mut group = Group::with_title(
        level(diagnostic.severity)
            .primary_title(diagnostic.message.as_str())
            .id(diagnostic.code),
    );
    // A line map corrects the numbers of one snippet, whose path and labels take one line.
    let one_line = |label: &Label| {
        let path = file(files, label.file).map(path_string);
        let texts = [path.as_deref(), label.message.as_deref()];
        !texts.iter().flatten().any(|text| text.contains('\n'))
    };
    let context = match by_file.as_slice() {
        [(_, labels)] if labels.iter().all(|(label, _)| one_line(label)) => context,
        _ => u32::MAX,
    };
    let mut line_map = None;
    for (id, labels) in by_file {
        if let Some(file) = file(files, id) {
            let spans: Vec<_> = labels.iter().map(|(l, _)| span(file, l.range)).collect();
            let (text, lines) = excerpt(file, &spans, context);
            let annotations = labels.into_iter().zip(spans).map(|((label, kind), span)| {
                annotation(
                    label,
                    kind,
                    lines.offset(span.start)..lines.offset(span.end),
                )
            });
            group = group.element(
                Snippet::source(text)
                    .line_start(lines.line_start())
                    .path(path_string(file))
                    .fold(true)
                    .annotations(annotations),
            );
            line_map = Some(lines);
        }
    }
    if let Some(help) = &diagnostic.help {
        group = group.element(Level::HELP.message(help.as_str()));
    }
    if let Some(fix) = &diagnostic.fix {
        group = group.element(
            Level::NOTE.message(format!("fixable with `{}`", fix_command(fix.applicability))),
        );
    }
    if let Some(name) = rule_name {
        group = group.element(Level::NOTE.message(format!("rule `{name}`")));
    }
    (group, line_map)
}

fn fix_command(applicability: Applicability) -> &'static str {
    match applicability {
        Applicability::Safe => "--fix",
        Applicability::Unsafe => "--fix --unsafe-fixes",
    }
}

fn annotation(label: &Label, kind: AnnotationKind, span: Range<usize>) -> Annotation<'_> {
    let annotation = kind.span(span);
    match &label.message {
        Some(message) => annotation.label(message.as_str()),
        None => annotation,
    }
}

/// `range` as byte indexes clamped to the file.
fn span(file: &SourceFile, range: TextRange) -> Range<usize> {
    let len = file.text().len();
    let start = usize::from(range.start()).min(len);
    start..usize::from(range.end()).clamp(start, len)
}

/// `Found 2 errors and 1 warning. Checked 3 files and 12 objects in 42ms.`, or `All
/// checks passed.` first when there is nothing to report. Skipped files, if any, come
/// before the timing: `Checked 3 files and 12 objects, skipped 2 files in 42ms.`
/// Human output counts the findings with a fix after the others:
/// ``Found 2 errors, 1 fixable with `--fix`.``
pub(crate) fn summary_line(
    diagnostics: &[Diagnostic],
    summary: &Summary,
    fixable: Fixable,
) -> String {
    let parts: Vec<String> = [
        (Severity::Error, "error"),
        (Severity::Warning, "warning"),
        (Severity::Info, "info"),
    ]
    .into_iter()
    .filter_map(|(severity, noun)| {
        let n = diagnostics
            .iter()
            .filter(|d| d.severity == severity)
            .count();
        (n > 0).then(|| plural(n, noun))
    })
    .collect();
    let after = match summary.findings_fixed {
        0 => String::new(),
        n => format!(" after fixing {}", plural(n, "finding")),
    };
    let fixes = match fixable {
        Fixable::Count => fixable_count(diagnostics),
        Fixable::Omit => String::new(),
    };
    let found = match parts.as_slice() {
        [] => format!("All checks passed{after}."),
        [one] => format!("Found {one}{after}{fixes}."),
        [init @ .., last] => format!("Found {} and {last}{after}{fixes}.", init.join(", ")),
    };
    let skipped = match summary.files_skipped {
        0 => String::new(),
        n => format!(", skipped {}", plural(n, "file")),
    };
    let elapsed = summary
        .elapsed
        .map(|elapsed| format!(" in {}", format_duration(elapsed)))
        .unwrap_or_default();
    format!(
        "{found} Checked {} and {}{skipped}{elapsed}.",
        plural(summary.files_checked, "file"),
        plural(summary.objects_checked, "object"),
    )
}

/// Whether the summary line counts the findings that `--fix` can fix.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Fixable {
    Count,
    Omit,
}

fn fixable_count(diagnostics: &[Diagnostic]) -> String {
    let count = |applicability| {
        diagnostics
            .iter()
            .filter(|d| {
                d.fix
                    .as_ref()
                    .is_some_and(|f| f.applicability == applicability)
            })
            .count()
    };
    let (safe, unsafe_) = (count(Applicability::Safe), count(Applicability::Unsafe));
    let (fix, both) = (
        fix_command(Applicability::Safe),
        fix_command(Applicability::Unsafe),
    );
    match (safe, unsafe_) {
        (0, 0) => String::new(),
        (n, 0) => format!(", {n} fixable with `{fix}`"),
        (0, n) => format!(", {n} fixable with `{both}`"),
        (s, u) => format!(", {s} fixable with `{fix}` and {u} with `{both}`"),
    }
}

fn plural(n: usize, noun: &str) -> String {
    // "info" is a mass noun: "2 info", not "2 infos".
    if n == 1 || noun == "info" {
        format!("{n} {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

/// Milliseconds below 10 seconds (`42ms`), seconds with one decimal above (`12.3s`).
fn format_duration(elapsed: Duration) -> String {
    if elapsed < Duration::from_secs(10) {
        format!("{}ms", elapsed.as_millis())
    } else {
        format!("{:.1}s", elapsed.as_secs_f64())
    }
}

#[cfg(test)]
mod tests;
