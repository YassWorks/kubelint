//! `kubelint check --fix`: applies the fixes of each file and writes the files that
//! changed (Autofix in `docs/architecture.md`).

use kubelint_diagnostics::{Applicability, Diagnostic};
use kubelint_linter::Linter;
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
}

/// Fixes every file with a finding whose fix `applicability` allows, replacing the
/// file's text in `files` and writing it back to disk. Standard input is only replaced
/// in `files`. A file whose fixes fail keeps its text and findings, and the error goes
/// to stderr.
pub(crate) fn fix(
    linter: &Linter,
    inputs: &[Input],
    files: &mut [SourceFile],
    diagnostics: Vec<Diagnostic>,
    applicability: Applicability,
) -> Outcome {
    let mut diagnostics = diagnostics.into_iter().peekable();
    let mut outcome = Outcome::default();
    for (n, (input, file)) in (0u32..).zip(inputs.iter().zip(files.iter_mut())) {
        let id = FileId(n);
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
            fix_file(linter, input, file, &mut group, applicability, &mut outcome);
            for label in group
                .iter_mut()
                .flat_map(|d| std::iter::once(&mut d.primary).chain(&mut d.secondary))
            {
                label.file = id;
            }
        }
        outcome.diagnostics.append(&mut group);
    }
    outcome
}

/// Replaces `file` and `group` with the fixed text and its findings, unless fixing or
/// writing fails.
fn fix_file(
    linter: &Linter,
    input: &Input,
    file: &mut SourceFile,
    group: &mut Vec<Diagnostic>,
    applicability: Applicability,
    outcome: &mut Outcome,
) {
    let fixed = match linter.fix(file, applicability) {
        Ok(fixed) => fixed,
        Err(err) => {
            eprintln!("error: {}: {err}", file.path().display());
            outcome.failed = true;
            return;
        }
    };
    if fixed.text == file.text() {
        return;
    }
    if let Input::File(path) = input
        && let Err(err) = std::fs::write(path, &fixed.text)
    {
        eprintln!("error: cannot write {}: {err}", path.display());
        outcome.failed = true;
        return;
    }
    outcome.fixed += fixed.fixed.len();
    *file = SourceFile::new(file.path(), fixed.text);
    *group = fixed.remaining;
}
