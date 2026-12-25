//! KL1105 `deprecated-api-version`.

use kubelint_diagnostics::Severity;
use kubelint_schema::deprecation;

use super::use_api_version;
use crate::rules::object_subject;
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports a kind, or an alpha or beta `apiVersion`, that the selected Kubernetes version
/// serves with a deprecation warning.
pub struct DeprecatedApiVersion;

static META: RuleMeta = RuleMeta {
    code: "KL1105",
    name: "deprecated-api-version",
    category: Category::Correctness,
    default_severity: Severity::Warning,
    default_enabled: true,
    fix: None,
    summary: "An `apiVersion` or kind that Kubernetes deprecated.",
    explanation: include_str!("deprecated_api_version.md"),
};

impl Rule for DeprecatedApiVersion {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let object = cx.object();
        let (Some(written), Some(kind), Some(gvk)) =
            (object.api_version(), object.kind(), object.gvk())
        else {
            return;
        };
        let Some(deprecated) = deprecation(gvk, cx.kubernetes_version()) else {
            return;
        };
        let diagnostic = if deprecated.version_only {
            let message = format!(
                "{} uses `{}`, which Kubernetes deprecated in 1.{}",
                object_subject(object),
                gvk.group_version(),
                deprecated.deprecated_in
            );
            let help = match deprecated.replacement {
                Some(replacement) => use_api_version(
                    replacement.group_version(),
                    deprecated.fields_changed,
                    META.code,
                ),
                None => format!(
                    "Kubernetes {} has no more stable version of `{}` that it does not \
                     deprecate: move to one once a release adds it",
                    cx.kubernetes_version(),
                    gvk.kind
                ),
            };
            cx.diagnostic(written.range, message).with_help(help)
        } else {
            let message = format!(
                "{} uses a kind that Kubernetes deprecated in 1.{}",
                object_subject(object),
                deprecated.deprecated_in
            );
            let mut diagnostic = cx.diagnostic(kind.range, message);
            if let Some(replacement) = deprecated.replacement {
                diagnostic = diagnostic.with_help(format!(
                    "replace it with a `{}` `{}`, whose fields differ (`kubelint rule KL1105`)",
                    replacement.group_version(),
                    replacement.kind
                ));
            }
            diagnostic
        };
        cx.report(diagnostic);
    }
}

#[cfg(test)]
mod tests;
