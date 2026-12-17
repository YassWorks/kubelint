//! KL1012 `empty-selector`.

use kubelint_diagnostics::Severity;
use kubelint_k8s::BuiltinKind;
use kubelint_yaml::Node;

use super::label_text;
use crate::rules::object_subject;
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports a Deployment, ReplicaSet, DaemonSet or StatefulSet whose `spec.selector` has
/// no labels and no expressions. A missing or null selector is KL1103's, and a
/// `matchLabels` or `matchExpressions` of the wrong type is a schema problem.
pub struct EmptySelector;

static META: RuleMeta = RuleMeta {
    code: "KL1012",
    name: "empty-selector",
    category: Category::Correctness,
    default_severity: Severity::Error,
    default_enabled: true,
    fix: None,
    summary: "A workload's selector is empty.",
    explanation: include_str!("empty_selector.md"),
};

impl Rule for EmptySelector {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let object = cx.object();
        if !matches!(
            object.builtin_kind(),
            Some(
                BuiltinKind::Deployment
                    | BuiltinKind::ReplicaSet
                    | BuiltinKind::DaemonSet
                    | BuiltinKind::StatefulSet
            )
        ) {
            return;
        }
        let Some(entry) = object
            .node()
            .get("spec")
            .and_then(|spec| spec.get_entry("selector"))
        else {
            return;
        };
        let selector = &entry.value;
        if selector.as_mapping().is_none()
            || !empty(selector.get("matchLabels"), Node::as_mapping)
            || !empty(selector.get("matchExpressions"), Node::as_sequence)
        {
            return;
        }
        let message = format!("{} has an empty `spec.selector`", object_subject(object));
        let label = object
            .node()
            .get_path(&["spec", "template", "metadata", "labels"])
            .into_iter()
            .flat_map(Node::entries)
            .filter(|entry| !entry.value.is_kubernetes_null())
            .find_map(|entry| Some((entry.key_str()?, label_text(&entry.value))));
        let help = match label {
            Some((key, value)) => format!(
                "select the pod template's labels in `matchLabels`, for example `{key}: {value}`"
            ),
            None => "select the pod template's labels in `matchLabels`".to_owned(),
        };
        cx.report(cx.diagnostic(entry.key.range, message).with_help(help));
    }
}

/// Absent, null or an empty collection.
fn empty<T>(field: Option<&Node>, collection: fn(&Node) -> Option<&[T]>) -> bool {
    field.is_none_or(|node| {
        node.is_kubernetes_null() || collection(node).is_some_and(<[T]>::is_empty)
    })
}
