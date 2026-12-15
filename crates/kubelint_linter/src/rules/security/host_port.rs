//! KL2010 `host-port`.

use kubelint_diagnostics::Severity;
use kubelint_yaml::{Node, ResolvedScalar};

use super::container_subject;
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports a container port whose `hostPort` is a valid port number, outside a pod spec
/// with `hostNetwork: true`, which KL2004 reports. Zero and null mean unset; any other
/// value is a schema or validation problem that other rules own.
pub struct HostPort;

static META: RuleMeta = RuleMeta {
    code: "KL2010",
    name: "host-port",
    category: Category::Security,
    default_severity: Severity::Warning,
    default_enabled: true,
    fix: None,
    summary: "A container binds a port of its node.",
    explanation: include_str!("host_port.md"),
};

/// `hostPort` as a port number other than 0.
fn host_port(value: &Node) -> Option<u16> {
    let port = match value.as_scalar()?.resolve_kubernetes() {
        ResolvedScalar::Int(number) => u16::try_from(number).ok(),
        // `Display` writes a whole float such as `443.0` as `443`, and a fraction with a `.`.
        ResolvedScalar::Float(number) => number.to_string().parse().ok(),
        _ => None,
    };
    port.filter(|port| *port != 0)
}

impl Rule for HostPort {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let Some(pod) = cx
            .object()
            .pod_spec()
            .filter(|pod| pod.node().get("hostNetwork").and_then(Node::as_bool) != Some(true))
        else {
            return;
        };
        for container in pod.containers() {
            let ports = container
                .node()
                .get("ports")
                .into_iter()
                .flat_map(Node::items);
            for entry in ports.filter_map(|port| port.get_entry("hostPort")) {
                let Some(number) = host_port(&entry.value) else {
                    continue;
                };
                let message = format!(
                    "{} binds port {number} of its node (`hostPort`)",
                    container_subject(container)
                );
                cx.report(
                    cx.diagnostic(entry.key.range.cover(entry.value.range), message)
                        .with_help(
                            "remove `hostPort` and expose `containerPort` through a Service \
                             (`type: NodePort` or `LoadBalancer` to reach it from outside the \
                             cluster)",
                        ),
                );
            }
        }
    }
}
