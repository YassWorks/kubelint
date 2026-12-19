//! KL1106 `invalid-enum-value`.

use kubelint_diagnostics::Severity;
use kubelint_k8s::{BuiltinKind, Object};
use kubelint_schema::ProblemKind;
use kubelint_yaml::Node;

use super::{has_placeholder, shown};
use crate::rules::object_subject;
use crate::{Category, ObjectContext, Rule, RuleMeta, did_you_mean};

/// Reports a string outside the values the API server accepts for its field, such as
/// `imagePullPolicy: always`. The allowed values come from a hand-written table in
/// `kubelint_schema`. A value with a template placeholder is skipped. A pod template's
/// `restartPolicy` is checked against the values its kind accepts.
pub struct InvalidEnumValue;

static META: RuleMeta = RuleMeta {
    code: "KL1106",
    name: "invalid-enum-value",
    category: Category::Correctness,
    default_severity: Severity::Error,
    default_enabled: true,
    fix: None,
    summary: "A value outside the allowed set of its field.",
    explanation: include_str!("invalid_enum_value.md"),
};

impl Rule for InvalidEnumValue {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let object = cx.object();
        let template = template_restart_policy(object);
        let mut template_unsupported = false;
        for problem in cx.schema_problems() {
            let ProblemKind::UnsupportedValue { value, allowed } = problem.kind else {
                continue;
            };
            if template.is_some_and(|(policy, _)| policy.range == value.range) {
                template_unsupported = true;
                continue;
            }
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
            let list = values(allowed, ", ");
            let help = match did_you_mean(text, allowed.iter().copied()) {
                Some(value) => format!("did you mean `{value}`? The values are {list}"),
                None => format!("use one of {list}"),
            };
            cx.report(cx.diagnostic(value.range, message).with_help(help));
        }
        if let Some((policy, allowed)) = template
            && let Some(text) = policy.as_str()
            && (template_unsupported || POD_RESTART_POLICIES.contains(&text))
            && !allowed.contains(&text)
            && !has_placeholder(text)
        {
            let message = format!(
                "`restartPolicy` of the pod template of {} cannot be `{}`",
                object_subject(object),
                shown(text)
            );
            let list = values(allowed, " or ");
            let help = match did_you_mean(text, allowed.iter().copied()) {
                Some(value) => {
                    format!("did you mean `{value}`? This pod template accepts only {list}")
                }
                None => format!("this pod template accepts only {list}"),
            };
            cx.report(cx.diagnostic(policy.range, message).with_help(help));
        }
    }
}

/// The kinds whose pod template accepts fewer restart policies than a pod.
const TEMPLATE_RESTART_POLICIES: &[(BuiltinKind, &[&str])] = &[
    (BuiltinKind::Deployment, ALWAYS),
    (BuiltinKind::StatefulSet, ALWAYS),
    (BuiltinKind::DaemonSet, ALWAYS),
    (BuiltinKind::ReplicaSet, ALWAYS),
    (BuiltinKind::ReplicationController, ALWAYS),
    (BuiltinKind::Job, TERMINATING),
    (BuiltinKind::CronJob, TERMINATING),
];

const ALWAYS: &[&str] = &["Always"];
const TERMINATING: &[&str] = &["OnFailure", "Never"];
const POD_RESTART_POLICIES: &[&str] = &["Always", "OnFailure", "Never"];

fn template_restart_policy(object: Object<'_>) -> Option<(&Node, &'static [&'static str])> {
    let policy = object.pod_spec()?.node().get("restartPolicy")?;
    let kind = BuiltinKind::parse(object.kind()?.as_str()?)?;
    let &(_, allowed) = TEMPLATE_RESTART_POLICIES
        .iter()
        .find(|&&(listed, _)| listed == kind)?;
    Some((policy, allowed))
}

fn values(values: &[&str], separator: &str) -> String {
    values
        .iter()
        .map(|value| format!("`{value}`"))
        .collect::<Vec<_>>()
        .join(separator)
}
