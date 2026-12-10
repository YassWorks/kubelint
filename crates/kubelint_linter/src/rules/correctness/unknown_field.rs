//! KL1101 `unknown-field`.

use kubelint_diagnostics::Severity;
use kubelint_k8s::Object;
use kubelint_schema::{KubernetesVersion, ProblemKind, Schema};

use super::has_placeholder;
use crate::rules::object_subject;
use crate::{Category, ObjectContext, Rule, RuleMeta, did_you_mean};

/// Reports a key that the schema of the object's kind does not define, at the selected
/// Kubernetes version. `kubectl apply` validates fields strictly by default, so the
/// server rejects the whole object. A key with a template placeholder is skipped.
pub struct UnknownField;

static META: RuleMeta = RuleMeta {
    code: "KL1101",
    name: "unknown-field",
    category: Category::Correctness,
    default_severity: Severity::Error,
    default_enabled: true,
    fix: None,
    summary: "A field that does not exist in the Kubernetes API schema.",
    explanation: include_str!("unknown_field.md"),
};

impl Rule for UnknownField {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let object = cx.object();
        let version = cx.kubernetes_version();
        let mut unknown_in_latest = None;
        for problem in cx.schema_problems() {
            let ProblemKind::UnknownField { key, known } = problem.kind else {
                continue;
            };
            let name = key.as_str().unwrap_or_default();
            if has_placeholder(name) {
                continue;
            }
            let path = problem.path.to_string();
            let message = format!(
                "{} has no field `{path}` in Kubernetes {version}",
                object_subject(object),
            );
            let help = if version != KubernetesVersion::LATEST
                && !unknown_in_latest
                    .get_or_insert_with(|| unknown_paths(object))
                    .contains(&path)
            {
                format!(
                    "`{name}` exists in later Kubernetes versions: lint with the \
                     `--kubernetes-version` your cluster runs"
                )
            } else if let Some(field) =
                did_you_mean(name, known.properties.keys().map(String::as_str))
            {
                format!("did you mean `{field}`?")
            } else {
                "remove it, or check its spelling and indentation".to_owned()
            };
            cx.report(cx.diagnostic(key.range, message).with_help(help));
        }
    }
}

/// The paths of the unknown fields of `object` in the latest Kubernetes version.
fn unknown_paths(object: Object<'_>) -> Vec<String> {
    Schema::embedded(KubernetesVersion::LATEST)
        .validate(object)
        .into_iter()
        .filter(|problem| matches!(problem.kind, ProblemKind::UnknownField { .. }))
        .map(|problem| problem.path.to_string())
        .collect()
}

#[cfg(test)]
mod tests;
