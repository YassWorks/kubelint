//! KL1013 `request-limit-mismatch`.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use kubelint_diagnostics::Severity;
use kubelint_k8s::{BuiltinKind, Container, ContainerKind, PodSpec, Quantity};
use kubelint_yaml::{Entry, Node, NodeKind, ResolvedScalar, has_placeholder};

use crate::rules::{container_range, container_subject};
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
/// this rule. It also reports a container limit above the pod-level limit of the same
/// resource, for an init container only from Kubernetes 1.38, as the server does, and a
/// pod-level request or huge pages limit below what the containers add up to. In a
/// `LimitRange` item, it reports the values the server finds out of order.
pub struct RequestLimitMismatch;

static META: RuleMeta = RuleMeta {
    code: "KL1013",
    name: "request-limit-mismatch",
    category: Category::Correctness,
    default_severity: Severity::Error,
    default_enabled: true,
    fix: None,
    summary: "A resource request above its limit, or without an equal limit where the resource cannot be overcommitted, a container limit above the pod's, a pod-level request below the containers' requests, or LimitRange values out of order.",
    explanation: include_str!("request_limit_mismatch.md"),
};

impl Rule for RequestLimitMismatch {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        if cx.object().builtin_kind() == Some(BuiltinKind::LimitRange) {
            limit_range::check(cx);
            return;
        }
        let Some(pod) = cx.object().pod_spec() else {
            return;
        };
        let windows =
            pod.node().get_path(&["os", "name"]).and_then(Node::as_str) == Some("windows");
        let pod_limits = pod
            .node()
            .get_path(&["resources", "limits"])
            .filter(|_| !windows);
        let init_checked = cx.kubernetes_version().minor() >= 38;
        let mut container_limits = Vec::new();
        for container in pod.containers() {
            check_requirements(
                cx,
                container.resources(),
                &container_subject(container),
                &[],
            );
            let limits = container.resources().and_then(|r| r.get("limits"));
            if container.kind() == ContainerKind::Regular {
                container_limits.extend(limits.into_iter().flat_map(Node::entries));
            }
            let compared = match container.kind() {
                ContainerKind::Regular => true,
                ContainerKind::Init => init_checked,
                ContainerKind::Ephemeral => false,
            };
            if let (Some(limits), Some(pod_limits), true) = (limits, pod_limits, compared) {
                check_pod_limits(cx, container, limits, pod_limits);
            }
        }
        // From 1.37, a Pod gets the containers' huge pages limits as its missing pod-level ones.
        let huge_pages_limited: Vec<&str> = container_limits
            .iter()
            .filter(|entry| !entry.value.is_kubernetes_null())
            .filter_map(|entry| entry.key.as_str())
            .filter(|resource| resource.starts_with("hugepages-"))
            .collect();
        if !windows {
            check_requirements(
                cx,
                pod.node().get("resources"),
                "the pod",
                &huge_pages_limited,
            );
            let defaulted = cx.object().builtin_kind() == Some(BuiltinKind::Pod);
            check_pod_sums(cx, pod, defaulted);
        }
    }
}

/// Reports a pod-level request below the containers' requests, and a pod-level huge pages
/// limit below their limits, added up as `AggregateContainerRequests` does. A Pod, unlike
/// a pod template, gets `defaulted` values: a container's limit is its missing request,
/// and the containers' requests are the pod's missing request of CPU or memory.
fn check_pod_sums(cx: &mut ObjectContext<'_>, pod: PodSpec<'_>, defaulted: bool) {
    let Some(resources) = pod.node().get("resources") else {
        return;
    };
    let requests = aggregate(pod, |container| container_requests(container, defaulted));
    let limits = aggregate(pod, |container| {
        resource_list(container.resources().and_then(|r| r.get("limits")))
    });
    let pod_requests = resources.get("requests");
    for (resource, entry) in pod_requests.into_iter().flat_map(last_entries) {
        if let (Some(requested), Some(&sum)) = (nanos(&entry.value), requests.get(resource))
            && sum > requested
        {
            report_sum(cx, resource, entry, "request", "requests", sum, "");
        }
    }
    let pod_limits = resources.get("limits");
    for (resource, entry) in pod_limits.into_iter().flat_map(last_entries) {
        let Some(limited) = nanos(&entry.value) else {
            continue;
        };
        if resource.starts_with("hugepages-")
            && let Some(&sum) = limits.get(resource)
            && sum > limited
        {
            report_sum(cx, resource, entry, "limit", "limits", sum, "");
        }
        let request_missing = pod_requests
            .and_then(|requests| requests.get(resource))
            .is_none_or(Node::is_kubernetes_null);
        if defaulted
            && request_missing
            && matches!(resource, "cpu" | "memory")
            && let Some(&sum) = requests.get(resource)
            && sum > limited
        {
            report_sum(
                cx,
                resource,
                entry,
                "limit",
                "requests",
                sum,
                ", and the pod's request defaults to that sum",
            );
        }
    }
}

