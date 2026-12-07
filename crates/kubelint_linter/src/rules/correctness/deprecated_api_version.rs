//! KL1105 `deprecated-api-version`.

use kubelint_diagnostics::Severity;
use kubelint_schema::deprecation;

use crate::rules::object_subject;
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports a kind that the selected Kubernetes version serves with a deprecation
/// warning.
pub struct DeprecatedApiVersion;

static META: RuleMeta = RuleMeta {
    code: "KL1105",
    name: "deprecated-api-version",
    category: Category::Correctness,
    default_severity: Severity::Warning,
    default_enabled: true,
    summary: "An `apiVersion` or kind that Kubernetes deprecated.",
    explanation: include_str!("deprecated_api_version.md"),
};

impl Rule for DeprecatedApiVersion {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let object = cx.object();
        let (Some(kind), Some(gvk)) = (object.kind(), object.gvk()) else {
            return;
        };
        let Some(deprecated) = deprecation(gvk, cx.kubernetes_version()) else {
            return;
        };
        let message = format!(
            "{} uses a kind that Kubernetes deprecated in 1.{}",
            object_subject(object),
            deprecated.deprecated_in
        );
        let help = format!(
            "replace it with a `{}` `{}`, whose fields differ (`kubelint rule KL1105`)",
            deprecated.replacement_api_version, deprecated.replacement_kind
        );
        cx.report(cx.diagnostic(kind.range, message).with_help(help));
    }
}
