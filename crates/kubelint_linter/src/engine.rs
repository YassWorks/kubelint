//! The lint engine: parse files, find objects, run rules, sort the findings.

use kubelint_diagnostics::{Diagnostic, Severity};
use kubelint_schema::KubernetesVersion;
use kubelint_source::{FileId, SourceFile, TextRange};
use kubelint_yaml::Parse;
use rayon::prelude::*;

use crate::context::{CheckedObject, LintObject, ObjectContext, RunContext};
use crate::rules::syntax::{InvalidEncoding, InvalidSuppression, InvalidYaml};
use crate::suppression::Suppressions;
use crate::{Rule, rules};

/// A rule switched on for a run, with the severity it reports at.
#[derive(Clone, Copy)]
pub struct EnabledRule {
    pub rule: &'static dyn Rule,
    /// The severity of its findings (its default, or a configured override).
    pub severity: Severity,
}

impl EnabledRule {
    /// Enables `rule` at its default severity.
    pub fn new(rule: &'static dyn Rule) -> Self {
        Self {
            rule,
            severity: rule.meta().default_severity,
        }
    }
}

impl std::fmt::Debug for EnabledRule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EnabledRule")
            .field("code", &self.rule.meta().code)
            .field("severity", &self.severity)
            .finish()
    }
}

/// The result of [`Linter::lint`].
#[derive(Debug, Default)]
pub struct LintResult {
    /// Findings sorted by file, then byte offset, then rule code.
    pub diagnostics: Vec<Diagnostic>,
    pub objects_checked: usize,
}

/// Runs a fixed set of rules over files.
#[derive(Debug, Clone)]
pub struct Linter {
    rules: Vec<EnabledRule>,
    kubernetes_version: KubernetesVersion,
}

impl Linter {
    /// A linter that checks against the latest supported Kubernetes version.
    pub fn new(rules: Vec<EnabledRule>) -> Self {
        Self {
            rules,
            kubernetes_version: KubernetesVersion::LATEST,
        }
    }

    #[must_use]
    pub fn with_kubernetes_version(self, version: KubernetesVersion) -> Self {
        Self {
            kubernetes_version: version,
            ..self
        }
    }

    pub fn kubernetes_version(&self) -> KubernetesVersion {
        self.kubernetes_version
    }

    /// A linter running every built-in rule that is enabled by default, at its default
    /// severity.
    pub fn with_default_rules() -> Self {
        Self::new(
            rules::ALL
                .iter()
                .filter(|rule| rule.meta().default_enabled)
                .map(|&rule| EnabledRule::new(rule))
                .collect(),
        )
    }

    pub fn rules(&self) -> &[EnabledRule] {
        &self.rules
    }

