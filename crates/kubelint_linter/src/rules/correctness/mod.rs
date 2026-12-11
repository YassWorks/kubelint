//! `KL1xxx`: objects the Kubernetes API server would reject, or that cannot work as
//! written.

mod deprecated_api_version;
mod duplicate_container_name;
mod duplicate_env_name;
mod duplicate_object;
mod invalid_enum_value;
mod invalid_field_type;
mod invalid_label;
mod invalid_object_name;
mod invalid_resource_quantity;
mod missing_api_version;
mod missing_kind;
mod missing_object_name;
mod missing_required_field;
mod non_string_env_value;
mod removed_api_version;
mod selector_mismatch;
#[cfg(test)]
mod tests;
mod unknown_field;

pub use deprecated_api_version::DeprecatedApiVersion;
pub use duplicate_container_name::DuplicateContainerName;
pub use duplicate_env_name::DuplicateEnvName;
pub use duplicate_object::DuplicateObject;
pub use invalid_enum_value::InvalidEnumValue;
pub use invalid_field_type::InvalidFieldType;
pub use invalid_label::InvalidLabel;
pub use invalid_object_name::InvalidObjectName;
pub use invalid_resource_quantity::InvalidResourceQuantity;
pub use missing_api_version::MissingApiVersion;
pub use missing_kind::MissingKind;
pub use missing_object_name::MissingObjectName;
pub use missing_required_field::MissingRequiredField;
pub use non_string_env_value::NonStringEnvValue;
pub use removed_api_version::RemovedApiVersion;
pub use selector_mismatch::SelectorMismatch;
pub use unknown_field::UnknownField;

use kubelint_diagnostics::{Applicability, Edit, Fix};
use kubelint_k8s::{BuiltinKind, GroupVersion, Object};
use kubelint_source::TextRange;
use kubelint_yaml::{Entry, Node, NodeKind, ResolvedScalar, Scalar, ScalarStyle};

/// What is wrong with one of the two type fields, `apiVersion` and `kind`.
enum TypeField<'a> {
    /// The key is absent.
    Missing,
    /// The key is there, but its value is null, empty or only whitespace. Kubernetes
    /// treats this exactly like a missing field.
    Empty(&'a Entry),
}

/// Checks the type field `key` of `object`. `None` when it has a usable value.
///
/// A value of the wrong type (a number, a mapping) is not reported here: that is a
/// schema problem, and the rule that cannot decide stays silent.
fn check_type_field<'a>(object: Object<'a>, key: &str) -> Option<TypeField<'a>> {
    let Some(entry) = object.node().get_entry(key) else {
        return Some(TypeField::Missing);
    };
    is_empty(&entry.value).then_some(TypeField::Empty(entry))
}

/// Whether `object` has no `metadata` key and is not an item of a `kind: List`, which
/// makes it more likely a configuration file (`kustomization.yaml`, a Helm index) than
/// an API object.
fn lacks_metadata(object: Object<'_>) -> bool {
    object.metadata().is_none() && !object.is_list_item()
}

/// Whether `object` is a built-in kind, so a missing type field is a mistake and not a
/// file of another tool.
fn is_builtin_kind(object: Object<'_>) -> bool {
    object
        .kind()
        .and_then(|kind| kind.as_str())
        .and_then(BuiltinKind::parse)
        .is_some()
}

fn is_empty(value: &Node) -> bool {
    match &value.kind {
        NodeKind::Null => true,
        NodeKind::Scalar(scalar) => {
            scalar.resolve_kubernetes() == ResolvedScalar::Null || scalar.value.trim().is_empty()
        }
        NodeKind::Mapping(_) | NodeKind::Sequence(_) => false,
    }
}

/// The range a diagnostic about `entry` points at: the whole `key: value` pair, or just
/// the key when the value is missing (its range is empty and sits after the colon).
fn entry_range(entry: &Entry) -> TextRange {
    if entry.value.is_null() {
        entry.key.range
    } else {
        entry.key.range.cover(entry.value.range)
    }
}

/// Where a diagnostic about a missing field of `object` points: the `other` type field
/// when present (`kind: Deployment` for a missing `apiVersion`), otherwise the object's
/// first key.
fn missing_field_range(object: Object<'_>, other: &str) -> TextRange {
    if let Some(entry) = object.node().get_entry(other) {
        return entry_range(entry);
    }
    object
        .node()
        .entries()
        .next()
        .map_or(object.range(), |entry| entry.key.range)
}

/// `text` for a message: values longer than 40 characters are cut after 32, so a
/// 250-character name does not swamp the line.
fn shown(text: &str) -> String {
    match text.char_indices().nth(32) {
        Some((end, _)) if text.chars().count() > 40 => format!("{}...", &text[..end]),
        _ => text.to_owned(),
    }
}

/// The help of KL1104 and KL1105 that names the `apiVersion` to use, sending the user to
/// the rule's explanation when the fields changed.
fn use_api_version(replacement: GroupVersion<'_>, fields_changed: bool, code: &str) -> String {
    if fields_changed {
        format!(
            "use `apiVersion: {replacement}`, and update the fields it changed \
             (`kubelint rule {code}`)"
        )
    } else {
        format!("use `apiVersion: {replacement}`")
    }
}

/// Whether `value` holds a placeholder of a template tool (`{{ .Values.name }}`,
/// `${NAME}`, `$(NAME)`, `$NAME`), so its final text is unknown.
fn has_placeholder(value: &str) -> bool {
    value.contains("{{")
        || value.split('$').skip(1).any(|rest| {
            rest.starts_with(|c: char| matches!(c, '{' | '(' | '_') || c.is_ascii_alphabetic())
        })
}

/// The safe fix that quotes a plain scalar, which keeps the characters as written and
/// makes them a string. `None` when the scalar is not plain, when its range does not
/// cover exactly its text, or when it has an explicit tag.
fn quote_fix(text: &str, node: &Node) -> Option<Fix> {
    let scalar = plain_untagged(text, node)?;
    Some(Fix {
        applicability: Applicability::Safe,
        edits: vec![Edit {
            range: node.range,
            replacement: format!("\"{}\"", scalar.value),
        }],
    })
}

/// `node` as a plain scalar whose text is its value, with no tag: one a fix can rewrite
/// without changing an escape, an anchor or a tag.
fn plain_untagged<'a>(text: &str, node: &'a Node) -> Option<&'a Scalar> {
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
