//! KL2022 `writable-cgroup-mount`.

use kubelint_diagnostics::Severity;
use kubelint_k8s::ContainerKind;

use super::{container_subject, written_string};
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports the `restricted` check `cgroupOptions`: a container
/// `securityContext.cgroupOptions.mountMode` other than `ReadOnly`, from 1.38. Validation
/// forbids `cgroupOptions` in an ephemeral container and in a Windows pod, so both are
/// skipped.
pub struct WritableCgroupMount;

static META: RuleMeta = RuleMeta {
    code: "KL2022",
    name: "writable-cgroup-mount",
    category: Category::Security,
    default_severity: Severity::Warning,
    default_enabled: false,
    fix: None,
    summary: "A container asks for a cgroup filesystem it can write to.",
    explanation: include_str!("writable_cgroup_mount.md"),
};

const HELP: &str = "remove `cgroupOptions`, or set `mountMode: ReadOnly`";

impl Rule for WritableCgroupMount {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        // The field is new in 1.38: older servers reject it as unknown, which KL1101 reports.
        if cx.kubernetes_version().minor() < 38 {
            return;
        }
        let Some(pod) = cx.object().pod_spec().filter(|pod| !pod.is_windows()) else {
            return;
        };
        for container in pod
            .containers()
            .filter(|container| container.kind() != ContainerKind::Ephemeral)
        {
            let Some((entry, mode)) = container
                .security_context()
                .and_then(|context| context.get("cgroupOptions"))
                .and_then(|options| options.get_entry("mountMode"))
                .and_then(|entry| Some((entry, written_string(&entry.value)?)))
                .filter(|(_, mode)| *mode != "ReadOnly")
            else {
                continue;
            };
            let message = format!(
                "{} sets `cgroupOptions.mountMode: {}`, which `restricted` does not allow",
                container_subject(container),
                mode.escape_debug()
            );
            cx.report(
                cx.diagnostic(entry.key.range.cover(entry.value.range), message)
                    .with_help(HELP),
            );
        }
    }
}

#[cfg(test)]
mod tests;
