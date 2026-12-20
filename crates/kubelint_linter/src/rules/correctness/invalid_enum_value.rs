//! KL1106 `invalid-enum-value`.

use kubelint_diagnostics::Severity;
use kubelint_k8s::{BuiltinKind, ContainerKind, Object};
use kubelint_schema::ProblemKind;
use kubelint_yaml::Node;

use super::{has_placeholder, shown};
use crate::rules::{container_subject, object_subject, string_value};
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
            if template
                .as_ref()
                .is_some_and(|template| template.policy.range == value.range)
            {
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
                "`{}` of {} cannot be {}",
                problem.path,
                object_subject(object),
                written(text)
            );
            let list = values(allowed, ", ");
            let help = match did_you_mean(text, allowed.iter().copied()) {
                Some(value) => format!("did you mean `{value}`? The values are {list}"),
                None => format!("use one of {list}"),
            };
            cx.report(cx.diagnostic(value.range, message).with_help(help));
        }
        if let Some(TemplatePolicy {
            policy,
            allowed,
            failure_policy,
        }) = template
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
            let help = match (did_you_mean(text, allowed.iter().copied()), failure_policy) {
                (Some(value), true) => format!(
                    "did you mean `{value}`? Only {list} is accepted when the Job has a \
                     `podFailurePolicy`"
                ),
                (None, true) => {
                    format!("only {list} is accepted when the Job has a `podFailurePolicy`")
                }
                (Some(value), false) => {
                    format!("did you mean `{value}`? This pod template accepts only {list}")
                }
                (None, false) => format!("this pod template accepts only {list}"),
            };
            cx.report(cx.diagnostic(policy.range, message).with_help(help));
        }
        if cx.kubernetes_version().minor() >= CONTAINER_RESTART_POLICY_CHECKED {
            check_container_restart_policies(cx);
        }
    }
}

/// The first minor version whose server validates a container `restartPolicy`. Before
/// it, the server drops the field:
/// <https://github.com/kubernetes/kubernetes/blob/v1.37.4/pkg/api/pod/util.go#L2087>
const CONTAINER_RESTART_POLICY_CHECKED: u32 = 35;

/// Reports a container `restartPolicy` outside [`POD_RESTART_POLICIES`], an empty one
/// included:
/// <https://github.com/kubernetes/kubernetes/blob/v1.37.4/pkg/apis/core/validation/validation.go#L3796>.
/// Ephemeral containers are skipped: the server refuses them on create
/// (<https://github.com/kubernetes/kubernetes/blob/v1.37.4/pkg/apis/core/validation/validation.go#L5770>)
/// and forbids a `restartPolicy` on one.
fn check_container_restart_policies(cx: &mut ObjectContext<'_>) {
    let object = cx.object();
    let Some(pod) = object.pod_spec() else {
        return;
    };
    for container in pod
        .containers()
        .filter(|container| container.kind() != ContainerKind::Ephemeral)
    {
        let Some(value) = container.node().get("restartPolicy") else {
            continue;
        };
        let Some(text) = string_value(value)
            .filter(|text| !POD_RESTART_POLICIES.contains(text) && !has_placeholder(text))
        else {
            continue;
        };
        let message = format!(
            "`restartPolicy` of {} of {} cannot be {}",
            container_subject(container),
            object_subject(object),
            written(text)
        );
        let list = values(POD_RESTART_POLICIES, ", ");
        let help = match did_you_mean(text, POD_RESTART_POLICIES.iter().copied()) {
            Some(value) => format!("did you mean `{value}`? The values are {list}"),
            None => format!("use one of {list}, or leave it out"),
        };
        cx.report(cx.diagnostic(value.range, message).with_help(help));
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

const NEVER: &[&str] = &["Never"];

struct TemplatePolicy<'a> {
    policy: &'a Node,
    allowed: &'static [&'static str],
    failure_policy: bool,
}

fn template_restart_policy(object: Object<'_>) -> Option<TemplatePolicy<'_>> {
    let policy = object.pod_spec()?.node().get("restartPolicy")?;
    let kind = BuiltinKind::parse(object.kind()?.as_str()?)?;
    let &(_, allowed) = TEMPLATE_RESTART_POLICIES
        .iter()
        .find(|&&(listed, _)| listed == kind)?;
    // A Job whose spec has a `podFailurePolicy`, even an empty one, accepts only `Never`:
    // https://github.com/kubernetes/kubernetes/blob/v1.37.4/pkg/apis/batch/validation/validation.go#L308
    let failure_policy = object
        .job_spec()
        .and_then(|job| job.get("podFailurePolicy"))
        .is_some_and(|value| value.as_mapping().is_some());
    Some(TemplatePolicy {
        policy,
        allowed: if failure_policy { NEVER } else { allowed },
        failure_policy,
    })
}

/// The value as a message shows it: quoted, or "empty".
fn written(text: &str) -> String {
    if text.is_empty() {
        "empty".to_owned()
    } else {
        format!("`{}`", shown(text))
    }
}

fn values(values: &[&str], separator: &str) -> String {
    values
        .iter()
        .map(|value| format!("`{value}`"))
        .collect::<Vec<_>>()
        .join(separator)
}

#[cfg(test)]
mod tests;
