//! KL1015 `invalid-annotation-key`.

use std::borrow::Cow;

use kubelint_diagnostics::Severity;
use kubelint_k8s::{MAX_LABEL_LENGTH, Object, PodSpec, ValidationErrorKind, is_qualified_name};
use kubelint_yaml::{Node, ResolvedScalar};

use super::invalid_label::key_suggestion;
use super::{has_placeholder, shown};
use crate::rules::string_value;
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports an annotation key that is not a qualified name, an optional DNS subdomain
/// prefix and `/` followed by a name of at most 63 characters, in the object's
/// `metadata.annotations`, its pod template's and its ephemeral volume claim templates'.
/// The server checks the key in lowercase, so capital letters in the prefix are accepted.
pub struct InvalidAnnotationKey;

static META: RuleMeta = RuleMeta {
    code: "KL1015",
    name: "invalid-annotation-key",
    category: Category::Correctness,
    default_severity: Severity::Error,
    default_enabled: true,
    fix: None,
    summary: "An annotation key that is not a valid qualified name.",
    explanation: include_str!("invalid_annotation_key.md"),
};

impl Rule for InvalidAnnotationKey {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        for annotations in annotation_maps(cx.object()) {
            for entry in annotations.entries() {
                let Some(key) = key_text(&entry.key) else {
                    continue;
                };
                if has_placeholder(&key) {
                    continue;
                }
                let Err(error) = is_qualified_name(&go_lowercase(&key)) else {
                    continue;
                };
                let message = format!("annotation key `{}` is invalid: {error}", shown(&key));
                let suggested = match error.kind {
                    ValidationErrorKind::Format(_) => key_suggestion(&key),
                    _ => None,
                };
                let help = format!(
                    "write the key as an optional DNS prefix and `/`, then up to \
                     {MAX_LABEL_LENGTH} letters, digits, `-`, `_` and `.`, for example `{}`",
                    suggested.as_deref().unwrap_or("example.com/owner")
                );
                cx.report(cx.diagnostic(entry.key.range, message).with_help(help));
            }
        }
    }
}

/// The key as kubectl sends it: an integer as its digits. `None` for a key that YAML
/// reads as a float, a boolean or null, which kubectl sends in another spelling.
fn key_text(key: &Node) -> Option<Cow<'_, str>> {
    match key.as_scalar()?.resolve_kubernetes() {
        ResolvedScalar::Int(number) => Some(Cow::Owned(number.to_string())),
        ResolvedScalar::Uint(number) => Some(Cow::Owned(number.to_string())),
        _ => string_value(key).map(Cow::Borrowed),
    }
}

/// Lowercases `key` one character at a time, as Go's `strings.ToLower` does: `İ` becomes
/// `i`, where Rust's `to_lowercase` gives two characters.
fn go_lowercase(key: &str) -> String {
    key.chars()
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect()
}

const CLAIM_ANNOTATIONS: [&str; 4] = [
    "ephemeral",
    "volumeClaimTemplate",
    "metadata",
    "annotations",
];

/// The annotation maps the server validates: the object's, its pod template's and its
/// ephemeral volumes' claim templates', but not a CronJob's `jobTemplate.metadata` or a
/// StatefulSet's `volumeClaimTemplates`.
fn annotation_maps(object: Object<'_>) -> impl Iterator<Item = &Node> {
    let own = object.annotations();
    let pod = object.pod_spec();
    let template = pod
        .and_then(PodSpec::annotations)
        .filter(|template| own.map(|own| own.range) != Some(template.range));
    let claims = pod
        .into_iter()
        .flat_map(PodSpec::volumes)
        .filter_map(|volume| volume.get_path(&CLAIM_ANNOTATIONS));
    own.into_iter().chain(template).chain(claims)
}
