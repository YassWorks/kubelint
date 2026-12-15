//! KL2011 `unconfined-seccomp-profile`.

use kubelint_diagnostics::Severity;

use super::{setter_subject, unconfined_profiles};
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
        for (container, entry) in unconfined_profiles(pod, "seccompProfile") {
            let subject = setter_subject(container);
            let message = format!("{subject} turns seccomp off (`Unconfined`)");
            cx.report(
                cx.diagnostic(entry.key.range.cover(entry.value.range), message)
                    .with_help(HELP),
            );
        }
    }
}
