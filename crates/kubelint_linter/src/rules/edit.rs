//! Edits that fixes share: reading a scalar a fix may rewrite, and setting a field.

use kubelint_diagnostics::{Applicability, Edit, Fix};
use kubelint_k8s::Container;
use kubelint_source::{TextRange, TextSize};
use kubelint_yaml::{Node, NodeKind, Scalar, ScalarStyle};

use crate::ObjectContext;

/// `node` as a plain scalar whose text is its value, with no tag: one a fix can rewrite
/// without changing an escape, an anchor or a tag.
pub(super) fn plain_untagged<'a>(text: &str, node: &'a Node) -> Option<&'a Scalar> {
    let scalar = node.as_scalar()?;
    let plain = scalar.style == ScalarStyle::Plain
        && text[node.range] == scalar.value
        && !has_tag(&text[..node.range.start().into()]);
    plain.then_some(scalar)
}

/// Whether the scalar that starts right after `before` has an explicit tag, such as
/// `!!int` or `!<tag:yaml.org,2002:int>`. The scalar's range leaves the tag and the
/// anchor out, and quoting a tagged value does not make it a string: kubectl rejects
/// `!!int "12"`. In flow style a tag can follow the `:` of its key with no space.
fn has_tag(before: &str) -> bool {
    let mut rest = before.trim_end();
    loop {
        if rest.ends_with('>') {
            return true;
        }
        let start = rest
            .char_indices()
            .rev()
            .find(|&(_, c)| c.is_whitespace() || matches!(c, ':' | ',' | '[' | '{'))
            .map_or(0, |(index, c)| index + c.len_utf8());
        let token = &rest[start..];
        if token.starts_with('!') {
            return true;
        }
        if !token.starts_with('&') {
            return false;
        }
        rest = rest[..start].trim_end();
    }
}

/// The edit that sets the field at `path` below `mapping` to `value`, a plain scalar,
/// creating the mappings on the way. A value already there is replaced when it is a
/// plain untagged scalar or missing (`key:`), and a mapping on the way that is null
/// becomes a flow mapping. A new entry goes after the last one of its mapping, in the
/// mapping's style, with `line_ending` before it in block style.
///
/// `None` when the edit could change something else or break the YAML: a key written
/// twice or brought in by a merge key (`<<`), a value of another type on the way, a
/// tagged or quoted value, a missing value after a tag or an anchor (`key: !!null`), or a block mapping whose end or indentation cannot be found
/// (its last value is a block scalar, or its first key does not start its line).
pub(super) fn set_field(
    text: &str,
    mapping: &Node,
    path: &[&str],
    value: &str,
    line_ending: &str,
) -> Option<Edit> {
    let (key, rest) = path.split_first()?;
    let entries = mapping.as_mapping()?;
    if entries.iter().any(|entry| entry.origin != 0) {
        return None;
    }
    let mut found = entries.iter().filter(|entry| entry.key_str() == Some(key));
    let Some(entry) = found.next() else {
        return append_entry(text, mapping, path, value, line_ending);
    };
    if found.next().is_some() {
        return None;
    }
    if entry.value.as_mapping().is_some() && !rest.is_empty() {
        return set_field(text, &entry.value, rest, value, line_ending);
    }
    let replacement = flow_value(rest, value);
    if matches!(entry.value.kind, NodeKind::Null) {
        let colon = colon_after(text, entry.key.range.end())?;
        let after = text[usize::from(colon)..].trim_start_matches([' ', '\t']);
        if !after.is_empty() && !after.starts_with(['\r', '\n', '#', ',', '}']) {
            return None;
        }
        return Some(Edit {
            range: TextRange::empty(colon),
            replacement: format!(" {replacement}"),
        });
    }
    plain_untagged(text, &entry.value)?;
    if !rest.is_empty() && !entry.value.is_kubernetes_null() {
        return None;
    }
    Some(Edit {
        range: entry.value.range,
        replacement,
    })
}

/// `value` written at `path` in flow style: `false`, or `a: {b: false}` below `a`.
fn flow_value(path: &[&str], value: &str) -> String {
    path.iter()
        .rev()
        .fold(value.to_owned(), |inner, key| format!("{{{key}: {inner}}}"))
}

