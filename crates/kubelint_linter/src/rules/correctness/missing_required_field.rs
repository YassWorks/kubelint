//! KL1103 `missing-required-field`.

use kubelint_diagnostics::Severity;
use kubelint_schema::{ProblemKind, Schema};
use kubelint_source::TextRange;
use kubelint_yaml::{Entry, Node};

use super::has_placeholder;
use crate::rules::object_subject;
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports a field that the API server rejects an object without, such as the
/// `selector` of a Deployment or the `name` of a container. Only the fields in
/// `REJECTED_WHEN_MISSING` are reported: the OpenAPI `required` lists also name fields
/// the server fills in or accepts as missing. A mapping with a key that holds a template
/// placeholder is skipped, as the key may become the missing field.
pub struct MissingRequiredField;

static META: RuleMeta = RuleMeta {
    code: "KL1103",
    name: "missing-required-field",
    category: Category::Correctness,
    default_severity: Severity::Error,
    default_enabled: true,
    summary: "A field the Kubernetes API server requires is absent.",
    explanation: include_str!("missing_required_field.md"),
};

/// Each definition, then each field it requires and the help for adding it. Each field
/// has an end to end case in the rule's fixture.
const REJECTED_WHEN_MISSING: &[(&str, &[(&str, &str)])] = &[
    (
        "io.k8s.api.apps.v1.DaemonSetSpec",
        &[("selector", SELECTOR), ("template", TEMPLATE)],
    ),
    (
        "io.k8s.api.apps.v1.DeploymentSpec",
        &[("selector", SELECTOR), ("template", TEMPLATE)],
    ),
    (
        "io.k8s.api.apps.v1.ReplicaSetSpec",
        &[("selector", SELECTOR)],
    ),
    (
        "io.k8s.api.apps.v1.StatefulSetSpec",
        &[("selector", SELECTOR), ("template", TEMPLATE)],
    ),
    (
        "io.k8s.api.core.v1.Container",
        &[(
            "name",
            "add a `name` that no other container of the pod uses",
        )],
    ),
    (
        "io.k8s.api.core.v1.ContainerPort",
        &[(
            "containerPort",
            "add the `containerPort` number the container listens on",
        )],
    ),
];

const SELECTOR: &str = "add a `selector` with `matchLabels` that the pod template's labels match";
const TEMPLATE: &str =
    "add a pod `template` with the labels of the selector and at least one container";

impl Rule for MissingRequiredField {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let object = cx.object();
        for problem in Schema::embedded(cx.kubernetes_version()).validate(object) {
            let ProblemKind::MissingField {
                object: mapping,
                field,
                definition: Some(definition),
            } = problem.kind
            else {
                continue;
            };
            let Some(help) = help(definition, field) else {
                continue;
            };
            if mapping
                .entries()
                .any(|entry| entry.key.as_str().is_some_and(has_placeholder))
            {
                continue;
            }
            let message = format!("{} has no `{}`", object_subject(object), problem.path);
            cx.report(
                cx.diagnostic(range(mapping, field), message)
                    .with_help(help),
            );
        }
    }
}

fn help(definition: &str, field: &str) -> Option<&'static str> {
    let (_, fields) = REJECTED_WHEN_MISSING
        .iter()
        .find(|&&(name, _)| name == definition)?;
    fields
        .iter()
        .find(|&&(name, _)| name == field)
        .map(|&(_, help)| help)
}

/// The field's key when it is written with a null value, else the first key of the
/// mapping that lacks it, so the finding stays on one line, or the whole node when it
/// has no key (`{}`, or a null list item). A key that a `<<` merge key copied in keeps
/// the range of its anchor, so only keys inside the mapping count.
fn range(mapping: &Node, field: &str) -> TextRange {
    let own = |entry: &&Entry| mapping.range.contains_range(entry.key.range);
    mapping
        .get_entry(field)
        .filter(own)
        .or_else(|| mapping.entries().find(own))
        .map_or(mapping.range, |entry| entry.key.range)
}
