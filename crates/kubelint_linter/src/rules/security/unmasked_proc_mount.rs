//! KL2017 `unmasked-proc-mount`.

use kubelint_diagnostics::Severity;

use super::{container_subject, written_string};
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports a container's `securityContext.procMount` other than `Default`. From
/// Kubernetes 1.35, a pod with `hostUsers: false` is skipped, as `baseline` allows it
/// there. A Windows pod is skipped, since validation forbids `procMount` there, and so
/// is a pod whose `hostUsers` is not a boolean, such as a template placeholder.
pub struct UnmaskedProcMount;

static META: RuleMeta = RuleMeta {
    code: "KL2017",
    name: "unmasked-proc-mount",
    category: Category::Security,
    default_severity: Severity::Warning,
    default_enabled: true,
    fix: None,
    summary: "A container's `/proc` has none of the runtime's masked or read-only paths.",
    explanation: include_str!("unmasked_proc_mount.md"),
};

const HELP: &str = "remove `procMount`, or set it to `Default`";

const HELP_SHARED_USERS: &str = "remove `procMount`: `Unmasked` also needs `hostUsers: false` on \
                                 the pod, which `baseline` allows from Kubernetes 1.35";

const HELP_BEFORE_1_35: &str = "remove `procMount`, or pass `--kubernetes-version 1.35` or \
                                later if every cluster runs it: `baseline` then allows \
                                `Unmasked` in a pod with `hostUsers: false`";

impl Rule for UnmaskedProcMount {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let Some(pod) = cx.object().pod_spec().filter(|pod| !pod.is_windows()) else {
            return;
        };
        if pod
            .node()
            .get("hostUsers")
            .is_some_and(|value| !value.is_kubernetes_null() && value.as_bool().is_none())
        {
            return;
        }
        let user_namespace = pod.has_user_namespace();
        if user_namespace && cx.kubernetes_version().minor() >= 35 {
            return;
        }
        for container in pod.containers() {
            let Some((entry, value)) = container
                .security_context()
                .and_then(|context| context.get_entry("procMount"))
                .and_then(|entry| Some((entry, written_string(&entry.value)?)))
                .filter(|(_, value)| *value != "Default")
            else {
                continue;
            };
            let help = match (value, user_namespace) {
                ("Unmasked", false) => HELP_SHARED_USERS,
                ("Unmasked", true) => HELP_BEFORE_1_35,
                _ => HELP,
            };
            let message = format!(
                "{} sets `procMount: {value}`, which `baseline` does not allow",
                container_subject(container)
            );
            cx.report(
                cx.diagnostic(entry.key.range.cover(entry.value.range), message)
                    .with_help(help),
            );
        }
    }
}

#[cfg(test)]
mod tests;
