//! KL2018 `missing-seccomp-profile`.

use kubelint_diagnostics::Severity;
use kubelint_k8s::SecurityField;
use kubelint_yaml::Node;

use super::{container_range, container_subject};
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports each container that sets no `seccompProfile` in a pod that sets none, what the
/// `restricted` check `seccompProfile_restricted` adds to `baseline`. A Windows pod is
/// skipped, since validation forbids `seccompProfile` there. A profile that is set but
/// not allowed is KL2011's finding or a validation error.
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

fn has_profile(context: Option<&Node>) -> bool {
    context
        .and_then(|context| context.get(SecurityField::SeccompProfile.key()))
        .is_some_and(|profile| !profile.is_kubernetes_null())
}

impl Rule for MissingSeccompProfile {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let Some(pod) = cx.object().pod_spec().filter(|pod| !pod.is_windows()) else {
            return;
        };
        if has_profile(pod.security_context()) {
            return;
        }
        for container in pod.containers() {
            if has_profile(container.security_context()) {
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
