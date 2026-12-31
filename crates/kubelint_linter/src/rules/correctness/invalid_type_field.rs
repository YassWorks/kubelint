//! KL1016 `invalid-type-field`.

use kubelint_diagnostics::{Applicability, Edit, Fix, Severity};
use kubelint_k8s::{BuiltinKind, Object};
use kubelint_schema::Schema;
use kubelint_yaml::{Entry, NodeKind, ResolvedScalar};

use super::{is_builtin_kind, lacks_metadata, plain_untagged};
use crate::rules::string_value;
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports an `apiVersion` or `kind` that is not a string, or a kind in the wrong case.
pub struct InvalidTypeField;

static META: RuleMeta = RuleMeta {
    code: "KL1016",
    name: "invalid-type-field",
    category: Category::Correctness,
    default_severity: Severity::Error,
    default_enabled: true,
    fix: Some(Applicability::Safe),
    summary: "An `apiVersion` or `kind` that is not a string, or a built-in kind in the wrong case.",
    explanation: include_str!("invalid_type_field.md"),
};

impl Rule for InvalidTypeField {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let object = cx.object();
        if !lacks_metadata(object) || is_builtin_kind(object) {
            let example = BuiltinKind::Deployment;
            check_string(cx, object, "apiVersion", example.api_version());
            check_string(cx, object, "kind", example.as_str());
        }
        check_case(cx, object);
    }
}

fn check_string(cx: &mut ObjectContext<'_>, object: Object<'_>, key: &str, example: &str) {
    let Some(entry) = object.node().get_entry(key) else {
        return;
    };
    let what = match &entry.value.kind {
        NodeKind::Null => return,
        NodeKind::Mapping(_) => "a mapping",
        NodeKind::Sequence(_) => "a list",
        NodeKind::Scalar(scalar) => match scalar.resolve_kubernetes() {
            ResolvedScalar::Bool(_) => "a boolean",
            ResolvedScalar::Int(_) | ResolvedScalar::Uint(_) => "a number",
            ResolvedScalar::Float(number) if number.is_finite() => "a number",
            _ => return,
        },
    };
    let message = format!("`{key}` is {what}, not a string, so kubectl cannot read the object");
    cx.report(
        cx.diagnostic(entry.value.range, message)
            .with_help(format!("write it as a string, such as `{key}: {example}`")),
    );
}

fn check_case(cx: &mut ObjectContext<'_>, object: Object<'_>) {
    let Some(gvk) = object.gvk().filter(|_| {
        object.api_version().and_then(string_value).is_some()
            && object.kind().and_then(string_value).is_some()
    }) else {
        return;
    };
    let schema = Schema::embedded(cx.kubernetes_version());
    if schema.lookup(gvk).is_some() {
        return;
    }
    let Some(known) = schema.kinds().find_map(|((group, _, kind), _)| {
        (group == gvk.group && kind != gvk.kind && kind.eq_ignore_ascii_case(gvk.kind))
            .then_some(kind)
    }) else {
        return;
    };
    let Some(entry) = object.node().get_entry("kind") else {
        return;
    };
    let message = format!(
        "kind `{}` is written in the wrong case: Kubernetes calls it `{known}`",
        gvk.kind
    );
    let mut diagnostic = cx
        .diagnostic(entry.value.range, message)
        .with_help(format!("write `kind: {known}`"));
    diagnostic.fix = rename_fix(cx.file().text(), entry, known);
    cx.report(diagnostic);
}

/// Replaces the kind's text, unless it is quoted or tagged.
fn rename_fix(text: &str, entry: &Entry, known: &str) -> Option<Fix> {
    plain_untagged(text, &entry.value).map(|_| Fix {
        applicability: Applicability::Safe,
        edits: vec![Edit {
            range: entry.value.range,
            replacement: known.to_owned(),
        }],
    })
}

#[cfg(test)]
mod tests;
