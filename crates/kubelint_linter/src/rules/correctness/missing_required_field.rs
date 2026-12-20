//! KL1103 `missing-required-field`.

use std::fmt::Display;

use kubelint_diagnostics::Severity;
use kubelint_k8s::BuiltinKind;
use kubelint_schema::ProblemKind;
use kubelint_source::TextRange;
use kubelint_yaml::{Entry, Node};

use super::has_placeholder;
use crate::rules::object_subject;
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports a field that the API server rejects an object without, such as the
/// `selector` of a Deployment or the `name` of a container. Only the fields in
/// `REJECTED_WHEN_MISSING` are reported: the OpenAPI `required` lists also name fields
/// the server fills in or accepts as missing. The fields in `REQUIRED_BEYOND_SCHEMA` and the
/// `ports` of a Service are reported too, which no OpenAPI schema requires. A mapping with a
/// key that holds a template placeholder is skipped, as the key may become the missing
/// field.
pub struct MissingRequiredField;

static META: RuleMeta = RuleMeta {
    code: "KL1103",
    name: "missing-required-field",
    category: Category::Correctness,
    default_severity: Severity::Error,
    default_enabled: true,
    fix: None,
    summary: "A field the Kubernetes API server requires is absent or empty.",
    explanation: include_str!("missing_required_field.md"),
};

/// Each definition, then each field it requires and the help for adding it. Each field
/// has an end to end case in the rule's fixture.
const REJECTED_WHEN_MISSING: &[(&str, &[(&str, &str)])] = &[
    (
        "io.k8s.api.apps.v1.DaemonSetSpec",
        &[("selector", SELECTOR), ("template", TEMPLATE)],
    ),
    (
        "io.k8s.api.apps.v1.DeploymentSpec",
        &[("selector", SELECTOR), ("template", TEMPLATE)],
    ),
    (
        "io.k8s.api.apps.v1.ReplicaSetSpec",
        &[("selector", SELECTOR)],
    ),
    (
        "io.k8s.api.apps.v1.StatefulSetSpec",
        &[("selector", SELECTOR), ("template", TEMPLATE)],
    ),
    (
        "io.k8s.api.autoscaling.v1.CrossVersionObjectReference",
        &[("kind", TARGET_KIND), ("name", TARGET_NAME)],
    ),
    (
        "io.k8s.api.autoscaling.v1.HorizontalPodAutoscalerSpec",
        &[
            ("scaleTargetRef", SCALE_TARGET),
            ("maxReplicas", MAX_REPLICAS),
        ],
    ),
    (
        "io.k8s.api.autoscaling.v2.CrossVersionObjectReference",
        &[("kind", TARGET_KIND), ("name", TARGET_NAME)],
    ),
    (
        "io.k8s.api.autoscaling.v2.HorizontalPodAutoscalerSpec",
        &[
            ("scaleTargetRef", SCALE_TARGET),
            ("maxReplicas", MAX_REPLICAS),
        ],
    ),
    (
        "io.k8s.api.batch.v1.CronJobSpec",
        &[
            (
                "schedule",
                "add a `schedule` in cron format, such as `\"0 * * * *\"`",
            ),
            (
                "jobTemplate",
                "add a `jobTemplate` with the pod `template` of the Jobs to run",
            ),
        ],
    ),
    (
        "io.k8s.api.batch.v1.JobSpec",
        &[(
            "template",
            "add a pod `template` with at least one container and a `restartPolicy` of \
             `OnFailure` or `Never`",
        )],
    ),
    (
        "io.k8s.api.core.v1.Container",
        &[(
            "name",
            "add a `name` that no other container of the pod uses",
        )],
    ),
    (
        "io.k8s.api.core.v1.ContainerPort",
        &[(
            "containerPort",
            "add the `containerPort` number the container listens on",
        )],
    ),
    (
        "io.k8s.api.core.v1.PodSpec",
        &[(
            "containers",
            "add a `containers` list with at least one container",
        )],
    ),
    (
        "io.k8s.api.core.v1.ServicePort",
        &[("port", "add the `port` number the Service exposes")],
    ),
];

