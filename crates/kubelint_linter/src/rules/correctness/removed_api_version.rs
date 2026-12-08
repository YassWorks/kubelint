//! KL1104 `removed-api-version`.

use kubelint_diagnostics::Severity;
use kubelint_schema::removal;

use crate::rules::object_subject;
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports an `apiVersion` that the selected Kubernetes version no longer serves for the
/// object's kind, from the removals of the Kubernetes deprecation guide and the alpha and
/// beta versions dropped inside the window.
pub struct RemovedApiVersion;

static META: RuleMeta = RuleMeta {
    code: "KL1104",
    name: "removed-api-version",
    category: Category::Correctness,
    default_severity: Severity::Error,
    default_enabled: true,
    summary: "An `apiVersion` that Kubernetes no longer serves.",
    explanation: include_str!("removed_api_version.md"),
};

impl Rule for RemovedApiVersion {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let object = cx.object();
        let (Some(written), Some(gvk)) = (object.api_version(), object.gvk()) else {
            return;
        };
        let Some(removed) = removal(gvk, cx.kubernetes_version()) else {
            return;
        };
        let message = format!(
            "{} uses `{}`, which Kubernetes removed in 1.{}",
            object_subject(object),
            gvk.group_version(),
            removed.removed_in
        );
        let help = match removed.replacement {
            Some(replacement) if removed.fields_changed => format!(
                "use `apiVersion: {replacement}`, and update the fields it changed \
                 (`kubelint rule KL1104`)"
            ),
            Some(replacement) => format!("use `apiVersion: {replacement}`"),
            None => format!("remove it: Kubernetes has no `{}` kind any more", gvk.kind),
        };
        cx.report(cx.diagnostic(written.range, message).with_help(help));
    }
}
