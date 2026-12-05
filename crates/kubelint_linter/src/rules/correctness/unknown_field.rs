//! KL1101 `unknown-field`.

use kubelint_diagnostics::Severity;
use kubelint_schema::{KubernetesVersion, Problem, ProblemKind, Schema};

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
        let unknown = |version| {
            Schema::embedded(version)
                .validate(object)
                .into_iter()
                .filter(|problem| matches!(problem.kind, ProblemKind::UnknownField { .. }))
        };
        let unknown_in_latest: Vec<String> = if version == KubernetesVersion::LATEST {
            Vec::new()
        } else {
            unknown(KubernetesVersion::LATEST)
                .map(|problem| problem.path.to_string())
                .collect()
        };
        for problem in unknown(version) {
            let Problem {
                kind: ProblemKind::UnknownField { key, known },
                path,
            } = problem
            else {
                continue;
            };
            let name = key.as_str().unwrap_or_default();
            if has_placeholder(name) {
                continue;
            }
            let path = path.to_string();
            let message = format!(
                "{} has no field `{path}` in Kubernetes {version}",
                object_subject(object),
            );
            let help = if version != KubernetesVersion::LATEST && !unknown_in_latest.contains(&path)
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

#[cfg(test)]
mod tests;
