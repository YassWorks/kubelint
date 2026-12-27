//! KL2019 `unrestricted-capabilities`.

use kubelint_diagnostics::Severity;
use kubelint_yaml::Node;

use super::{BASELINE_CAPABILITIES, container_range, container_subject, readable, runs_linux};
use crate::rules::correctness::has_placeholder;
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports what the `restricted` check `capabilities_restricted` adds to `baseline`: a
/// container whose `capabilities.drop` lacks `ALL`, and each added capability that
/// `baseline` allows but `restricted` does not. The capabilities `baseline` forbids are
/// KL2006's findings. Only a Linux pod is checked: validation forbids `capabilities` in a
/// Windows pod and rejects any other `os`. A `securityContext`, `capabilities` or `drop`
/// that is a template placeholder or a schema problem is skipped.
pub struct UnrestrictedCapabilities;

static META: RuleMeta = RuleMeta {
    code: "KL2019",
    name: "unrestricted-capabilities",
    category: Category::Security,
    default_severity: Severity::Warning,
    default_enabled: false,
    fix: None,
    summary: "A container keeps Linux capabilities it could drop.",
    explanation: include_str!("unrestricted_capabilities.md"),
};

/// The one capability `restricted` allows adding.
const ALLOWED: &str = "NET_BIND_SERVICE";

const HELP_DROP: &str = "set `capabilities: {drop: [ALL]}` in the container `securityContext`, \
                         and add back only `NET_BIND_SERVICE` if it needs it";

const HELP_ADD: &str = "remove it from `capabilities.add`: `restricted` allows adding only \
                        `NET_BIND_SERVICE`";

/// Whether `drop` names `ALL`, or `None` when it cannot be read: not a list, or an item
/// that is not a string written in full.
fn drops_all(drop: Option<&Node>) -> Option<bool> {
    let Some(drop) = drop.filter(|drop| !drop.is_kubernetes_null()) else {
        return Some(false);
    };
    let mut all = false;
    for item in drop.as_sequence()? {
        let text = item.as_str().filter(|text| !has_placeholder(text))?;
        all |= text == "ALL";
    }
    Some(all)
}

impl Rule for UnrestrictedCapabilities {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let Some(pod) = cx.object().pod_spec().filter(|pod| runs_linux(*pod)) else {
            return;
        };
        for container in pod.containers() {
            let context = container.security_context();
            let capabilities = context.and_then(|context| context.get_entry("capabilities"));
            if !readable(context) || !readable(capabilities.map(|entry| &entry.value)) {
                continue;
            }
            let drop = capabilities.and_then(|entry| entry.value.get_entry("drop"));
            if drops_all(drop.map(|entry| &entry.value)) == Some(false) {
                let range = drop.map_or_else(
                    || capabilities.map_or(container_range(container), |entry| entry.key.range),
                    |entry| entry.key.range.cover(entry.value.range),
                );
                let message = format!(
                    "{} does not drop every capability (`drop: [ALL]`)",
                    container_subject(container)
                );
                cx.report(cx.diagnostic(range, message).with_help(HELP_DROP));
            }
            let added = capabilities
                .and_then(|entry| entry.value.get("add"))
                .into_iter()
                .flat_map(Node::items)
                .filter_map(|item| Some((item, item.as_str()?)))
                .filter(|(_, text)| *text != ALLOWED && BASELINE_CAPABILITIES.contains(text));
            for (item, text) in added {
                let message = format!(
                    "{} adds the `{text}` capability, which `restricted` does not allow",
                    container_subject(container)
                );
                cx.report(cx.diagnostic(item.range, message).with_help(HELP_ADD));
            }
        }
    }
}
