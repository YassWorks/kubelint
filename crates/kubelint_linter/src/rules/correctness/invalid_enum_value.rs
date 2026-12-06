//! KL1106 `invalid-enum-value`.

use kubelint_diagnostics::Severity;
use kubelint_schema::{ProblemKind, Schema};

use super::{has_placeholder, shown};
use crate::rules::object_subject;
use crate::{Category, ObjectContext, Rule, RuleMeta, did_you_mean};

/// Reports a string outside the values the API server accepts for its field, such as
/// `imagePullPolicy: always`. The allowed values come from a hand-written table in
/// `kubelint_schema`. A value with a template placeholder is skipped.
pub struct InvalidEnumValue;

static META: RuleMeta = RuleMeta {
    code: "KL1106",
    name: "invalid-enum-value",
    category: Category::Correctness,
    default_severity: Severity::Error,
    default_enabled: true,
    summary: "A value outside the allowed set of its field.",
    explanation: include_str!("invalid_enum_value.md"),
};

impl Rule for InvalidEnumValue {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let object = cx.object();
        for problem in Schema::embedded(cx.kubernetes_version()).validate(object) {
            let ProblemKind::UnsupportedValue { value, allowed } = problem.kind else {
                continue;
            };
            let Some(text) = value.as_str() else {
                continue;
            };
            if has_placeholder(text) {
                continue;
            }
            let message = format!(
                "`{}` of {} cannot be `{}`",
                problem.path,
                object_subject(object),
                shown(text)
            );
            let list = allowed
                .iter()
                .map(|value| format!("`{value}`"))
                .collect::<Vec<_>>()
                .join(", ");
            let help = match did_you_mean(text, allowed.iter().copied()) {
                Some(value) => format!("did you mean `{value}`? The values are {list}"),
                None => format!("use one of {list}"),
            };
            cx.report(cx.diagnostic(value.range, message).with_help(help));
        }
    }
}
