//! KL2012 `unconfined-apparmor-profile`.

use kubelint_diagnostics::Severity;

use super::{container_subject, setter_subject, unconfined_profiles};
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports `appArmorProfile.type: Unconfined` in the pod's or a container's
/// `securityContext` (not in a Windows pod, where validation forbids the field), and a
/// `container.apparmor.security.beta.kubernetes.io/<container>: unconfined` annotation on
/// the pod. Validation rejects any `type` other than `RuntimeDefault`, `Localhost` or
/// `Unconfined`, any annotation value other than empty, `runtime/default`, `unconfined`
/// or `localhost/*`, and an annotation that names no container, before Pod Security
/// admission sees them.
pub struct UnconfinedApparmorProfile;

static META: RuleMeta = RuleMeta {
    code: "KL2012",
    name: "unconfined-apparmor-profile",
    category: Category::Security,
    default_severity: Severity::Warning,
    default_enabled: true,
    fix: None,
    summary: "A pod or container turns AppArmor off.",
    explanation: include_str!("unconfined_apparmor_profile.md"),
};

const ANNOTATION_PREFIX: &str = "container.apparmor.security.beta.kubernetes.io/";

const FIELD_HELP: &str = "set `type: RuntimeDefault`, or `Localhost` with a profile loaded on the \
                          node";

const ANNOTATION_HELP: &str = "remove the annotation, which is deprecated, and set \
                               `securityContext.appArmorProfile.type: RuntimeDefault` on the \
                               container";

impl Rule for UnconfinedApparmorProfile {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let Some(pod) = cx.object().pod_spec() else {
            return;
        };
        if !pod.is_windows() {
            for (container, entry) in unconfined_profiles(pod, "appArmorProfile") {
                let message = format!(
                    "{} turns AppArmor off (`Unconfined`)",
                    setter_subject(container)
                );
                cx.report(
                    cx.diagnostic(entry.key.range.cover(entry.value.range), message)
                        .with_help(FIELD_HELP),
                );
            }
        }
        let Some(annotations) = pod.annotations() else {
            return;
        };
        for container in pod.containers() {
            let Some(entry) = container
                .name()
                .and_then(|name| name.as_str())
                .and_then(|name| annotations.get_entry(&format!("{ANNOTATION_PREFIX}{name}")))
                .filter(|entry| entry.value.as_str() == Some("unconfined"))
            else {
                continue;
            };
            let message = format!(
                "{} turns AppArmor off (`unconfined` annotation)",
                container_subject(container)
            );
            cx.report(
                cx.diagnostic(entry.key.range.cover(entry.value.range), message)
                    .with_help(ANNOTATION_HELP),
            );
        }
    }
}
