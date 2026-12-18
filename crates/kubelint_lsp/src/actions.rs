//! Quick fixes (each finding's fix, and a comment that silences the finding's line) and
//! the `source.fixAll.kubelint` action, which applies every safe fix of a document.

use std::collections::{HashMap, HashSet};

use kubelint_diagnostics::{Applicability, Diagnostic};
use kubelint_linter::Linter;
use kubelint_linter::Rule as _;
use kubelint_linter::rules::{self, syntax::InvalidYaml};
use kubelint_source::{SourceFile, TextRange, TextSize};
use lsp_types::{
    CodeAction, CodeActionKind, CodeActionParams, CodeActionResponse, CodeActionTriggerKind, Range,
    TextEdit, Uri, WorkspaceEdit,
};

use crate::convert::{self, Encoding};

const FIX_ALL: CodeActionKind = CodeActionKind::new("source.fixAll.kubelint");

pub(crate) const KINDS: [CodeActionKind; 2] = [CodeActionKind::QuickFix, FIX_ALL];

/// The actions `params` asks for: the quick fixes of the findings whose range touches the
/// requested one, then the action that applies every safe fix. `found` pairs each
/// finding with its published form. A request that the client sent on its own without
/// naming a kind gets no fix all action, since building it runs the whole fix loop.
pub(crate) fn code_actions(
    params: &CodeActionParams,
    file: &SourceFile,
    found: &[(Diagnostic, lsp_types::Diagnostic)],
    linter: &Linter,
    encoding: Encoding,
) -> Vec<CodeActionResponse> {
    let mut actions = Vec::new();
    if wanted(params, &CodeActionKind::QuickFix) {
        actions = quick_fixes(params, file, found, linter, encoding);
    }
    let automatic = params.context.trigger_kind == Some(CodeActionTriggerKind::Automatic);
    if wanted(params, &FIX_ALL) && (params.context.only.is_some() || !automatic) {
        let uri = &params.text_document.uri;
        actions.extend(fix_all(uri, file, found, linter, encoding));
    }
    actions
}

/// Whether `params` asks for actions of `kind`: it names no kind, or a kind that is
/// `kind` or one of its parents (`source` holds `source.fixAll`).
fn wanted(params: &CodeActionParams, kind: &CodeActionKind) -> bool {
    let kind = kind.as_str();
    (params.context.only.as_ref()).is_none_or(|only| {
        only.iter().any(|parent| {
            let parent = parent.as_str();
            kind.strip_prefix(parent)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        })
    })
}

/// The quick fixes of the findings whose range touches the requested one, in the
/// findings' order: the fix first, then the comment.
fn quick_fixes(
    params: &CodeActionParams,
    file: &SourceFile,
    found: &[(Diagnostic, lsp_types::Diagnostic)],
    linter: &Linter,
    encoding: Encoding,
) -> Vec<CodeActionResponse> {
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

/// An action that applies every safe fix of the document, as `kubelint check --fix`
/// does, with one edit that replaces the text between the first and the last byte that
/// change. `None` when no finding has a safe fix, or the fixes fail.
fn fix_all(
    uri: &Uri,
    file: &SourceFile,
    found: &[(Diagnostic, lsp_types::Diagnostic)],
    linter: &Linter,
    encoding: Encoding,
) -> Option<CodeActionResponse> {
    let safe = |(diagnostic, _): &(Diagnostic, lsp_types::Diagnostic)| {
        (diagnostic.fix.as_ref()).is_some_and(|fix| fix.applicability == Applicability::Safe)
    };
    if !found.iter().any(safe) {
        return None;
    }
    let fixed = linter.fix(file, Applicability::Safe).ok()?;
    let (old, new) = (file.text(), fixed.text.as_str());
    let mut start = std::iter::zip(old.bytes(), new.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    while !old.is_char_boundary(start) {
        start -= 1;
    }
    let mut end = std::iter::zip(old[start..].bytes().rev(), new[start..].bytes().rev())
        .take_while(|(a, b)| a == b)
        .count();
    while !old.is_char_boundary(old.len() - end) || !new.is_char_boundary(new.len() - end) {
        end -= 1;
    }
    if start == old.len() - end && start == new.len() - end {
        return None;
    }
    let range = TextRange::new(
        TextSize::try_from(start).ok()?,
        TextSize::try_from(old.len() - end).ok()?,
    );
    let edit = TextEdit {
        range: convert::range(file, range, encoding),
        new_text: new[start..new.len() - end].to_owned(),
    };
    Some(CodeActionResponse::CodeAction(CodeAction {
        title: "Fix every finding with a safe fix (kubelint)".to_owned(),
        kind: Some(FIX_ALL),
        edit: Some(WorkspaceEdit {
            changes: Some(HashMap::from([(uri.clone(), vec![edit])])),
            ..WorkspaceEdit::default()
        }),
        ..CodeAction::default()
    }))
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
