//! KL1013 `request-limit-mismatch`.

use std::cmp::Ordering;

use kubelint_diagnostics::Severity;
use kubelint_k8s::Quantity;
use kubelint_yaml::{Node, NodeKind, ResolvedScalar, has_placeholder};

use crate::rules::container_subject;
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports a request above the limit of the same resource, in a container or in the
/// pod-level `resources`, and a request that differs from its limit or has none for a
/// resource the server does not let a node overcommit (an extended resource such as
/// `nvidia.com/gpu`, or `hugepages-<size>`).
///
/// Quantities are compared exactly, as `resource.Quantity.Cmp` does, and YAML numbers
/// by the value YAML reads (`010` is 8). A value that does not parse, or a negative one,
/// is left to KL1007, and a value Kubernetes does not keep exactly is skipped. The server
/// skips the pod-level comparison in a Windows pod (`spec.os.name: windows`), and so does
/// this rule.
pub struct RequestLimitMismatch;

static META: RuleMeta = RuleMeta {
    code: "KL1013",
    name: "request-limit-mismatch",
    category: Category::Correctness,
    default_severity: Severity::Error,
    default_enabled: true,
    fix: None,
    summary: "A resource request above its limit, or without an equal limit where the resource cannot be overcommitted.",
    explanation: include_str!("request_limit_mismatch.md"),
};

impl Rule for RequestLimitMismatch {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let Some(pod) = cx.object().pod_spec() else {
            return;
        };
        for container in pod.containers() {
            check_requirements(cx, container.resources(), &container_subject(container));
        }
        let windows =
            pod.node().get_path(&["os", "name"]).and_then(Node::as_str) == Some("windows");
        if !windows {
            check_requirements(cx, pod.node().get("resources"), "the pod");
        }
    }
}

fn check_requirements(cx: &mut ObjectContext<'_>, resources: Option<&Node>, subject: &str) {
    let Some(requests) = resources.and_then(|resources| resources.get("requests")) else {
        return;
    };
    let limits = resources.and_then(|resources| resources.get("limits"));
    for entry in requests.entries() {
        let Some(resource) = entry.key.as_str() else {
            continue;
        };
        let Some(requested) = nanos(&entry.value) else {
            continue;
        };
        let exact = !overcommit_allowed(resource);
        let limit = limits
            .and_then(|limits| limits.get(resource))
            .filter(|limit| !limit.is_kubernetes_null());
        let Some(limit) = limit else {
            if exact && !has_placeholder(resource) {
                let message = format!(
                    "`{resource}` request `{}` of {subject} has no limit, and this resource \
                     cannot be overcommitted",
                    text(&entry.value)
                );
                cx.report(
                    cx.diagnostic(entry.key.range, message)
                        .with_help(HELP_NO_LIMIT),
                );
            }
            continue;
        };
        let Some(limited) = nanos(limit) else {
            continue;
        };
        let relation = match requested.cmp(&limited) {
            Ordering::Greater => "is above",
            Ordering::Less if exact => "is below",
            _ => continue,
        };
        let mut message = format!(
            "`{resource}` request `{}` of {subject} {relation} its limit `{}`",
            text(&entry.value),
            text(limit)
        );
        if exact {
            message.push_str(", and this resource cannot be overcommitted");
        }
        cx.report(
            cx.diagnostic(entry.value.range, message)
                .with_secondary(cx.label(limit.range).with_message("limit set here"))
                .with_help(if exact { HELP_EXACT } else { HELP_ABOVE }),
        );
    }
}

const HELP_ABOVE: &str = "lower the request to the limit or below, or raise the limit";

const HELP_NO_LIMIT: &str =
    "set a limit equal to the request, or move the value to `limits`: the request defaults to it";

const HELP_EXACT: &str =
    "set the request equal to the limit, or remove the request: it defaults to the limit";

/// The value of a quantity of zero or more, in nanos.
fn nanos(node: &Node) -> Option<i128> {
    let NodeKind::Scalar(scalar) = &node.kind else {
        return None;
    };
    // kubectl sends a YAML number as the value YAML reads, not as its text.
    let number = match scalar.resolve_kubernetes() {
        ResolvedScalar::Int(number) => number.to_string(),
        ResolvedScalar::Uint(number) => number.to_string(),
        ResolvedScalar::Float(number) if number.is_finite() => number.to_string(),
        // Kubernetes trims surrounding whitespace before parsing (`Quantity.UnmarshalJSON`).
        ResolvedScalar::String => scalar.value.trim().to_owned(),
        _ => return None,
    };
    let quantity = Quantity::parse(&number).ok()?;
    if quantity.is_negative() {
        return None;
    }
    quantity.as_nanos()
}

fn text(node: &Node) -> &str {
    node.as_str().map_or("", str::trim)
}

/// Whether a node may promise more of `resource` than it has: the native resources
/// (`cpu`, `memory`, names without a `/` or under `kubernetes.io/`) except huge pages
/// (`IsOvercommitAllowed` in `pkg/apis/core/helper/helpers.go`).
fn overcommit_allowed(resource: &str) -> bool {
    let native = !resource.contains('/') || resource.contains("kubernetes.io/");
    native && !resource.starts_with("hugepages-")
}
