//! KL1103 `missing-required-field`.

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
/// the server fills in or accepts as missing. The `spec` of the kinds in
/// `SPEC_REQUIRED` is reported too, which no OpenAPI schema requires. A mapping with a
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
    summary: "A field the Kubernetes API server requires is absent.",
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

/// The kinds the server rejects without `spec`, or with a null one, each with the help
/// for adding it. Each kind has an end to end case in the rule's fixture.
const SPEC_REQUIRED: &[(BuiltinKind, &str)] = &[
    (BuiltinKind::Pod, "add a `spec` with at least one container"),
    (BuiltinKind::Deployment, WORKLOAD_SPEC),
    (BuiltinKind::StatefulSet, WORKLOAD_SPEC),
    (BuiltinKind::DaemonSet, WORKLOAD_SPEC),
    (BuiltinKind::ReplicaSet, WORKLOAD_SPEC),
    (BuiltinKind::ReplicationController, WORKLOAD_SPEC),
    (
        BuiltinKind::Job,
        "add a `spec` with the pod `template` of the Job",
    ),
    (
        BuiltinKind::CronJob,
        "add a `spec` with a `schedule` and the `jobTemplate` of the Jobs to run",
    ),
    (
        BuiltinKind::HorizontalPodAutoscaler,
        "add a `spec` with the `scaleTargetRef` of the workload to scale and `maxReplicas`",
    ),
    (
        BuiltinKind::Service,
        "add a `spec` with the `ports` the Service exposes",
    ),
    (
        BuiltinKind::PersistentVolumeClaim,
        "add a `spec` with the `accessModes` and the storage `resources` the claim requests",
    ),
    (
        BuiltinKind::PersistentVolume,
        "add a `spec` with the `capacity`, the `accessModes` and the volume's source",
    ),
    (
        BuiltinKind::Ingress,
        "add a `spec` with `rules` or a `defaultBackend`",
    ),
    (
        BuiltinKind::IngressClass,
        "add a `spec` with the `controller` that implements the class",
    ),
    (
        BuiltinKind::VolumeAttachment,
        "add a `spec` with the `attacher`, the `nodeName` and the volume `source`",
    ),
    (
        BuiltinKind::CustomResourceDefinition,
        "add a `spec` with the `group`, `names`, `scope` and `versions` of the resource",
    ),
];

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
        let spec_help = object.builtin_kind().and_then(|kind| {
            SPEC_REQUIRED
                .iter()
                .find(|&&(required, _)| required == kind)
        });
        let node = object.node();
        if let Some(&(_, help)) = spec_help
            && node.get("spec").is_none_or(Node::is_kubernetes_null)
            && !has_placeholder_key(node)
        {
            let message = format!("{} has no `spec`", object_subject(object));
            cx.report(cx.diagnostic(range(node, "spec"), message).with_help(help));
        }
        for problem in cx.schema_problems() {
            let ProblemKind::MissingField {
                object: mapping,
                field,
                definition: Some(definition),
            } = problem.kind
            else {
                continue;
            };
            let Some(help) = help(definition, field) else {
                continue;
            };
            if has_placeholder_key(mapping) {
                continue;
            }
            let message = format!("{} has no `{}`", object_subject(object), problem.path);
            cx.report(
                cx.diagnostic(range(mapping, field), message)
                    .with_help(help),
            );
        }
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
