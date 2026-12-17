//! KL0004 `invalid-encoding`.

use kubelint_diagnostics::{Diagnostic, Label, Severity};
use kubelint_source::{Encoding, FileId, SourceFile};

use crate::{Category, Rule, RuleMeta};

/// Reports each sequence of bytes that does not decode: as UTF-8, or as UTF-16 in a file
/// that starts with its byte order mark.
///
/// The bytes are known only when the file is read, so the engine reports them itself
/// when the rule is enabled, as it does for KL0003.
pub struct InvalidEncoding;

static META: RuleMeta = RuleMeta {
    code: "KL0004",
    name: "invalid-encoding",
    category: Category::Syntax,
    default_severity: Severity::Error,
    default_enabled: true,
    fix: None,
    summary: "The file has bytes that do not decode as UTF-8 or UTF-16.",
    explanation: include_str!("invalid_encoding.md"),
};

impl InvalidEncoding {
    pub(crate) fn diagnostics(
        id: FileId,
        file: &SourceFile,
        severity: Severity,
    ) -> Vec<Diagnostic> {
        let encoding = match file.encoding() {
            Encoding::Utf8 => "UTF-8",
            Encoding::Utf16 { .. } => "UTF-16",
        };
        let message =
            format!("invalid {encoding}: kubectl reads these bytes as `\u{fffd}` (U+FFFD)");
        file.replaced()
            .iter()
            .map(|&range| {
                Diagnostic::new(META.code, severity, message.clone(), Label::new(id, range))
                    .with_help("save the file as UTF-8")
            })
            .collect()
    }
}

impl Rule for InvalidEncoding {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }
}
