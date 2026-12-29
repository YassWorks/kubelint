//! KL1014 `zero-surge-and-unavailable`.

use kubelint_diagnostics::Severity;
use kubelint_k8s::BuiltinKind;
use kubelint_yaml::{Node, NodeKind, ResolvedScalar};

use crate::rules::object_subject;
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports a Deployment or DaemonSet rolling update whose `maxSurge` and
/// `maxUnavailable` are both zero, as a number or a percentage.
///
/// A missing or null field takes its default: `25%` for both fields of a Deployment, `0`
/// for `maxSurge` and `1` for `maxUnavailable` of a DaemonSet. A strategy whose `type`
/// is set to anything but `RollingUpdate` is left alone.
pub struct ZeroSurgeAndUnavailable;

static META: RuleMeta = RuleMeta {
    code: "KL1014",
    name: "zero-surge-and-unavailable",
    category: Category::Correctness,
    default_severity: Severity::Error,
    default_enabled: true,
    fix: None,
    summary: "A rolling update with `maxSurge` and `maxUnavailable` both zero.",
    explanation: include_str!("zero_surge_and_unavailable.md"),
};

impl Rule for ZeroSurgeAndUnavailable {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let object = cx.object();
        let (strategy_field, surge_defaults_to_zero) = match object.builtin_kind() {
            Some(BuiltinKind::Deployment) => ("strategy", false),
            Some(BuiltinKind::DaemonSet) => ("updateStrategy", true),
            _ => return,
        };
        let Some(strategy) = object.node().get_path(&["spec", strategy_field]) else {
            return;
        };
        let rolling = strategy
            .get("type")
            .is_none_or(|kind| kind.is_kubernetes_null() || kind.as_str() == Some("RollingUpdate"));
        if !rolling {
            return;
        }
        let Some(update) = strategy.get("rollingUpdate") else {
            return;
        };
        let Some(unavailable) = update.get("maxUnavailable").filter(|node| is_zero(node)) else {
            return;
        };
        let surge = update
            .get("maxSurge")
            .filter(|node| !node.is_kubernetes_null());
        let message = match surge {
            Some(surge) if is_zero(surge) => format!(
                "{} has a rolling update with `maxSurge` and `maxUnavailable` both 0",
                object_subject(object)
            ),
            None if surge_defaults_to_zero => format!(
                "{} has a rolling update with `maxUnavailable` 0, and `maxSurge` defaults to 0",
                object_subject(object)
            ),
            _ => return,
        };
        let mut diagnostic = cx
            .diagnostic(unavailable.range, message)
            .with_help("set `maxSurge` above 0 to start new pods before old ones stop, or `maxUnavailable` above 0 to stop old pods first");
        if let Some(surge) = surge {
            diagnostic = diagnostic
                .with_secondary(cx.label(surge.range).with_message("`maxSurge` is 0 here"));
        }
        cx.report(diagnostic);
    }
}

/// Whether an int-or-string value is zero: `0`, or a percentage of zero such as `0%`.
fn is_zero(node: &Node) -> bool {
    let NodeKind::Scalar(scalar) = &node.kind else {
        return false;
    };
    match scalar.resolve_kubernetes() {
        ResolvedScalar::Int(number) => number == 0,
        ResolvedScalar::Uint(number) => number == 0,
        ResolvedScalar::String => scalar
            .value
            .strip_suffix('%')
            .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b == b'0')),
        _ => false,
    }
}
