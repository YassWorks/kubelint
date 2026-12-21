//! KL1107 `invalid-base64`.

use kubelint_diagnostics::Severity;
use kubelint_k8s::BuiltinKind;
use kubelint_schema::{ProblemKind, Segment};

use super::has_placeholder;
use crate::rules::object_subject;
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports a string in a field the API server decodes as base64 (Secret `data`,
/// ConfigMap `binaryData`, `caBundle`) that is not valid base64. A value with a template
/// placeholder is skipped.
pub struct InvalidBase64;

static META: RuleMeta = RuleMeta {
    code: "KL1107",
    name: "invalid-base64",
    category: Category::Correctness,
    default_severity: Severity::Error,
    default_enabled: true,
    fix: None,
    summary: "A value that is not valid base64 in a field that holds base64.",
    explanation: include_str!("invalid_base64.md"),
};

impl Rule for InvalidBase64 {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let object = cx.object();
        for problem in cx.schema_problems() {
            let ProblemKind::InvalidBase64 { value } = problem.kind else {
                continue;
            };
            if value.as_str().is_some_and(has_placeholder) {
                continue;
            }
            let message = format!(
                "`{}` of {} is not valid base64",
                problem.path,
                object_subject(object)
            );
            let help = match (object.builtin_kind(), problem.path.0.first()) {
                (Some(BuiltinKind::Secret), Some(Segment::Field("data"))) => {
                    "write the value in base64, or move it to `stringData`, which takes plain text"
                }
                (Some(BuiltinKind::ConfigMap), Some(Segment::Field("binaryData"))) => {
                    "write the value in base64, or move text to `data`, which takes plain text"
                }
                _ => {
                    "write the value in base64, such as the output of `base64 < file | tr -d '\\n'`"
                }
            };
            cx.report(cx.diagnostic(value.range, message).with_help(help));
        }
    }
}
