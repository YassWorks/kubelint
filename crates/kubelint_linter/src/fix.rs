//! Applying the fixes of a file's findings (Autofix in `docs/architecture.md`).

use kubelint_diagnostics::{Applicability, Diagnostic, Edit};
use kubelint_source::{SourceFile, TextRange};

use crate::rules::syntax::InvalidYaml;
use crate::{Linter, Rule as _};

/// The most passes [`Linter::fix`] runs before it reports that the fixes do not converge.
const MAX_PASSES: usize = 10;

/// The result of [`Linter::fix`]. Every label has `FileId(0)`, since the file is linted
/// alone.
#[derive(Debug)]
pub struct Fixed {
    /// The file's text after every pass.
    pub text: String,
    /// The findings whose fixes were applied, in the order they were applied, with
    /// positions in the text of the pass that applied them.
    pub fixed: Vec<Diagnostic>,
    /// The findings in `text`, as [`Linter::lint`] reports them.
    pub remaining: Vec<Diagnostic>,
}

/// Why [`Linter::fix`] left a file unchanged. Both are bugs in a rule's fix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FixError {
    /// The lint after the tenth pass still offered a fix to apply.
    NoConvergence { codes: Vec<&'static str> },
    /// A pass left more YAML syntax errors (KL0001) than the text before it.
    BrokeYaml { codes: Vec<&'static str> },
}

impl FixError {
    /// The rules whose fixes the last pass applied, sorted and without repeats.
    pub fn codes(&self) -> &[&'static str] {
        match self {
            FixError::NoConvergence { codes } | FixError::BrokeYaml { codes } => codes,
        }
    }
}

impl std::fmt::Display for FixError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let codes = self.codes().join(", ");
        match self {
            FixError::NoConvergence { .. } => write!(
                f,
                "the fixes of {codes} did not converge after {MAX_PASSES} passes, \
                 which is a bug in kubelint: please report it"
            ),
            FixError::BrokeYaml { .. } => write!(
                f,
                "the fixes of {codes} broke the YAML, which is a bug in kubelint: please report it"
            ),
        }
    }
}

impl std::error::Error for FixError {}

impl Linter {
    /// Applies the fixes of `file`'s findings that `applicability` allows (`Unsafe`
    /// allows both), linting the new text again after each pass until a pass applies
    /// nothing. On an error the file is to be left as it was.
    ///
    /// ```
    /// use kubelint_diagnostics::Applicability;
    /// use kubelint_linter::Linter;
    /// use kubelint_source::SourceFile;
    ///
    /// let file = SourceFile::new("a.yaml", "kind: ConfigMap\n");
    /// let fixed = Linter::with_default_rules().fix(&file, Applicability::Safe).unwrap();
    /// assert_eq!(fixed.text, file.text());
    /// assert!(fixed.fixed.is_empty());
    /// ```
    pub fn fix(&self, file: &SourceFile, applicability: Applicability) -> Result<Fixed, FixError> {
        let mut current = file.clone();
        let mut remaining = self.lint(std::slice::from_ref(file)).diagnostics;
        let mut fixed = Vec::new();
        for pass in 0..=MAX_PASSES {
            let Some((new_text, applied)) = apply(current.text(), &remaining, applicability) else {
                break;
            };
            if pass == MAX_PASSES {
                let codes = codes(&remaining, &applied);
                return Err(FixError::NoConvergence { codes });
            }
            let new_file = SourceFile::new(file.path(), new_text);
            let new_remaining = self.lint(std::slice::from_ref(&new_file)).diagnostics;
            if syntax_errors(&new_remaining) > syntax_errors(&remaining) {
                let codes = codes(&remaining, &applied);
                return Err(FixError::BrokeYaml { codes });
            }
            let mut applied = applied.into_iter().peekable();
            fixed.extend(
                remaining
                    .into_iter()
                    .enumerate()
                    .filter_map(|(index, d)| applied.next_if_eq(&index).map(|_| d)),
            );
            current = new_file;
            remaining = new_remaining;
        }
        Ok(Fixed {
            text: current.text().to_owned(),
            fixed,
            remaining,
        })
    }
}

fn syntax_errors(diagnostics: &[Diagnostic]) -> usize {
    let code = InvalidYaml.meta().code;
    diagnostics.iter().filter(|d| d.code == code).count()
}

fn codes(diagnostics: &[Diagnostic], applied: &[usize]) -> Vec<&'static str> {
    let mut codes: Vec<_> = applied.iter().map(|&i| diagnostics[i].code).collect();
    codes.sort_unstable();
    codes.dedup();
    codes
}

/// Step 2 of the Autofix design: the new text and the applied indices, or `None`.
pub(crate) fn apply(
    text: &str,
    diagnostics: &[Diagnostic],
    applicability: Applicability,
) -> Option<(String, Vec<usize>)> {
    let mut taken: Vec<&Edit> = Vec::new();
    let mut applied = Vec::new();
    for (index, diagnostic) in diagnostics.iter().enumerate() {
        let Some(fix) = &diagnostic.fix else { continue };
        if fix.applicability == Applicability::Unsafe && applicability == Applicability::Safe {
            continue;
        }
        let before = taken.len();
        for edit in &fix.edits {
            let fits = usize::from(edit.range.end()) <= text.len()
                && text.is_char_boundary(edit.range.start().into())
                && text.is_char_boundary(edit.range.end().into())
                && !taken.iter().any(|other| overlaps(edit.range, other.range));
            if !fits {
                taken.truncate(before);
                break;
            }
            taken.push(edit);
        }
        if taken.len() > before {
            applied.push(index);
        }
    }
    if applied.is_empty() {
        return None;
    }
    taken.sort_by_key(|edit| (edit.range.start(), edit.range.end()));
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for edit in taken {
        out.push_str(&text[at..edit.range.start().into()]);
        out.push_str(&edit.replacement);
        at = edit.range.end().into();
    }
    out.push_str(&text[at..]);
    Some((out, applied))
}

/// Whether two edits cannot both apply (Autofix, step 2).
pub(crate) fn overlaps(a: TextRange, b: TextRange) -> bool {
    (a.start() < b.end() && b.start() < a.end()) || (a.is_empty() && b.is_empty() && a == b)
}

#[cfg(test)]
mod tests;
