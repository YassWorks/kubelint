//! KL2018 `missing-seccomp-profile`.

use kubelint_diagnostics::Severity;
use kubelint_k8s::SecurityField;

use super::{container_range, container_subject, readable, runs_linux};
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports each container that sets no `seccompProfile` in a pod that sets none, what the
/// `restricted` check `seccompProfile_restricted` adds to `baseline`. Only a Linux pod is
/// checked: validation forbids `seccompProfile` in a Windows pod and rejects any other
/// `os`. A profile that is set but not allowed is KL2011's finding or a validation error,
/// and a `securityContext` that is not a mapping is a template placeholder or a schema
/// problem.
pub struct MissingSeccompProfile;

static META: RuleMeta = RuleMeta {
    code: "KL2018",
    name: "missing-seccomp-profile",
    category: Category::Security,
    default_severity: Severity::Warning,
    default_enabled: false,
    fix: None,
    summary: "A container runs without a seccomp profile.",
    explanation: include_str!("missing_seccomp_profile.md"),
};

const HELP: &str = "set `seccompProfile: {type: RuntimeDefault}` in the pod `securityContext`, \
                    or in the container's";

impl Rule for MissingSeccompProfile {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let Some(pod) = cx
            .object()
            .pod_spec()
            .filter(|pod| runs_linux(*pod) && readable(pod.security_context()))
        else {
            return;
        };
        for container in pod.containers() {
            if !readable(container.security_context())
                || container
                    .security_setting(SecurityField::SeccompProfile)
                    .is_some()
            {
                continue;
            }
            let message = format!(
                "{} has no seccomp profile, and the pod sets none",
                container_subject(container)
            );
            cx.report(
                cx.diagnostic(container_range(container), message)
                    .with_help(HELP),
            );
        }
    }
}
