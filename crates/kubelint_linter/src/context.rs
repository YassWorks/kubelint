//! What a rule sees while it runs, and how it reports findings.

use std::cell::OnceCell;

use kubelint_diagnostics::{Diagnostic, Label, Severity};
use kubelint_k8s::Object;
use kubelint_schema::{KubernetesVersion, Problem, Schema};
use kubelint_source::{FileId, SourceFile, TextRange};

use crate::RuleMeta;

/// One Kubernetes object of the run, with the file it came from.
#[derive(Debug, Clone, Copy)]
pub struct LintObject<'a> {
    pub file: FileId,
    pub object: Object<'a>,
}

/// An object of one file and what every rule shares about it.
pub(crate) struct CheckedObject<'a> {
    object: Object<'a>,
    schema_problems: OnceCell<Vec<Problem<'a>>>,
}

impl<'a> CheckedObject<'a> {
    pub(crate) fn new(object: Object<'a>) -> Self {
        Self {
            object,
            schema_problems: OnceCell::new(),
        }
    }
}

/// Builds diagnostics with the running rule's code and configured severity.
struct Reporter<D> {
    meta: &'static RuleMeta,
    severity: Severity,
    diagnostics: D,
}

impl<D> Reporter<D> {
    fn diagnostic(&self, file: FileId, range: TextRange, message: String) -> Diagnostic {
        Diagnostic::new(
            self.meta.code,
            self.severity,
            message,
            Label::new(file, range),
        )
    }
}

/// The context of [`Rule::check_object`](crate::Rule::check_object): one object and the
/// file it is in.
pub struct ObjectContext<'a> {
    file_id: FileId,
    file: &'a SourceFile,
    checked: &'a CheckedObject<'a>,
    kubernetes_version: KubernetesVersion,
    reporter: Reporter<Vec<Diagnostic>>,
}

impl<'a> ObjectContext<'a> {
    pub(crate) fn new(
        file_id: FileId,
        file: &'a SourceFile,
        checked: &'a CheckedObject<'a>,
        kubernetes_version: KubernetesVersion,
        meta: &'static RuleMeta,
        severity: Severity,
    ) -> Self {
        Self {
            file_id,
            file,
            checked,
            kubernetes_version,
            reporter: Reporter {
                meta,
                severity,
                diagnostics: Vec::new(),
            },
        }
    }

    pub(crate) fn into_diagnostics(self) -> Vec<Diagnostic> {
        self.reporter.diagnostics
    }

    pub fn object(&self) -> Object<'a> {
        self.checked.object
    }

    /// What the schema of [`kubernetes_version`](Self::kubernetes_version) finds wrong
    /// in the object, computed once for all the rules of the run.
    pub fn schema_problems(&self) -> &'a [Problem<'a>] {
        self.checked
            .schema_problems
            .get_or_init(|| Schema::embedded(self.kubernetes_version).validate(self.checked.object))
    }

    /// The file the object is in.
    pub fn file(&self) -> &'a SourceFile {
        self.file
    }

    /// The line ending a fix writes with a line break: the one that ends the file's
    /// first line, or `\n` in a file of one line.
    pub fn line_ending(&self) -> &'static str {
        let text = self.file.text();
        match text.find('\n') {
            Some(end) if text[..end].ends_with('\r') => "\r\n",
            _ => "\n",
        }
    }

    /// The Kubernetes version the run checks against (`--kubernetes-version`).
    pub fn kubernetes_version(&self) -> KubernetesVersion {
        self.kubernetes_version
    }

    /// A diagnostic for the running rule pointing at `range` in this object's file, with
    /// the rule's code and configured severity. Add help or labels, then pass it to
    /// [`report`](Self::report).
    pub fn diagnostic(&self, range: TextRange, message: impl Into<String>) -> Diagnostic {
        self.reporter
            .diagnostic(self.file_id, range, message.into())
    }

    /// A label for `range` in this object's file, for secondary locations.
    pub fn label(&self, range: TextRange) -> Label {
        Label::new(self.file_id, range)
    }

    pub fn report(&mut self, diagnostic: Diagnostic) {
        self.reporter.diagnostics.push(diagnostic);
    }
}

/// The context of [`Rule::check_all`](crate::Rule::check_all): every object of the run.
pub struct RunContext<'a> {
    files: &'a [SourceFile],
    objects: &'a [LintObject<'a>],
    reporter: Reporter<&'a mut Vec<Diagnostic>>,
}

impl<'a> RunContext<'a> {
    pub(crate) fn new(
        files: &'a [SourceFile],
        objects: &'a [LintObject<'a>],
        meta: &'static RuleMeta,
        severity: Severity,
        diagnostics: &'a mut Vec<Diagnostic>,
    ) -> Self {
        Self {
            files,
            objects,
            reporter: Reporter {
                meta,
                severity,
                diagnostics,
            },
        }
    }

    /// Every object of the run, ordered by file and then by position.
    pub fn objects(&self) -> &'a [LintObject<'a>] {
        self.objects
    }

    /// The file with this id, if it is part of the run.
    pub fn file(&self, id: FileId) -> Option<&'a SourceFile> {
        self.files.get(usize::try_from(id.0).ok()?)
    }

    /// A diagnostic for the running rule pointing at `range` in `file`. See
    /// [`ObjectContext::diagnostic`].
    pub fn diagnostic(
        &self,
        file: FileId,
        range: TextRange,
        message: impl Into<String>,
    ) -> Diagnostic {
        self.reporter.diagnostic(file, range, message.into())
    }

    pub fn report(&mut self, diagnostic: Diagnostic) {
        self.reporter.diagnostics.push(diagnostic);
    }
}
