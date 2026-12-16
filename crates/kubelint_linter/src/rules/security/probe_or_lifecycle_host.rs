//! KL2016 `probe-or-lifecycle-host`.

use kubelint_diagnostics::Severity;
use kubelint_k8s::{Container, ContainerKind};
use kubelint_yaml::Node;

use super::{container_subject, written_string};
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports a non-empty `httpGet.host` or `tcpSocket.host` in a container's probes and
/// lifecycle handlers. Ephemeral containers and init containers without
/// `restartPolicy: Always` are skipped, since validation forbids both fields there.
pub struct ProbeOrLifecycleHost;

static META: RuleMeta = RuleMeta {
    code: "KL2016",
    name: "probe-or-lifecycle-host",
    category: Category::Security,
    default_severity: Severity::Warning,
    default_enabled: true,
    fix: None,
    summary: "A probe or lifecycle handler connects to another host than its pod.",
    explanation: include_str!("probe_or_lifecycle_host.md"),
};

/// The probes and lifecycle handlers of a container, as paths below it.
const HANDLERS: [&[&str]; 5] = [
    &["livenessProbe"],
    &["readinessProbe"],
    &["startupProbe"],
    &["lifecycle", "postStart"],
    &["lifecycle", "preStop"],
];

/// Whether validation allows probes and lifecycle handlers in `container`.
fn may_have_handlers(container: Container<'_>) -> bool {
    match container.kind() {
        ContainerKind::Regular => true,
        ContainerKind::Init => {
            container.node().get("restartPolicy").and_then(Node::as_str) == Some("Always")
        }
        ContainerKind::Ephemeral => false,
    }
}

impl Rule for ProbeOrLifecycleHost {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let Some(pod) = cx.object().pod_spec() else {
            return;
        };
        for container in pod
            .containers()
            .filter(|&container| may_have_handlers(container))
        {
            for path in HANDLERS {
                let Some(handler) = container.node().get_path(path) else {
                    continue;
                };
                for action in ["httpGet", "tcpSocket"] {
                    let Some((entry, host)) = handler
                        .get(action)
                        .and_then(|action| action.get_entry("host"))
                        .and_then(|entry| Some((entry, written_string(&entry.value)?)))
                    else {
                        continue;
                    };
                    let message = format!(
                        "{} points `{}.{action}` at host `{host}`",
                        container_subject(container),
                        path.join(".")
                    );
                    cx.report(
                        cx.diagnostic(entry.key.range.cover(entry.value.range), message)
                            .with_help("remove `host`, so the kubelet connects to the pod's IP"),
                    );
                }
            }
        }
    }
}