    /// Lints `files`. A file's [`FileId`] is its index in the slice.
    ///
    /// Files are independent until the cross-object rules run, so parsing, per-object
    /// rules and suppression comments are handled for each file in parallel (`rayon`).
    /// Cross-object rules ([`Rule::check_all`]) then run once over every object. The
    /// findings are sorted by file, byte offset and rule code, so the result does not
    /// depend on thread scheduling.
    ///
    /// YAML syntax errors are always reported as KL0001, whatever rules are enabled;
    /// the other documents of a file with an error are still checked. Findings silenced
    /// by suppression comments (`# kubelint-disable-line KL1001`) or by an object's
    /// `kubelint/ignore` annotation are dropped; KL0003 reports the suppressions that
    /// cannot work.
    pub fn lint(&self, files: &[SourceFile]) -> LintResult {
        let parses: Vec<_> = files
            .par_iter()
            .map(|file| kubelint_yaml::parse(file.text()))
            .collect();
        let per_file: Vec<FileLint<'_>> = files
            .par_iter()
            .zip(&parses)
            .enumerate()
            .map(|(index, (file, parse))| {
                self.lint_file(
                    FileId(u32::try_from(index).unwrap_or(u32::MAX)),
                    file,
                    parse,
                )
            })
            .collect();

        let objects: Vec<LintObject<'_>> = per_file
            .iter()
            .flat_map(|lint| lint.objects.iter().copied())
            .collect();
        let mut cross_object = Vec::new();
        for enabled in &self.rules {
            let mut cx = RunContext::new(
                files,
                &objects,
                enabled.rule.meta(),
                enabled.severity,
                &mut cross_object,
            );
            enabled.rule.check_all(&mut cx);
        }
        cross_object.retain(|diagnostic| {
            let index = diagnostic.primary.file.0 as usize;
            match (files.get(index), per_file.get(index)) {
                (Some(file), Some(lint)) => !lint.suppressions.suppresses(file, diagnostic),
                _ => true,
            }
        });

        let mut diagnostics: Vec<Diagnostic> = per_file
            .into_iter()
            .flat_map(|lint| lint.diagnostics)
            .chain(cross_object)
            .collect();
        for diagnostic in &mut diagnostics {
            let index = diagnostic.primary.file.0 as usize;
            let (Some(parse), Some(file)) = (parses.get(index), files.get(index)) else {
                continue;
            };
            // Writing the text back would replace the invalid bytes with U+FFFD.
            let invalid = !file.replaced().is_empty();
            diagnostic.fix = diagnostic.fix.take().filter(|fix| {
                !invalid
                    && !fix.edits.iter().any(|edit| {
                        parse
                            .aliased
                            .iter()
                            .any(|&range| touches(edit.range, range))
                    })
            });
        }
        diagnostics.sort_by(|a, b| {
            (a.primary.file, a.primary.range.start(), a.code).cmp(&(
                b.primary.file,
                b.primary.range.start(),
                b.code,
            ))
        });
        LintResult {
            diagnostics,
            objects_checked: objects.len(),
        }
    }

    fn enabled(&self, code: &str) -> Option<&EnabledRule> {
        self.rules
            .iter()
            .find(|enabled| enabled.rule.meta().code == code)
    }

    /// Everything that needs only one file: its objects, its syntax errors, its invalid
    /// suppression comments and the per-object findings, minus the suppressed ones.
    fn lint_file<'a>(&self, id: FileId, file: &'a SourceFile, parse: &'a Parse) -> FileLint<'a> {
        let objects: Vec<LintObject<'a>> = parse
            .documents
            .iter()
            .flat_map(kubelint_k8s::objects)
            .map(|object| LintObject { file: id, object })
            .collect();

        let mut diagnostics: Vec<Diagnostic> = parse
            .errors
            .iter()
            .map(|error| InvalidYaml::diagnostic(id, error))
            .collect();
        if let Some(enabled) = self.enabled(InvalidEncoding.meta().code) {
            diagnostics.extend(InvalidEncoding::diagnostics(id, file, enabled.severity));
        }
        if let Some(enabled) = self.enabled(InvalidSuppression.meta().code) {
            diagnostics.extend(InvalidSuppression::diagnostics(
                id,
                &parse.comments,
                &objects,
                enabled.severity,
            ));
        }
        let checked: Vec<CheckedObject<'_>> = objects
            .iter()
            .map(|lint_object| CheckedObject::new(lint_object.object))
            .collect();
        for enabled in &self.rules {
            let meta = enabled.rule.meta();
            for checked in &checked {
                let mut cx = ObjectContext::new(
                    id,
                    file,
                    checked,
                    self.kubernetes_version,
                    meta,
                    enabled.severity,
                );
                enabled.rule.check_object(&mut cx);
                diagnostics.extend(cx.into_diagnostics());
            }
        }

        let suppressions = Suppressions::new(file, &parse.comments, &objects);
        diagnostics.retain(|diagnostic| !suppressions.suppresses(file, diagnostic));
        FileLint {
            objects,
            diagnostics,
            suppressions,
        }
    }
}

/// Whether `edit` changes the text of `anchored`: it shares a byte with it, or inserts
/// inside it or at either end.
fn touches(edit: TextRange, anchored: TextRange) -> bool {
    edit.intersect(anchored)
        .is_some_and(|common| !common.is_empty() || edit.is_empty())
}

/// The part of a run that [`Linter::lint_file`] computes for one file.
struct FileLint<'a> {
    objects: Vec<LintObject<'a>>,
    diagnostics: Vec<Diagnostic>,
    suppressions: Suppressions,
}

#[cfg(test)]
mod tests;