fn report_sum(
    cx: &mut ObjectContext<'_>,
    resource: &str,
    entry: &Entry,
    field: &str,
    summed: &str,
    sum: i128,
    tail: &str,
) {
    let message = format!(
        "`{resource}` {field} `{}` of the pod is below its containers' {summed}, which add up to {}{tail}",
        text(&entry.value),
        if sum == i128::MAX {
            format!("more than `{}`", sum / 1_000_000_000)
        } else {
            format!("`{}`", format_sum(resource, sum))
        }
    );
    cx.report(
        cx.diagnostic(entry.value.range, message)
            .with_help(HELP_SUM),
    );
}

/// The resources a pod's containers need together: the regular containers and sidecars
/// add up, and each other init container counts on its own, with the sidecars before it.
fn aggregate<'a>(
    pod: PodSpec<'a>,
    list: impl Fn(Container<'a>) -> BTreeMap<&'a str, i128>,
) -> BTreeMap<&'a str, i128> {
    let mut total = BTreeMap::new();
    let mut sidecars = BTreeMap::new();
    let mut init_peak = BTreeMap::new();
    for container in pod.containers() {
        let mut own = list(container);
        match container.kind() {
            ContainerKind::Regular => add(&mut total, &own),
            ContainerKind::Init if is_sidecar(container) => {
                add(&mut total, &own);
                add(&mut sidecars, &own);
                keep_max(&mut init_peak, &sidecars);
            }
            ContainerKind::Init => {
                add(&mut own, &sidecars);
                keep_max(&mut init_peak, &own);
            }
            ContainerKind::Ephemeral => {}
        }
    }
    keep_max(&mut total, &init_peak);
    total
}

fn is_sidecar(container: Container<'_>) -> bool {
    container.node().get("restartPolicy").and_then(Node::as_str) == Some("Always")
}

fn container_requests(container: Container<'_>, defaulted: bool) -> BTreeMap<&str, i128> {
    let resources = container.resources();
    let written = resources.and_then(|r| r.get("requests"));
    let mut requests = resource_list(written);
    if defaulted {
        for (resource, limit) in resource_list(resources.and_then(|r| r.get("limits"))) {
            let missing = written
                .and_then(|written| written.get(resource))
                .is_none_or(Node::is_kubernetes_null);
            if missing {
                requests.insert(resource, limit);
            }
        }
    }
    requests
}

/// The quantities of a resource list that parse, without the resources that take only a
/// limit (`IsLimitOnlyResource`).
fn resource_list(list: Option<&Node>) -> BTreeMap<&str, i128> {
    list.into_iter()
        .flat_map(last_entries)
        .filter(|(resource, _)| !matches!(*resource, "swap" | "pids"))
        .filter_map(|(resource, entry)| Some((resource, nanos(&entry.value)?)))
        .collect()
}

fn add<'a>(total: &mut BTreeMap<&'a str, i128>, list: &BTreeMap<&'a str, i128>) {
    for (&resource, &value) in list {
        let sum = total.entry(resource).or_default();
        *sum = sum.saturating_add(value);
    }
}

fn keep_max<'a>(total: &mut BTreeMap<&'a str, i128>, list: &BTreeMap<&'a str, i128>) {
    for (&resource, &value) in list {
        let kept = total.entry(resource).or_default();
        *kept = (*kept).max(value);
    }
}

