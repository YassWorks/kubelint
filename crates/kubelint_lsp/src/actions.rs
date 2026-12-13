//! Quick fixes: each finding's fix, and a comment that silences the finding's line.

use std::collections::HashMap;

use kubelint_diagnostics::{Applicability, Diagnostic};
use kubelint_linter::Rule as _;
use kubelint_linter::rules::{self, syntax::InvalidYaml};
use kubelint_source::SourceFile;
use lsp_types::{
    CodeAction, CodeActionKind, CodeActionParams, CodeActionResponse, Position, Range, TextEdit,
    Uri, WorkspaceEdit,
};

use crate::convert::{self, Encoding};

/// The quick fixes of the findings whose range touches the requested one, in the
/// findings' order: the fix first, then the comment.
pub(crate) fn code_actions(
    params: &CodeActionParams,
    file: &SourceFile,
    diagnostics: &[Diagnostic],
    encoding: Encoding,
) -> Vec<CodeActionResponse> {
    let only = params.context.only.as_ref();
    if only.is_some_and(|kinds| !kinds.contains(&CodeActionKind::QuickFix)) {
        return Vec::new();
    }
    let uri = &params.text_document.uri;
    let wanted = params.range;
    let mut actions = Vec::new();
    for diagnostic in diagnostics {
        let shown = convert::diagnostic(file, uri, diagnostic, encoding);
        if shown.range.end < wanted.start || wanted.end < shown.range.start {
            continue;
        }
        let name = rules::ALL
            .iter()
            .map(|rule| rule.meta())
            .find(|meta| meta.code == diagnostic.code)
            .map_or(diagnostic.code, |meta| meta.name);
        if let Some(fix) = &diagnostic.fix {
            let safe = fix.applicability == Applicability::Safe;
            let edits = (fix.edits.iter())
                .map(|edit| TextEdit {
                    range: convert::range(file, edit.range, encoding),
                    new_text: edit.replacement.clone(),
                })
                .collect();
            let title = if safe {
                format!("Fix {name} ({})", diagnostic.code)
            } else {
                format!("Fix {name} ({}, unsafe)", diagnostic.code)
            };
            actions.push(action(title, uri, edits, &shown, safe));
        }
        if diagnostic.code != InvalidYaml.meta().code {
            let line = convert::position(file, diagnostic.primary.range.start(), encoding).line;
            let text = file
                .line_index()
                .line_range(file.text(), line + 1)
                .map_or("", |range| &file.text()[range]);
            let indent = &text[..text.len() - text.trim_start_matches([' ', '\t']).len()];
            let start = Position { line, character: 0 };
            let comment = TextEdit {
                range: Range { start, end: start },
                new_text: format!(
                    "{indent}# kubelint-disable-next-line {}{}",
                    diagnostic.code,
                    file.line_ending()
                ),
            };
            let title = format!("Disable {name} ({}) for this line", diagnostic.code);
            actions.push(action(title, uri, vec![comment], &shown, false));
        }
    }
    actions
}

fn action(
    title: String,
    uri: &Uri,
    edits: Vec<TextEdit>,
    diagnostic: &lsp_types::Diagnostic,
    preferred: bool,
) -> CodeActionResponse {
    CodeActionResponse::CodeAction(CodeAction {
        title,
        kind: Some(CodeActionKind::QuickFix),
        diagnostics: Some(vec![diagnostic.clone()]),
        is_preferred: preferred.then_some(true),
        edit: Some(WorkspaceEdit {
            changes: Some(HashMap::from([(uri.clone(), edits)])),
            ..WorkspaceEdit::default()
        }),
        ..CodeAction::default()
    })
}
