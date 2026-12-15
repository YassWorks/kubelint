//! KL2011 `unconfined-seccomp-profile`.

use kubelint_diagnostics::Severity;

use super::container_subject;
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports `seccompProfile.type: Unconfined` in the pod's or a container's
/// `securityContext`, except in a Windows pod, where validation forbids `seccompProfile`. Validation rejects every other value outside `RuntimeDefault` and
/// `Localhost` before Pod Security admission sees it.
pub struct UnconfinedSeccompProfile;

static META: RuleMeta = RuleMeta {
    code: "KL2011",
    name: "unconfined-seccomp-profile",
    category: Category::Security,
    default_severity: Severity::Warning,
    default_enabled: true,
    fix: None,
    summary: "A pod or container turns seccomp off.",
    explanation: include_str!("unconfined_seccomp_profile.md"),
};

const HELP: &str = "set `type: RuntimeDefault`, or `Localhost` with a profile that allows the \
                    system calls the container needs";

impl Rule for UnconfinedSeccompProfile {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let Some(pod) = cx.object().pod_spec().filter(|pod| !pod.is_windows()) else {
            return;
        };
        let settings = std::iter::once((None, pod.security_context())).chain(
            pod.containers()
                .map(|container| (Some(container), container.security_context())),
        );
        for (container, context) in settings {
            let Some(entry) = context
                .and_then(|context| context.get("seccompProfile"))
                .and_then(|profile| profile.get_entry("type"))
                .filter(|entry| entry.value.as_str() == Some("Unconfined"))
            else {
                continue;
            };
            let subject = container.map_or_else(|| "the pod".to_owned(), container_subject);
            let message = format!("{subject} turns seccomp off (`Unconfined`)");
            cx.report(
                cx.diagnostic(entry.key.range.cover(entry.value.range), message)
                    .with_help(HELP),
            );
        }
    }
}
