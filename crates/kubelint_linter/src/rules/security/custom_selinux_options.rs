//! KL2014 `custom-selinux-options`.

use kubelint_diagnostics::Severity;
use super::{security_contexts, setter_subject, written_string};
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports a `seLinuxOptions.user` or `role` that is set, and a `type` outside the
/// container types, in the pod's or a container's `securityContext`. A Windows pod is
/// skipped, since validation forbids `seLinuxOptions` there. `level` is allowed.
pub struct CustomSelinuxOptions;

static META: RuleMeta = RuleMeta {
    code: "KL2014",
    name: "custom-selinux-options",
    category: Category::Security,
    default_severity: Severity::Warning,
    default_enabled: true,
    fix: None,
    summary: "A pod or container sets a custom SELinux user, role or type.",
    explanation: include_str!("custom_selinux_options.md"),
};

/// The `seLinuxOptions.type` values `baseline` allows besides empty, the same on 1.31 and
/// later.
const ALLOWED_TYPES: [&str; 4] = [
    "container_t",
    "container_init_t",
    "container_kvm_t",
    "container_engine_t",
];

const TYPE_HELP: &str = "remove `type`, or set one of `container_t`, `container_init_t`, \
                         `container_kvm_t` or `container_engine_t`";

const LABEL_HELP: &str = "remove it: `baseline` allows only `level` and a container `type`";

impl Rule for CustomSelinuxOptions {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let Some(pod) = cx.object().pod_spec().filter(|pod| !pod.is_windows()) else {
            return;
        };
        for (container, context) in security_contexts(pod) {
            let Some(options) = context.and_then(|context| context.get("seLinuxOptions")) else {
                continue;
            };
            for field in ["user", "role", "type"] {
                let Some((entry, value)) = options
                    .get_entry(field)
                    .and_then(|entry| Some((entry, written_string(&entry.value)?)))
                else {
                    continue;
                };
                let help = match field {
                    "type" if ALLOWED_TYPES.contains(&value) => continue,
                    "type" => TYPE_HELP,
                    _ => LABEL_HELP,
                };
                let message = format!(
                    "{} sets SELinux {field} `{value}`, which `baseline` does not allow",
                    setter_subject(container)
                );
                cx.report(
                    cx.diagnostic(entry.key.range.cover(entry.value.range), message)
                        .with_help(help),
                );
            }
        }
    }
}