/// The fields the server rejects an object without, or with a null one, that no OpenAPI
/// schema requires: each kind, the path of the field and the help for adding it. A field
/// is checked only when every mapping on its path is written. Each entry has an end to
/// end case in the rule's fixture.
const REQUIRED_BEYOND_SCHEMA: &[(BuiltinKind, &[&str], &str)] = &[
    (
        BuiltinKind::Pod,
        &["spec"],
        "add a `spec` with at least one container",
    ),
    (BuiltinKind::Deployment, &["spec"], WORKLOAD_SPEC),
    (BuiltinKind::StatefulSet, &["spec"], WORKLOAD_SPEC),
    (BuiltinKind::DaemonSet, &["spec"], WORKLOAD_SPEC),
    (BuiltinKind::ReplicaSet, &["spec"], WORKLOAD_SPEC),
    (BuiltinKind::ReplicationController, &["spec"], WORKLOAD_SPEC),
    (
        BuiltinKind::Job,
        &["spec"],
        "add a `spec` with the pod `template` of the Job",
    ),
    (
        BuiltinKind::CronJob,
        &["spec"],
        "add a `spec` with a `schedule` and the `jobTemplate` of the Jobs to run",
    ),
    (
        BuiltinKind::HorizontalPodAutoscaler,
        &["spec"],
        "add a `spec` with the `scaleTargetRef` of the workload to scale and `maxReplicas`",
    ),
    (
        BuiltinKind::Service,
        &["spec"],
        "add a `spec` with the `ports` the Service exposes",
    ),
    (
        BuiltinKind::PersistentVolumeClaim,
        &["spec"],
        "add a `spec` with the `accessModes` and the storage `resources` the claim requests",
    ),
    (
        BuiltinKind::PersistentVolume,
        &["spec"],
        "add a `spec` with the `capacity`, the `accessModes` and the volume's source",
    ),
    (
        BuiltinKind::Ingress,
        &["spec"],
        "add a `spec` with `rules` or a `defaultBackend`",
    ),
    (
        BuiltinKind::IngressClass,
        &["spec"],
        "add a `spec` with the `controller` that implements the class",
    ),
    (
        BuiltinKind::VolumeAttachment,
        &["spec"],
        "add a `spec` with the `attacher`, the `nodeName` and the volume `source`",
    ),
    (
        BuiltinKind::CustomResourceDefinition,
        &["spec"],
        "add a `spec` with the `group`, `names`, `scope` and `versions` of the resource",
    ),
    (
        BuiltinKind::PodTemplate,
        &["template"],
        "add a pod `template` with at least one container",
    ),
    (BuiltinKind::ReplicaSet, &["spec", "template"], TEMPLATE),
    (
        BuiltinKind::ReplicationController,
        &["spec", "template"],
        TEMPLATE,
    ),
    (BuiltinKind::PodTemplate, &["template", "spec"], POD_SPEC),
    (
        BuiltinKind::Deployment,
        &["spec", "template", "spec"],
        POD_SPEC,
    ),
    (
        BuiltinKind::StatefulSet,
        &["spec", "template", "spec"],
        POD_SPEC,
    ),
    (
        BuiltinKind::DaemonSet,
        &["spec", "template", "spec"],
        POD_SPEC,
    ),
    (
        BuiltinKind::ReplicaSet,
        &["spec", "template", "spec"],
        POD_SPEC,
    ),
    (
        BuiltinKind::ReplicationController,
        &["spec", "template", "spec"],
        POD_SPEC,
    ),
    (
        BuiltinKind::Job,
        &["spec", "template", "spec"],
        JOB_POD_SPEC,
    ),
    (
        BuiltinKind::CronJob,
        &["spec", "jobTemplate", "spec"],
        "add a `spec` with the pod `template` of the Jobs",
    ),
    (
        BuiltinKind::CronJob,
        &["spec", "jobTemplate", "spec", "template", "spec"],
        JOB_POD_SPEC,
    ),
    (
        BuiltinKind::Job,
        &["spec", "template", "spec", "restartPolicy"],
        JOB_RESTART_POLICY,
    ),
    (
        BuiltinKind::CronJob,
        &[
            "spec",
            "jobTemplate",
            "spec",
            "template",
            "spec",
            "restartPolicy",
        ],
        JOB_RESTART_POLICY,
    ),
    (
        BuiltinKind::HorizontalPodAutoscaler,
        &["spec", "scaleTargetRef", "apiVersion"],
        "add the `apiVersion` of the workload to scale, such as `apps/v1`",
    ),
];

const POD_SPEC: &str = "add a pod `spec` with at least one container";
const JOB_POD_SPEC: &str = "add a pod `spec` with at least one container and a `restartPolicy` of `OnFailure` or \
     `Never`";
const JOB_RESTART_POLICY: &str =
    "add a `restartPolicy` of `OnFailure` or `Never`, the only values a Job's pods accept";
const WORKLOAD_SPEC: &str =
    "add a `spec` with a `selector` and a pod `template` whose labels it matches";
const SELECTOR: &str = "add a `selector` with `matchLabels` that the pod template's labels match";
const SCALE_TARGET: &str =
    "add a `scaleTargetRef` with the `apiVersion`, `kind` and `name` of the workload to scale";
const MAX_REPLICAS: &str = "add a `maxReplicas` of at least `minReplicas`, which defaults to 1";
const TARGET_KIND: &str = "add the `kind` of the workload to scale, such as `Deployment`";
const TARGET_NAME: &str = "add the `name` of the workload to scale";
const TEMPLATE: &str =
    "add a pod `template` with the labels of the selector and at least one container";

