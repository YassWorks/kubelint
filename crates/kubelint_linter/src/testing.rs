//! The rule snapshot test harness.
//!
//! Every rule has a fixture at
//! `crates/kubelint_linter/resources/test/fixtures/<category>/<CODE>.yaml` with cases
//! that must be reported and cases that must not, one YAML document each, each preceded
//! by a comment. `rules/tests.rs` lints each fixture with only its rule enabled and
//! snapshots the result.
//!
//! The rendering is plain text close to the human output, but owned by this harness, so
//! renderer changes do not churn every rule snapshot. Positions are shown as
//! `line:column` (1-based, column in characters), which keeps snapshots readable and
//! independent of line endings.

use std::fmt::{self, Write as _};
use std::path::PathBuf;

use kubelint_diagnostics::{Diagnostic, Label};
use kubelint_schema::KubernetesVersion;
use kubelint_source::{SourceFile, TextRange, TextSize};

use crate::{EnabledRule, LintResult, Linter, Rule, RuleMeta};

/// Where the fixture of a rule lives, relative to the crate root.
pub(crate) fn fixture_path(meta: &RuleMeta) -> String {
    format!(
        "resources/test/fixtures/{}/{}.yaml",
        meta.category.as_str(),
        meta.code
    )
}

/// Lints the rule's fixture with only that rule enabled and renders the findings.
pub(crate) fn check_fixture(rule: &'static dyn Rule) -> String {
    check_fixture_at(rule, KubernetesVersion::LATEST)
}

/// [`check_fixture`] at `version`.
pub(crate) fn check_fixture_at(rule: &'static dyn Rule, version: KubernetesVersion) -> String {
    let relative = fixture_path(rule.meta());
    // The display path uses `/` on every platform so snapshots match on Windows.
    let display = relative.trim_start_matches("resources/test/fixtures/");
    check_source_at(rule, &read_fixture(display, &relative), version)
}

/// Reads a test file given relative to the crate root. Panics when it is missing.
pub(crate) fn read(relative: &str) -> String {
    String::from_utf8(read_bytes(relative)).unwrap_or_else(|err| panic!("{relative}: {err}"))
}

/// Reads a fixture as the CLI reads a file, so it may hold bytes that are not UTF-8.
pub(crate) fn read_fixture(display: &str, relative: &str) -> SourceFile {
    SourceFile::decode(display, read_bytes(relative))
}

fn read_bytes(relative: &str) -> Vec<u8> {
    let path: PathBuf = [env!("CARGO_MANIFEST_DIR"), relative].iter().collect();
    std::fs::read(&path).unwrap_or_else(|err| panic!("cannot read {}: {err}", path.display()))
}

/// Lints one file with only `rule` enabled and renders the findings.
pub(crate) fn check_source(rule: &'static dyn Rule, file: &SourceFile) -> String {
    check_source_at(rule, file, KubernetesVersion::LATEST)
}

/// [`check_source`] at `version`.
fn check_source_at(
    rule: &'static dyn Rule,
    file: &SourceFile,
    version: KubernetesVersion,
) -> String {
    let result = Linter::new(vec![EnabledRule::new(rule)])
        .with_kubernetes_version(version)
        .lint(std::slice::from_ref(file));
    let mut out = String::new();
    render(&mut out, file, &result).expect("writing to a `String` cannot fail");
    out
}

fn render(out: &mut String, file: &SourceFile, result: &LintResult) -> fmt::Result {
    for diagnostic in &result.diagnostics {
        render_diagnostic(out, file, diagnostic)?;
    }
    writeln!(
        out,
        "{} finding(s) in {} object(s)",
        result.diagnostics.len(),
        result.objects_checked
    )
}

/// Renders one diagnostic:
///
/// ```text
/// warning[KL9001]: kind Pod
///  --> correctness/KL9001.yaml:2:7
///   |
/// 2 | kind: Pod
///   |       ^^^ label message
///   = help: help text
///   = safe fix at 2:7: replace "Pod" with "\"Pod\""
/// ```
fn render_diagnostic(out: &mut String, file: &SourceFile, diagnostic: &Diagnostic) -> fmt::Result {
    writeln!(
        out,
        "{}[{}]: {}",
        diagnostic.severity.as_str(),
        diagnostic.code,
        diagnostic.message
    )?;
    render_label(out, file, &diagnostic.primary, '^')?;
    for label in &diagnostic.secondary {
        render_label(out, file, label, '-')?;
    }
    if let Some(help) = &diagnostic.help {
        writeln!(out, "  = help: {help}")?;
    }
    if let Some(fix) = &diagnostic.fix {
        for edit in &fix.edits {
            let (line, col) = line_col(file, edit.range.start());
            writeln!(
                out,
                "  = {} fix at {line}:{col}: replace {:?} with {:?}",
                fix.applicability.as_str(),
                &file.text()[edit.range],
                edit.replacement
            )?;
        }
    }
    writeln!(out)
}

/// The location line, the source line and a marker under the label's range. A range
/// that spans lines is marked to the end of its first line.
fn render_label(out: &mut String, file: &SourceFile, label: &Label, marker: char) -> fmt::Result {
    let text = file.text();
    let start = label.range.start();
    let (line_number, column) = line_col(file, start);
    let line = file
        .line_index()
        .line_range(text, line_number)
        .unwrap_or_else(|| TextRange::empty(start));
    let before = column - 1;
    let end = label.range.end().min(line.end()).max(start);
    let width = text[start.into()..end.into()].chars().count().max(1);
    let gutter = " ".repeat(line_number.to_string().len());
    writeln!(
        out,
        "{gutter}--> {}:{line_number}:{column}",
        file.path().display()
    )?;
    writeln!(out, "{gutter} |")?;
    writeln!(out, "{line_number} | {}", &text[line])?;
    let marks = marker.to_string().repeat(width);
    write!(out, "{gutter} | {}{marks}", " ".repeat(before))?;
    match &label.message {
        Some(message) => writeln!(out, " {message}"),
        None => writeln!(out),
    }
}

/// The 1-based line and column of `offset`, the column in characters.
fn line_col(file: &SourceFile, offset: TextSize) -> (u32, usize) {
    let text = file.text();
    let index = file.line_index();
    let line = index.line_col(text, offset).line;
    let start = index
        .line_range(text, line)
        .map_or(offset, TextRange::start);
    (line, text[start.into()..offset.into()].chars().count() + 1)
}

mod tests;
