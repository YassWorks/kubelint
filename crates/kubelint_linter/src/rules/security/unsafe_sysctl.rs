//! KL2013 `unsafe-sysctl`.

use std::borrow::Cow;

use kubelint_diagnostics::Severity;
use kubelint_schema::KubernetesVersion;
use kubelint_yaml::{Node, ResolvedScalar};

use crate::rules::correctness::has_placeholder;
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports a `securityContext.sysctls[*].name` of the pod that the `baseline` Pod
/// Security Standard of the selected Kubernetes version does not allow. A Windows pod is
/// skipped, since validation forbids `sysctls` there, and so is an empty, null or
/// non-string name, which validation or the schema rejects first.
pub struct UnsafeSysctl;

static META: RuleMeta = RuleMeta {
    code: "KL2013",
    name: "unsafe-sysctl",
    category: Category::Security,
    default_severity: Severity::Warning,
    default_enabled: true,
    fix: None,
    summary: "A pod sets a kernel parameter that can affect its node.",
    explanation: include_str!("unsafe_sysctl.md"),
};

/// The sysctls `baseline` allows from Kubernetes 1.32 on.
const ALLOWED: [&str; 12] = [
    "kernel.shm_rmid_forced",
    "net.ipv4.ip_local_port_range",
    "net.ipv4.tcp_syncookies",
    "net.ipv4.ping_group_range",
    "net.ipv4.ip_unprivileged_port_start",
    "net.ipv4.ip_local_reserved_ports",
    "net.ipv4.tcp_keepalive_time",
    "net.ipv4.tcp_fin_timeout",
    "net.ipv4.tcp_keepalive_intvl",
    "net.ipv4.tcp_keepalive_probes",
    "net.ipv4.tcp_rmem",
    "net.ipv4.tcp_wmem",
];

/// The sysctls `baseline` also allows from Kubernetes 1.37 on.
const ALLOWED_FROM_1_37: [&str; 2] = [
    "net.ipv4.tcp_slow_start_after_idle",
    "net.ipv4.tcp_notsent_lowat",
];

fn is_allowed(name: &str, version: KubernetesVersion) -> bool {
    ALLOWED.contains(&name) || (version.minor() >= 37 && ALLOWED_FROM_1_37.contains(&name))
}

const HELP: &str = "remove it: `baseline` allows only sysctls that are isolated to the pod, \
                    such as `net.ipv4.ip_local_port_range`";

const HELP_FROM_1_37: &str = "`baseline` allows it from Kubernetes 1.37: remove it, or pass \
                              `--kubernetes-version 1.37` if every cluster runs 1.37 or later";

/// The allowed name that `name` misspells in case, spaces or `/` separators, which
/// validation or Pod Security admission rejects as written.
fn respelled(name: &str, version: KubernetesVersion) -> Option<String> {
    let lower = name.trim().to_ascii_lowercase();
    let dotted = if lower.contains('.') {
        lower
    } else {
        lower.replace('/', ".")
    };
    is_allowed(&dotted, version).then_some(dotted)
}

fn help(name: &str, version: KubernetesVersion) -> Cow<'static, str> {
    if let Some(allowed) = respelled(name, version) {
        return format!("write `{allowed}`: Kubernetes compares sysctl names as written").into();
    }
    if ALLOWED_FROM_1_37.contains(&name) {
        return HELP_FROM_1_37.into();
    }
    HELP.into()
}

impl Rule for UnsafeSysctl {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let Some(pod) = cx.object().pod_spec().filter(|pod| !pod.is_windows()) else {
            return;
        };
        let sysctls = pod
            .security_context()
            .and_then(|context| context.get("sysctls"))
            .into_iter()
            .flat_map(Node::items);
        let version = cx.kubernetes_version();
        for entry in sysctls.filter_map(|sysctl| sysctl.get_entry("name")) {
            let Some(name) = entry
                .value
                .as_scalar()
                .filter(|name| matches!(name.resolve_kubernetes(), ResolvedScalar::String))
                .map(|name| name.value.as_str())
                .filter(|name| !name.is_empty() && !has_placeholder(name))
            else {
                continue;
            };
            if is_allowed(name, version) {
                continue;
            }
            let message = format!("the pod sets sysctl `{name}`, which `baseline` does not allow");
            let help = help(name, version);
            cx.report(
                cx.diagnostic(entry.key.range.cover(entry.value.range), message)
                    .with_help(help),
            );
        }
    }
}

#[cfg(test)]
mod tests;
