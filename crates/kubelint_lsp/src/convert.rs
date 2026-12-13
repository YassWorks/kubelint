//! kubelint's diagnostics and byte ranges in the protocol's terms.

use kubelint_diagnostics::{Diagnostic, Severity};
use kubelint_source::{SourceFile, TextRange, TextSize};
use lsp_types::{
    ClientCapabilities, Code, CodeDescription, DiagnosticRelatedInformation, DiagnosticSeverity,
    Location, Position, PositionEncodingKind, Range, Uri,
};

const RULE_DOCS: &str = "https://github.com/YassWorks/kubelint/blob/main/docs/rules";

/// How the `character` of a position counts: UTF-8 bytes or UTF-16 code units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Encoding {
    Utf8,
    Utf16,
}

impl Encoding {
    /// UTF-8 when the client offers it, else UTF-16, which every client supports.
    pub(crate) fn negotiate(capabilities: &ClientCapabilities) -> Self {
        let offered = capabilities
            .general
            .as_ref()
            .and_then(|general| general.position_encodings.as_ref());
        if offered.is_some_and(|kinds| kinds.contains(&PositionEncodingKind::UTF8)) {
            Self::Utf8
        } else {
            Self::Utf16
        }
    }

    pub(crate) fn kind(self) -> PositionEncodingKind {
        match self {
            Self::Utf8 => PositionEncodingKind::UTF8,
            Self::Utf16 => PositionEncodingKind::UTF16,
        }
    }
}

pub(crate) fn diagnostic(
    file: &SourceFile,
    uri: &Uri,
    diagnostic: &Diagnostic,
    encoding: Encoding,
) -> lsp_types::Diagnostic {
    let message = match &diagnostic.help {
        Some(help) => format!("{}\nhelp: {help}", diagnostic.message),
        None => diagnostic.message.clone(),
    };
    let related: Vec<_> = diagnostic
        .secondary
        .iter()
        .map(|label| DiagnosticRelatedInformation {
            location: Location {
                uri: uri.clone(),
                range: range(file, label.range, encoding),
            },
            message: label.message.clone().unwrap_or_default(),
        })
        .collect();
    lsp_types::Diagnostic {
        range: range(file, diagnostic.primary.range, encoding),
        severity: Some(match diagnostic.severity {
            Severity::Error => DiagnosticSeverity::Error,
            Severity::Warning => DiagnosticSeverity::Warning,
            Severity::Info => DiagnosticSeverity::Information,
        }),
        code: Some(Code::String(diagnostic.code.to_owned())),
        code_description: Uri::parse(&format!("{RULE_DOCS}/{}.md", diagnostic.code))
            .ok()
            .map(|href| CodeDescription { href }),
        source: Some("kubelint".to_owned()),
        message: message.into(),
        related_information: (!related.is_empty()).then_some(related),
        ..lsp_types::Diagnostic::default()
    }
}

pub(crate) fn range(file: &SourceFile, range: TextRange, encoding: Encoding) -> Range {
    Range {
        start: position(file, range.start(), encoding),
        end: position(file, range.end(), encoding),
    }
}

pub(crate) fn position(file: &SourceFile, offset: TextSize, encoding: Encoding) -> Position {
    let at = file.line_index().line_col(file.text(), offset);
    Position {
        line: at.line - 1,
        character: match encoding {
            Encoding::Utf8 => at.utf8_col,
            Encoding::Utf16 => at.utf16_col,
        } - 1,
    }
}
