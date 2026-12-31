//! `KL1xxx`: objects the Kubernetes API server would reject, or that cannot work as
//! written.

mod deprecated_api_version;
mod duplicate_container_name;
mod duplicate_env_name;
mod duplicate_object;
mod empty_selector;
mod invalid_annotation_key;
mod invalid_base64;
mod invalid_enum_value;
mod invalid_field_type;
mod invalid_label;
mod invalid_object_name;
mod invalid_resource_quantity;
mod invalid_type_field;
mod missing_api_version;
mod missing_kind;
mod missing_object_name;
mod missing_required_field;
mod non_string_env_value;
mod removed_api_version;
mod request_limit_mismatch;
mod selector_mismatch;
mod unknown_field;
mod zero_surge_and_unavailable;

pub use deprecated_api_version::DeprecatedApiVersion;
pub use duplicate_container_name::DuplicateContainerName;
pub use duplicate_env_name::DuplicateEnvName;
pub use duplicate_object::DuplicateObject;
pub use empty_selector::EmptySelector;
pub use invalid_annotation_key::InvalidAnnotationKey;
pub use invalid_base64::InvalidBase64;
pub use invalid_enum_value::InvalidEnumValue;
pub use invalid_field_type::InvalidFieldType;
pub use invalid_label::InvalidLabel;
pub use invalid_object_name::InvalidObjectName;
pub use invalid_resource_quantity::InvalidResourceQuantity;
pub use invalid_type_field::InvalidTypeField;
pub use missing_api_version::MissingApiVersion;
pub use missing_kind::MissingKind;
pub use missing_object_name::MissingObjectName;
pub use missing_required_field::MissingRequiredField;
pub use non_string_env_value::NonStringEnvValue;
pub use removed_api_version::RemovedApiVersion;
pub use request_limit_mismatch::RequestLimitMismatch;
pub use selector_mismatch::SelectorMismatch;
pub use unknown_field::UnknownField;
pub use zero_surge_and_unavailable::ZeroSurgeAndUnavailable;

use kubelint_diagnostics::{Applicability, Edit, Fix};
use kubelint_k8s::{BuiltinKind, GroupVersion, Object};
use kubelint_source::TextRange;
pub(in crate::rules) use kubelint_yaml::has_placeholder;
use kubelint_yaml::{Entry, Node, NodeKind, ResolvedScalar, Scalar};

use super::edit::plain_untagged;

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

/// A label value as it must be written to keep its text: quoted when a plain scalar would
/// read it as another type, `null` for a null.
pub(in crate::rules) fn label_text(node: &Node) -> String {
    match node.as_scalar() {
        Some(scalar) if scalar.needs_quotes() => format!("\"{}\"", scalar.value),
        Some(scalar) => scalar.value.clone(),
        None => "null".to_owned(),
    }
}

/// The range a diagnostic about `entry` points at: the whole `key: value` pair, or just
/// the key when the value is missing (its range is empty and sits after the colon) or an
/// alias (its range is that of the anchor, which comes first).
pub(in crate::rules) fn entry_range(entry: &Entry) -> TextRange {
    if entry.value.is_null() || entry.value.range.start() < entry.key.range.start() {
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

/// The start of a help line that ends with the value in quotes. Quotes alone do not make a
/// tagged value a string: `!!int "8080"` is still a number.
fn quote_advice(scalar: &Scalar) -> &'static str {
    if scalar.tag.is_some() {
        "remove the tag and quote the value"
    } else {
        "quote the value"
    }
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
