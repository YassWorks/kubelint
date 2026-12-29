//! KL3008 `autoscaled-replicas`.

use kubelint_diagnostics::{Label, Severity};
use kubelint_k8s::{BuiltinKind, GroupVersion, Object};
use kubelint_source::TextRange;
use kubelint_yaml::{Entry, ResolvedScalar};

use crate::rules::correctness::entry_range;
use crate::rules::{Identity, object_subject, written_namespace};
use crate::{Category, Rule, RuleMeta, RunContext};

/// Reports a workload that sets `spec.replicas` while a HorizontalPodAutoscaler of its file
/// scales it.
///
/// `replicas: 0` is skipped: it turns the autoscaler off until someone scales the workload
/// up.
pub struct AutoscaledReplicas;

static META: RuleMeta = RuleMeta {
    code: "KL3008",
    name: "autoscaled-replicas",
    category: Category::Reliability,
    default_severity: Severity::Warning,
    default_enabled: true,
    fix: None,
    summary: "A workload with a HorizontalPodAutoscaler sets `replicas`.",
    explanation: include_str!("autoscaled_replicas.md"),
};

impl Rule for AutoscaledReplicas {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_all(&self, cx: &mut RunContext<'_>) {
        for file in cx.objects().chunk_by(|a, b| a.file == b.file) {
            let autoscalers: Vec<_> = file
                .iter()
                .filter_map(|lint| {
                    let (target, range) = scale_target(lint.object)?;
                    Some((target, lint.object, range))
                })
                .collect();
            for lint in file {
                let Some(replicas) = fixed_replicas(lint.object) else {
                    continue;
                };
                let workload = Identity::new(lint.object);
                let Some(&(_, autoscaler, range)) = autoscalers
                    .iter()
                    .find(|(target, ..)| Some(*target) == workload)
                else {
                    continue;
                };
                cx.report(
                    cx.diagnostic(
                        lint.file,
                        entry_range(replicas),
                        format!(
                            "{} sets `replicas`, which {} controls",
                            object_subject(lint.object),
                            object_subject(autoscaler)
                        ),
                    )
                    .with_secondary(
                        Label::new(lint.file, range).with_message("the autoscaler's target"),
                    )
                    .with_help(
                        "remove `replicas`, so that applying the file keeps the autoscaler's \
                         count (`kubelint rule KL3008` has the steps for a running workload)",
                    ),
                );
            }
        }
    }
}

/// The target of a HorizontalPodAutoscaler and where the file names it. The controller
/// looks a target up by group and kind, whatever its version.
///
/// Source: `reconcileAutoscaler` in `pkg/controller/podautoscaler/horizontal.go`.
fn scale_target(object: Object<'_>) -> Option<(Identity<'_>, TextRange)> {
    if object.builtin_kind() != Some(BuiltinKind::HorizontalPodAutoscaler) {
        return None;
    }
    let reference = object.node().get_path(&["spec", "scaleTargetRef"])?;
    let name = reference.get_entry("name")?;
    let target = Identity {
        group: match reference.get("apiVersion") {
            Some(version) => GroupVersion::parse(version.as_str()?)?.group,
            None => "",
        },
        kind: reference.get("kind")?.as_str()?,
        namespace: written_namespace(object),
        name: name.value.as_str()?,
    };
    Some((target, entry_range(name)))
}

/// The `replicas` entry of a workload that an autoscaler can scale, when it is a number
/// above 0.
fn fixed_replicas(object: Object<'_>) -> Option<&Entry> {
    let (BuiltinKind::Deployment
    | BuiltinKind::StatefulSet
    | BuiltinKind::ReplicaSet
    | BuiltinKind::ReplicationController) = object.builtin_kind()?
    else {
        return None;
    };
    object
        .node()
        .get("spec")?
        .get_entry("replicas")
        .filter(|replicas| {
            replicas
                .value
                .as_scalar()
                .is_some_and(|count| matches!(count.resolve_kubernetes(), ResolvedScalar::Int(1..)))
        })
}