/// The offset right after the `:` that follows a key ending at `end`, when only
/// spaces come between them.
fn colon_after(text: &str, end: TextSize) -> Option<TextSize> {
    let start = usize::from(end);
    let gap = text[start..].find(|c: char| c != ' ' && c != '\t')?;
    let colon = start + gap;
    text[colon..].starts_with(':').then_some(())?;
    size(colon + 1)
}

fn is_flow(text: &str, mapping: &Node) -> bool {
    text[mapping.range].starts_with('{')
}

/// The edit that adds the entry `path[0]` to `mapping`, holding `value` at the rest of
/// `path`.
fn append_entry(
    text: &str,
    mapping: &Node,
    path: &[&str],
    value: &str,
    line_ending: &str,
) -> Option<Edit> {
    let (key, rest) = path.split_first()?;
    let last = mapping.as_mapping()?.last();
    if is_flow(text, mapping) {
        let (offset, separator) = match last {
            None => (size(usize::from(mapping.range.end()) - 1)?, ""),
            Some(entry) if matches!(entry.value.kind, NodeKind::Null) => return None,
            Some(entry) => (entry.value.range.end(), ", "),
        };
        let inner = flow_value(rest, value);
        return Some(Edit {
            range: TextRange::empty(offset),
            replacement: format!("{separator}{key}: {inner}"),
        });
    }
    let first = mapping.as_mapping()?.first()?;
    let indent = indentation(text, first.key.range.start())?;
    let leaf = last_leaf(mapping);
    let end = match &leaf.kind {
        NodeKind::Null => colon_after(text, leaf.range.end())?,
        NodeKind::Scalar(scalar)
            if matches!(scalar.style, ScalarStyle::Literal | ScalarStyle::Folded) =>
        {
            return None;
        }
        _ => mapping.range.end(),
    };
    let offset = line_end(text, end)?;
    let mut lines = vec![format!("{indent}{key}:")];
    for (depth, key) in rest.iter().enumerate() {
        lines.push(format!("{indent}{}{key}:", "  ".repeat(depth + 1)));
    }
    let lines = lines.join(line_ending);
    Some(Edit {
        range: TextRange::empty(offset),
        replacement: format!("{line_ending}{lines} {value}"),
    })
}

/// The spaces that put a new key under the key starting at `start`, when only spaces and
/// sequence dashes come before it on its line.
fn indentation(text: &str, start: TextSize) -> Option<String> {
    let before = &text[..usize::from(start)];
    let line = &before[before.rfind('\n').map_or(0, |index| index + 1)..];
    line.chars()
        .all(|c| c == ' ' || c == '-')
        .then(|| " ".repeat(line.len()))
}

/// The end of the line where a node ends at `end`, before its line ending, when only
/// spaces and a comment follow the node on that line.
fn line_end(text: &str, end: TextSize) -> Option<TextSize> {
    let start = usize::from(end);
    let line = &text[start..];
    let line = &line[..line.find('\n').unwrap_or(line.len())];
    let line = line.strip_suffix('\r').unwrap_or(line);
    let rest = line.trim_start_matches([' ', '\t']);
    (rest.is_empty() || rest.starts_with('#')).then_some(())?;
    size(start + line.len())
}

fn size(offset: usize) -> Option<TextSize> {
    u32::try_from(offset).ok().map(TextSize::new)
}

/// The node written last inside `node`.
fn last_leaf(node: &Node) -> &Node {
    match &node.kind {
        NodeKind::Mapping(entries) => entries.last().map_or(node, |entry| last_leaf(&entry.value)),
        NodeKind::Sequence(items) => items.last().map_or(node, last_leaf),
        NodeKind::Scalar(_) | NodeKind::Null => node,
    }
}

#[cfg(test)]
mod tests;

/// An unsafe fix that sets `securityContext.<field>` of `container` to `value` through
/// [`set_field`]. Unsafe, as it changes what the container may do.
pub(super) fn set_security_context(
    cx: &ObjectContext<'_>,
    container: Container<'_>,
    field: &str,
    value: &str,
) -> Option<Fix> {
    let path = ["securityContext", field];
    let edit = set_field(
        cx.file().text(),
        container.node(),
        &path,
        value,
        cx.line_ending(),
    )?;
    Some(Fix {
        applicability: Applicability::Unsafe,
        edits: vec![edit],
    })
}