/// A sum in nanos as a quantity: bytes of `resource` with the largest binary suffix that
/// keeps it whole (`4Mi`), others as the shortest decimal text (`2`, `1500m`, `1n`).
fn format_sum(resource: &str, nanos: i128) -> String {
    let bytes = matches!(resource, "memory" | "ephemeral-storage" | "storage")
        || resource.starts_with("hugepages-");
    if bytes && nanos % 1_000_000_000 == 0 {
        let whole = nanos / 1_000_000_000;
        if let Some((factor, suffix)) = [
            (60, "Ei"),
            (50, "Pi"),
            (40, "Ti"),
            (30, "Gi"),
            (20, "Mi"),
            (10, "Ki"),
        ]
        .into_iter()
        .map(|(shift, suffix)| (1_i128 << shift, suffix))
        .find(|(factor, _)| whole != 0 && whole % factor == 0)
        {
            return format!("{}{suffix}", whole / factor);
        }
    }
    if nanos % 1_000_000_000 == 0 {
        (nanos / 1_000_000_000).to_string()
    } else if nanos % 1_000_000 == 0 {
        format!("{}m", nanos / 1_000_000)
    } else if nanos % 1_000 == 0 {
        format!("{}u", nanos / 1_000)
    } else {
        format!("{nanos}n")
    }
}

/// Reports a limit of `container` above the pod-level limit of the same resource.
fn check_pod_limits(
    cx: &mut ObjectContext<'_>,
    container: Container<'_>,
    limits: &Node,
    pod_limits: &Node,
) {
    for (resource, entry) in last_entries(limits) {
        let Some(pod_limit) = pod_limits
            .get(resource)
            .filter(|limit| !limit.is_kubernetes_null())
        else {
            continue;
        };
        let (Some(limited), Some(pod_limited)) = (nanos(&entry.value), nanos(pod_limit)) else {
            continue;
        };
        if limited <= pod_limited {
            continue;
        }
        let message = format!(
            "`{resource}` limit `{}` of {} is above the pod's limit `{}`",
            text(&entry.value),
            container_subject(container),
            text(pod_limit)
        );
        // An alias or a merge key brings in the range of its anchor, which comes before it.
        let first_key = container
            .node()
            .entries()
            .next()
            .map(|e| e.key.range.start());
        let range = [entry.value.range, entry.key.range]
            .into_iter()
            .find(|range| {
                first_key.is_some_and(|start| start <= range.start())
                    && container.node().range.contains_range(*range)
            })
            .unwrap_or_else(|| container_range(container));
        cx.report(
            cx.diagnostic(range, message)
                .with_secondary(cx.label(pod_limit.range).with_message("pod limit set here"))
                .with_help(HELP_POD_LIMIT),
        );
    }
}

/// `limited_elsewhere` names the resources whose missing limit the server fills in.
fn check_requirements(
    cx: &mut ObjectContext<'_>,
    resources: Option<&Node>,
    subject: &str,
    limited_elsewhere: &[&str],
) {
    let Some(requests) = resources.and_then(|resources| resources.get("requests")) else {
        return;
    };
    let limits = resources.and_then(|resources| resources.get("limits"));
    if limits.is_some_and(|limits| !limits.is_kubernetes_null() && limits.as_mapping().is_none()) {
        return;
    }
    for (resource, entry) in last_entries(requests) {
        let Some(requested) = nanos(&entry.value) else {
            continue;
        };
        let exact = !overcommit_allowed(resource);
        let limit = limits
            .and_then(|limits| limits.get(resource))
            .filter(|limit| !limit.is_kubernetes_null());
        let Some(limit) = limit else {
            if exact && !has_placeholder(resource) && !limited_elsewhere.contains(&resource) {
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

/// The entries of a resource list with their resource names. Of repeated keys, kubectl
/// keeps the last.
fn last_entries(list: &Node) -> impl Iterator<Item = (&str, &Entry)> {
    list.entries().filter_map(|entry| {
        let resource = entry.key.as_str()?;
        let kept = list.get_entry(resource)?;
        (kept.key.range == entry.key.range).then_some((resource, entry))
    })
}

const HELP_POD_LIMIT: &str =
    "lower the container's limit to the pod's limit or below, or raise the pod's limit";

const HELP_SUM: &str = "raise the pod's value to the sum, or lower the containers' values";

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

mod limit_range;

#[cfg(test)]
mod tests;
