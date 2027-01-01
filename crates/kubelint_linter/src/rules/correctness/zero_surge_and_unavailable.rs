//! KL1014 `zero-surge-and-unavailable`.

use kubelint_diagnostics::Severity;
use kubelint_k8s::BuiltinKind;
use kubelint_yaml::{Node, NodeKind, ResolvedScalar};

use crate::rules::object_subject;
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports a Deployment or DaemonSet rolling update whose `maxSurge` and
/// `maxUnavailable` are both zero, as a number or a percentage, and from Kubernetes 1.37
/// a StatefulSet rolling update whose `maxUnavailable` is zero.
///
/// A missing or null field takes its default: `25%` for both fields of a Deployment, `0`
/// for `maxSurge` and `1` for `maxUnavailable` of a DaemonSet or StatefulSet. A
/// StatefulSet has no `maxSurge`. A strategy whose `type` is set to anything but
/// `RollingUpdate` is left alone.
pub struct ZeroSurgeAndUnavailable;

static META: RuleMeta = RuleMeta {
    code: "KL1014",
    name: "zero-surge-and-unavailable",
    category: Category::Correctness,
    default_severity: Severity::Error,
    default_enabled: true,
    fix: None,
    summary: "A rolling update with `maxSurge` and `maxUnavailable` both zero, or a StatefulSet's `maxUnavailable` of zero.",
    explanation: include_str!("zero_surge_and_unavailable.md"),
};

impl Rule for ZeroSurgeAndUnavailable {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let object = cx.object();
        let (strategy_field, surge) = match object.builtin_kind() {
            Some(BuiltinKind::Deployment) => ("strategy", Surge::DefaultsToQuarter),
            Some(BuiltinKind::DaemonSet) => ("updateStrategy", Surge::DefaultsToZero),
            Some(BuiltinKind::StatefulSet) if cx.kubernetes_version().minor() >= 37 => {
                ("updateStrategy", Surge::Absent)
            }
            _ => return,
        };
        let Some(strategy) = object.node().get_path(&["spec", strategy_field]) else {
            return;
        };
        if !strategy.get("type").is_none_or(|kind| {
            kind.is_kubernetes_null()
                || kind.is_kubernetes_empty()
                || kind.as_str() == Some("RollingUpdate")
        }) {
            return;
        }
        let Some(update) = strategy.get("rollingUpdate") else {
            return;
        };
        let Some(unavailable) = update.get("maxUnavailable").filter(|node| is_zero(node)) else {
            return;
        };
        let message = |clause: &str| {
            format!(
                "{} has a rolling update with {clause}",
                object_subject(object)
            )
        };
        if surge == Surge::Absent {
            let diagnostic = cx
                .diagnostic(
                    unavailable.range,
                    message("`maxUnavailable` 0, and a StatefulSet has no `maxSurge`"),
                )
                .with_help("set `maxUnavailable` above 0, or leave it out for the default of 1");
            cx.report(diagnostic);
            return;
        }
        let surge_node = update
            .get("maxSurge")
            .filter(|node| !node.is_kubernetes_null());
        let clause = match surge_node {
            Some(node) if is_zero(node) => "`maxSurge` and `maxUnavailable` both 0",
            None if surge == Surge::DefaultsToZero => {
                "`maxUnavailable` 0, and `maxSurge` defaults to 0"
            }
            _ => return,
        };
        let mut diagnostic = cx
            .diagnostic(unavailable.range, message(clause))
            .with_help("set `maxSurge` above 0 to start new pods before old ones stop, or `maxUnavailable` above 0 to stop old pods first");
        if let Some(surge) = surge_node {
            diagnostic = diagnostic
                .with_secondary(cx.label(surge.range).with_message("`maxSurge` is 0 here"));
        }
        cx.report(diagnostic);
    }
}

/// What `maxSurge` means for a kind's rolling update.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Surge {
    /// A Deployment's, which defaults to `25%`.
    DefaultsToQuarter,
    /// A DaemonSet's, which defaults to 0.
    DefaultsToZero,
    /// A StatefulSet has no `maxSurge`.
    Absent,
}

/// Whether an int-or-string value means zero: `0`, `0.0` (which kubectl sends as `0`), or
/// a string of zeros with an optional sign and `%`, such as `0%` or `"0"`. The server
/// rejects such a string when it is not a percentage, and also counts it as 0.
fn is_zero(node: &Node) -> bool {
    let NodeKind::Scalar(scalar) = &node.kind else {
        return false;
    };
    match scalar.resolve_kubernetes() {
        ResolvedScalar::Int(number) => number == 0,
        ResolvedScalar::Float(number) => number == 0.0,
        ResolvedScalar::String => {
            let text = scalar.value.trim_start_matches(['+', '-']);
            let digits = text.strip_suffix('%').unwrap_or(text);
            !digits.is_empty() && digits.bytes().all(|b| b == b'0')
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests;
