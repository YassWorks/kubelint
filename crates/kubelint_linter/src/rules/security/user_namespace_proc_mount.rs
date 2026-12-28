//! KL2021 `user-namespace-proc-mount`.

use kubelint_diagnostics::Severity;

use super::{container_subject, proc_mounts};
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports what the `restricted` check `procMount_restricted` adds to `baseline`: a
/// container's `procMount` other than `Default` in a pod with `hostUsers: false`, which
/// KL2017 skips. A Windows pod is skipped, since validation forbids `procMount` there.
pub struct UserNamespaceProcMount;

static META: RuleMeta = RuleMeta {
    code: "KL2021",
    name: "user-namespace-proc-mount",
    category: Category::Security,
    default_severity: Severity::Warning,
    default_enabled: false,
    fix: None,
    summary: "A container in its own user namespace unmasks its `/proc`.",
    explanation: include_str!("user_namespace_proc_mount.md"),
};

const HELP: &str = "remove `procMount`, or set it to `Default`";

impl Rule for UserNamespaceProcMount {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let Some(pod) = cx
            .object()
            .pod_spec()
            .filter(|pod| !pod.is_windows() && pod.has_user_namespace())
        else {
            return;
        };
        for (container, entry, value) in proc_mounts(pod) {
            let message = format!(
                "{} sets `procMount: {value}`, which `restricted` does not allow",
                container_subject(container)
            );
            cx.report(
                cx.diagnostic(entry.key.range.cover(entry.value.range), message)
                    .with_help(HELP),
            );
        }
    }
}
