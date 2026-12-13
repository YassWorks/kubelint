//! Quick fixes: each finding's fix, and a comment that silences the finding's line.

use std::collections::{HashMap, HashSet};

use kubelint_diagnostics::{Applicability, Diagnostic};
use kubelint_linter::Linter;
use kubelint_linter::Rule as _;
use kubelint_linter::rules::{self, syntax::InvalidYaml};
use kubelint_source::{SourceFile, TextSize};
use lsp_types::{
    CodeAction, CodeActionKind, CodeActionParams, CodeActionResponse, Range, TextEdit, Uri,
    WorkspaceEdit,
};

use crate::convert::{self, Encoding};

/// The quick fixes of the findings whose range touches the requested one, in the
/// findings' order: the fix first, then the comment. `found` pairs each finding with
/// its published form.
pub(crate) fn code_actions(
    params: &CodeActionParams,
    file: &SourceFile,
    found: &[(Diagnostic, lsp_types::Diagnostic)],
    linter: &Linter,
    encoding: Encoding,
) -> Vec<CodeActionResponse> {
    let only = params.context.only.as_ref();
    if only.is_some_and(|kinds| !kinds.contains(&CodeActionKind::QuickFix)) {
        return Vec::new();
    }
    let uri = &params.text_document.uri;
    let wanted = params.range;
    let mut commented = HashSet::new();
    let mut actions = Vec::new();
    for (diagnostic, shown) in found {
        if shown.range.end < wanted.start || wanted.end < shown.range.start {
            continue;
        }
        let name = rules::meta(diagnostic.code).map_or(diagnostic.code, |meta| meta.name);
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
            actions.push(action(title, uri, edits, shown, safe));
        }
        let line = shown.range.start.line;
        if !commented.insert((line, diagnostic.code)) {
            continue;
        }
        if let Some((at, comment)) = comment(file, found, diagnostic, line, linter) {
            let start = convert::position(file, at, encoding);
            let edit = TextEdit {
                range: Range { start, end: start },
                new_text: comment,
            };
            let title = format!("Disable {name} ({}) for this line", diagnostic.code);
            actions.push(action(title, uri, vec![edit], shown, false));
        }
    }
    actions
}

/// Where to insert a `kubelint-disable-next-line` comment for `diagnostic`, whose
/// finding starts on the 0-based `line`, and its text. `None` when the comment would
/// not silence exactly the findings of that rule on that line, or would change other
/// findings: a line that continues a multi-line scalar, one that holds only a comment,
/// or a value whose anchor or tag is on the line above.
fn comment(
    file: &SourceFile,
    found: &[(Diagnostic, lsp_types::Diagnostic)],
    diagnostic: &Diagnostic,
    line: u32,
    linter: &Linter,
) -> Option<(TextSize, String)> {
    let code = diagnostic.code;
    if code == InvalidYaml.meta().code {
        return None;
    }
    let range = file.line_index().line_range(file.text(), line + 1)?;
    let text = &file.text()[range];
    let bom = text
        .strip_prefix('\u{feff}')
        .map_or(0, |_| '\u{feff}'.len_utf8());
    let text = &text[bom..];
    let indent = &text[..text.len() - text.trim_start_matches([' ', '\t']).len()];
    let comment = format!(
        "{indent}# kubelint-disable-next-line {code}{}",
        file.line_ending()
    );
    let at = range.start() + TextSize::try_from(bom).ok()?;
    let mut edited = file.text().to_owned();
    edited.insert_str(usize::from(at), &comment);
    let after = linter
        .lint(&[SourceFile::new(file.path(), edited)])
        .diagnostics;
    let silenced = |(found, shown): &(Diagnostic, lsp_types::Diagnostic)| {
        found.code == code && shown.range.start.line == line
    };
    let expected: Vec<_> = (found.iter())
        .filter(|pair| !silenced(pair))
        .map(|(found, _)| (found.code, &found.message))
        .collect();
    let left: Vec<_> = (after.iter())
        .map(|found| (found.code, &found.message))
        .collect();
    (left == expected).then_some((at, comment))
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
