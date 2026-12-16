//! KL2015 `windows-host-process`.

use kubelint_diagnostics::Severity;

use super::{container_subject, security_contexts};
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports `windowsOptions.hostProcess: true` in the pod's or a container's
/// `securityContext`, except in a pod with `os.name: linux`, where validation forbids
/// `windowsOptions`.
pub struct WindowsHostProcess;

static META: RuleMeta = RuleMeta {
    code: "KL2015",
    name: "windows-host-process",
    category: Category::Security,
    default_severity: Severity::Error,
    default_enabled: true,
    fix: None,
    summary: "A Windows pod or container runs as a process on its node.",
    explanation: include_str!("windows_host_process.md"),
};

impl Rule for WindowsHostProcess {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let Some(pod) = cx.object().pod_spec().filter(|pod| !pod.is_linux()) else {
            return;
        };
        for (container, context) in security_contexts(pod) {
            let Some(entry) = context
                .and_then(|context| context.get("windowsOptions"))
                .and_then(|options| options.get_entry("hostProcess"))
                .filter(|entry| entry.value.as_bool() == Some(true))
            else {
                continue;
            };
            let message = match container {
                Some(container) => format!(
                    "{} runs as a HostProcess container on its Windows node",
                    container_subject(container)
                ),
                None => "the pod runs its containers as HostProcess containers on its Windows node"
                    .to_owned(),
            };
            cx.report(
                cx.diagnostic(entry.key.range.cover(entry.value.range), message)
                    .with_help(
                        "remove `hostProcess`, and run the work in a regular Windows container",
                    ),
            );
        }
    }
}
