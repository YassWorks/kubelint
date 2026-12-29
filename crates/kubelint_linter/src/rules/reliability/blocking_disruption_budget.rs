//! KL3006 `blocking-disruption-budget`.

use kubelint_diagnostics::Severity;
use kubelint_k8s::BuiltinKind;
use kubelint_yaml::{Node, ResolvedScalar, Scalar};

use crate::rules::correctness::entry_range;
use crate::rules::{object_subject, string_value};
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports a PodDisruptionBudget that allows no disruption: `maxUnavailable` of zero, or
/// `minAvailable: 100%`.
///
/// A budget without a selector covers no pod, and the API server rejects one that sets
/// both fields, so both are skipped. Any other `minAvailable` is skipped too, because what
/// it allows depends on the number of pods.
pub struct BlockingDisruptionBudget;

static META: RuleMeta = RuleMeta {
    code: "KL3006",
    name: "blocking-disruption-budget",
    category: Category::Reliability,
    default_severity: Severity::Warning,
    default_enabled: false,
    fix: None,
    summary: "A PodDisruptionBudget that allows no ready pod to be evicted.",
    explanation: include_str!("blocking_disruption_budget.md"),
};

impl Rule for BlockingDisruptionBudget {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let object = cx.object();
        if object.builtin_kind() != Some(BuiltinKind::PodDisruptionBudget) {
            return;
        }
        let Some(spec) = object.node().get("spec") else {
            return;
        };
        let set = |field| {
            spec.get_entry(field)
                .filter(|entry| !entry.value.is_kubernetes_null())
        };
        if spec.get("selector").and_then(Node::as_mapping).is_none() {
            return;
        }
        let (field, entry) = match (set("maxUnavailable"), set("minAvailable")) {
            (Some(entry), None) if is_zero(&entry.value) => ("maxUnavailable", entry),
            (None, Some(entry)) if percentage(&entry.value) == Some(100) => ("minAvailable", entry),
            _ => return,
        };
        let value = entry.value.as_str().unwrap_or_default();
        cx.report(
            cx.diagnostic(
                entry_range(entry),
                format!(
                    "{} allows no ready pod to be evicted (`{field}: {value}`)",
                    object_subject(object)
                ),
            )
            .with_help(
                "for the pods of a Deployment or StatefulSet, use `maxUnavailable: 1` so \
                 that a node drain can evict them one at a time",
            ),
        );
    }
}

/// Whether an int-or-string value is `0`, `0.0` (which kubectl sends as `0`) or `0%`.
fn is_zero(node: &Node) -> bool {
    match node.as_scalar().map(Scalar::resolve_kubernetes) {
        Some(ResolvedScalar::Int(number)) => number == 0,
        Some(ResolvedScalar::Float(number)) => number == 0.0,
        _ => percentage(node) == Some(0),
    }
}

/// The number of a percentage the API server accepts: digits, then `%`.
fn percentage(node: &Node) -> Option<u32> {
    let digits = string_value(node)?.strip_suffix('%')?;
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}
