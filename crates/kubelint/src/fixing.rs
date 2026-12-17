//! `kubelint check --fix` and `--diff`: applies the fixes of each file, then writes the
//! files that changed or keeps their original text for a diff (Autofix in
//! `docs/architecture.md`).

use kubelint_diagnostics::{Applicability, Diagnostic};
use kubelint_linter::{Fixed, Linter};
use kubelint_source::{FileId, SourceFile};

use crate::discover::Input;

/// What fixing the files of a run did.
#[derive(Debug, Default)]
pub(crate) struct Outcome {
    /// The findings left, sorted like [`Linter::lint`] sorts them.
    pub diagnostics: Vec<Diagnostic>,
    /// How many findings had their fix applied.
    pub fixed: usize,
    /// Whether a file's fixes failed or a fixed file could not be written.
    pub failed: bool,
    /// The index and original of every file whose text changed, with [`Mode::Preview`]
    /// only.
    pub originals: Vec<(usize, SourceFile)>,
}

/// What [`fix`] does with a fixed file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Write it back to disk (`--fix`).
    Write,
    /// Keep the original in [`Outcome::originals`] and write nothing (`--diff`).
    Preview,
}

/// Fixes every file with a finding whose fix `applicability` allows, replacing the
/// file's text in `files` and keeping its encoding. Standard input is only replaced in
/// `files`. A file whose fixes fail keeps its text and findings, and the error goes to
/// stderr.
pub(crate) fn fix(
    linter: &Linter,
    inputs: &[Input],
    files: &mut [SourceFile],
    diagnostics: Vec<Diagnostic>,
    applicability: Applicability,
    mode: Mode,
) -> Outcome {
    let mut diagnostics = diagnostics.into_iter().peekable();
    let mut outcome = Outcome::default();
    for (i, (input, file)) in inputs.iter().zip(files.iter_mut()).enumerate() {
        let id = FileId(u32::try_from(i).unwrap_or(u32::MAX));
        let mut group = Vec::new();
        while let Some(d) = diagnostics.next_if(|d| d.primary.file == id) {
            group.push(d);
        }
        let wanted = group.iter().any(|d| {
            d.fix
                .as_ref()
                .is_some_and(|fix| applicability.allows(fix.applicability))
        });
        if wanted {
            match fixed_file(linter, input, file, applicability, mode) {
                Ok(Some((new, fixed))) => {
                    outcome.fixed += fixed.fixed.len();
                    let original = std::mem::replace(file, new);
                    if mode == Mode::Preview {
                        outcome.originals.push((i, original));
                    }
                    group = fixed.remaining;
                    for label in group
                        .iter_mut()
                        .flat_map(|d| std::iter::once(&mut d.primary).chain(&mut d.secondary))
                    {
                        label.file = id;
                    }
                }
                Ok(None) => {}
                Err(()) => outcome.failed = true,
            }
        }
        outcome.diagnostics.append(&mut group);
    }
    outcome
}

/// The fixed file and its fixes, written to disk with [`Mode::Write`], or `None` when
/// they change nothing. A failure is printed to stderr.
fn fixed_file(
    linter: &Linter,
    input: &Input,
    file: &SourceFile,
    applicability: Applicability,
    mode: Mode,
) -> Result<Option<(SourceFile, Fixed)>, ()> {
    let mut fixed = linter.fix(file, applicability).map_err(|err| {
        eprintln!("error: {}: {err}", file.path().display());
    })?;
    if fixed.text == file.text() {
        return Ok(None);
    }
    let new = file.with_text(std::mem::take(&mut fixed.text));
    if mode == Mode::Write
        && let Input::File(path) = input
    {
        std::fs::write(path, new.bytes()).map_err(|err| {
            eprintln!("error: cannot write {}: {err}", path.display());
        })?;
    }
    Ok(Some((new, fixed)))
}

/// A unified diff from `old` to `new`, with three lines of context, under the headers
/// `--- {path}` and `+++ {path}`.
pub(crate) fn unified_diff(path: &str, old: &str, new: &str) -> String {
    similar::TextDiff::from_lines(old, new)
        .unified_diff()
        .header(path, path)
        .to_string()
}