impl Rule for MissingRequiredField {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let object = cx.object();
        if let Some(kind) = object.builtin_kind() {
            for &(_, path, help) in REQUIRED_BEYOND_SCHEMA
                .iter()
                .filter(|&&(required, ..)| required == kind)
            {
                report_missing(cx, path, help);
            }
            if kind == BuiltinKind::Service {
                check_service_ports(cx);
            }
        }
        for problem in cx.schema_problems() {
            let ProblemKind::MissingField {
                object: mapping,
                field,
                definition: Some(definition),
                empty,
            } = problem.kind
            else {
                continue;
            };
            if let Some(help) = help(definition, field)
                && !has_placeholder_key(mapping)
            {
                report(cx, mapping, field, empty, &problem.path, help);
            }
        }
    }
}

/// Reports the field at `path` when its mapping lacks it or holds a null or empty one.
/// A parent that is not a mapping or has a placeholder key is skipped, and an empty value
/// of the wrong type, such as `spec: ""`, is left to KL1102.
fn report_missing(cx: &mut ObjectContext<'_>, path: &[&str], help: &str) {
    let Some((field, parent)) = path.split_last() else {
        return;
    };
    let Some(mapping) = cx.object().node().get_path(parent) else {
        return;
    };
    if mapping.as_mapping().is_none() || has_placeholder_key(mapping) {
        return;
    }
    match mapping.get(field) {
        Some(value) if value.is_kubernetes_empty() => {
            // The schema does not require these fields, so it never reports them empty.
            let wrong_type = cx.schema_problems().iter().any(|problem| {
                matches!(problem.kind, ProblemKind::WrongType { value: other, .. } if other.range == value.range)
            });
            if !wrong_type {
                report(cx, mapping, field, Some(value), &path.join("."), help);
            }
        }
        Some(value) if !value.is_kubernetes_null() => {}
        _ => report(cx, mapping, field, None, &path.join("."), help),
    }
}

/// Reports `field` of `mapping` as missing, or as `empty` when that value is written. An
/// empty value is reported at the field's key when an alias or merge key brings it from
/// elsewhere, or when it has no text (an empty block scalar).
fn report(
    cx: &mut ObjectContext<'_>,
    mapping: &Node,
    field: &str,
    empty: Option<&Node>,
    path: &dyn Display,
    help: &str,
) {
    let subject = object_subject(cx.object());
    let diagnostic = match empty {
        Some(value) => {
            let own = !value.range.is_empty() && mapping.range.contains_range(value.range);
            let range = if own {
                value.range
            } else {
                range(mapping, field)
            };
            cx.diagnostic(range, format!("{subject} has an empty `{path}`"))
        }
        None => cx.diagnostic(range(mapping, field), format!("{subject} has no `{path}`")),
    };
    cx.report(diagnostic.with_help(help));
}

/// Reports a Service without `ports`, unless it is headless (`clusterIP: None`) or of
/// type `ExternalName`, which the server accepts without ports. The server reads a
/// headless Service from `clusterIPs`, which must start with `clusterIP`, so checking
/// `clusterIP` is enough:
/// <https://github.com/kubernetes/kubernetes/blob/v1.37.4/pkg/apis/core/validation/validation.go#L9643>
fn check_service_ports(cx: &mut ObjectContext<'_>) {
    let spec = cx.object().node().get("spec");
    let value = |field| spec?.get(field)?.as_str();
    let (cluster_ip, kind) = (value("clusterIP"), value("type"));
    let exempt = cluster_ip == Some("None")
        || kind == Some("ExternalName")
        || [cluster_ip, kind]
            .into_iter()
            .flatten()
            .any(has_placeholder);
    if !exempt {
        report_missing(
            cx,
            &["spec", "ports"],
            "add the `ports` the Service exposes, or set `clusterIP: None` for a headless \
             Service",
        );
    }
}

fn has_placeholder_key(mapping: &Node) -> bool {
    mapping
        .entries()
        .any(|entry| entry.key.as_str().is_some_and(has_placeholder))
}

fn help(definition: &str, field: &str) -> Option<&'static str> {
    let (_, fields) = REJECTED_WHEN_MISSING
        .iter()
        .find(|&&(name, _)| name == definition)?;
    fields
        .iter()
        .find(|&&(name, _)| name == field)
        .map(|&(_, help)| help)
}

/// The field's key when it is written with a null value, else the first key of the
/// mapping that lacks it, so the finding stays on one line, or the whole node when it
/// has no key (`{}`, or a null list item). A key that a `<<` merge key copied in keeps
/// the range of its anchor, so only keys inside the mapping count.
fn range(mapping: &Node, field: &str) -> TextRange {
    let own = |entry: &&Entry| mapping.range.contains_range(entry.key.range);
    mapping
        .get_entry(field)
        .filter(own)
        .or_else(|| mapping.entries().find(own))
        .map_or(mapping.range, |entry| entry.key.range)
}
