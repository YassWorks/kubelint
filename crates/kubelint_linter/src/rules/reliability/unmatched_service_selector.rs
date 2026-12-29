//! KL3007 `unmatched-service-selector`.

use kubelint_diagnostics::{Label, Severity};
use kubelint_k8s::{BuiltinKind, Object, PodSpec};
use kubelint_yaml::{Entry, Node};

use crate::rules::correctness::{entry_range, has_placeholder, label_text};
use crate::rules::{object_subject, string_value};
use crate::suggest::edit_distance;
use crate::{Category, LintObject, Rule, RuleMeta, RunContext};

/// Reports a Service whose selector matches no pod template of its file, when the file has
/// the workload it was probably written for.
///
/// The pods of a Service can be defined elsewhere or get labels while they run, so the rule
/// stays silent where that is likely, as `docs/rules/README.md` records.
pub struct UnmatchedServiceSelector;

static META: RuleMeta = RuleMeta {
    code: "KL3007",
    name: "unmatched-service-selector",
    category: Category::Reliability,
    default_severity: Severity::Warning,
    default_enabled: true,
    fix: None,
    summary: "A Service selects none of the pods defined in its file.",
    explanation: include_str!("unmatched_service_selector.md"),
};

impl Rule for UnmatchedServiceSelector {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_all(&self, cx: &mut RunContext<'_>) {
        for file in cx.objects().chunk_by(|a, b| a.file == b.file) {
            let Some(manifests) = Manifests::new(file) else {
                continue;
            };
            let unselected = manifests.unselected_workloads();
            for service in &manifests.services {
                let Some((workload, label, other)) = manifests.mismatch(service, &unselected)
                else {
                    continue;
                };
                let pods = match workload.object.builtin_kind() {
                    Some(BuiltinKind::Pod) => object_subject(workload.object),
                    _ => format!("the pod template of {}", object_subject(workload.object)),
                };
                cx.report(
                    cx.diagnostic(
                        file[0].file,
                        entry_range(label.entry),
                        format!(
                            "{} selects none of the pods defined in this file (`{}: {}`)",
                            object_subject(service.object),
                            label.key,
                            label_text(&label.entry.value)
                        ),
                    )
                    .with_secondary(
                        Label::new(file[0].file, entry_range(other.entry)).with_message(format!(
                            "{pods} has `{}: {}`",
                            other.key,
                            label_text(&other.entry.value)
                        )),
                    )
                    .with_help(
                        "set `spec.selector` to the labels of the pods that the Service is for",
                    ),
                );
            }
        }
    }
}

/// The objects of one file that decide which pods a Service selects.
struct Manifests<'a> {
    services: Vec<Labeled<'a>>,
    workloads: Vec<Labeled<'a>>,
}

impl<'a> Manifests<'a> {
    /// `None` when an object can add pods or labels that the file does not show: a custom
    /// resource, a patch, or a label that is a template placeholder or a schema problem.
    fn new(file: &[LintObject<'a>]) -> Option<Self> {
        let mut services = Vec::new();
        let mut workloads = Vec::new();
        for lint in file {
            let object = lint.object;
            if let Some(selector) = selector(object) {
                services.push(Labeled::new(object, Some(selector))?);
            } else if object.pod_spec().is_some() || is_pod_controller(object) {
                let labels = object.pod_spec().and_then(PodSpec::labels);
                let workload = Labeled::new(object, labels)?;
                // The API server rejects a controller without template labels, so a file
                // that has one is a patch for another file.
                if workload.labels.is_empty() && is_pod_controller(object) {
                    return None;
                }
                workloads.push(workload);
            } else if object.builtin_kind().is_none() && !object.is_cluster_scoped() {
                return None;
            }
        }
        Some(Self {
            services,
            workloads,
        })
    }

    /// The Pods and controllers that no Service of the file selects. The other kinds with a
    /// pod template rarely have a Service.
    fn unselected_workloads(&self) -> Vec<&Labeled<'a>> {
        self.workloads
            .iter()
            .filter(|workload| {
                workload.object.builtin_kind() == Some(BuiltinKind::Pod)
                    || is_pod_controller(workload.object)
            })
            .filter(|workload| {
                !self
                    .services
                    .iter()
                    .any(|service| service.selects(workload))
            })
            .collect()
    }

    /// The workload that `service` was probably written for, with the first label that
    /// differs: the selected one and the one of the pods. `None` when the Service selects a
    /// workload or its pods are likely to come from elsewhere.
    fn mismatch<'m>(
        &self,
        service: &'m Labeled<'a>,
        unselected: &[&'m Labeled<'a>],
    ) -> Option<(&'m Labeled<'a>, &'m PodLabel<'a>, &'m PodLabel<'a>)> {
        if self.workloads.iter().any(|pods| service.selects(pods)) {
            return None;
        }
        let workload = *unselected
            .iter()
            .filter(|workload| {
                workload.namespace == service.namespace && service.is_meant_for(workload)
            })
            .min_by_key(|workload| {
                (
                    service.unmet(workload).count(),
                    service.name() != workload.name(),
                )
            })?;
        let label = service.unmet(workload).next()?;
        Some((workload, label, workload.label(label.key)?))
    }
}

/// The selector of a Service, or `None` when it picks no pods: an empty one, or any on an
/// `ExternalName` Service.
fn selector(object: Object<'_>) -> Option<&Node> {
    if object.builtin_kind() != Some(BuiltinKind::Service) {
        return None;
    }
    let spec = object.node().get("spec")?;
    if spec.get("type").and_then(Node::as_str) == Some("ExternalName") {
        return None;
    }
    spec.get("selector")
        .filter(|selector| !selector.is_kubernetes_null())
        .filter(|selector| selector.as_mapping().is_none() || selector.entries().next().is_some())
}

/// Whether the object keeps a set of pods running from a template.
fn is_pod_controller(object: Object<'_>) -> bool {
    matches!(
        object.builtin_kind(),
        Some(
            BuiltinKind::Deployment
                | BuiltinKind::StatefulSet
                | BuiltinKind::DaemonSet
                | BuiltinKind::ReplicaSet
                | BuiltinKind::ReplicationController
        )
    )
}

/// A Service with its selector, or a workload with the labels of its pods.
struct Labeled<'a> {
    object: Object<'a>,
    namespace: Option<&'a str>,
    labels: Vec<PodLabel<'a>>,
}

struct PodLabel<'a> {
    key: &'a str,
    value: &'a str,
    entry: &'a Entry,
}

impl<'a> Labeled<'a> {
    /// `None` when a label is a template placeholder or a schema problem.
    fn new(object: Object<'a>, labels: Option<&'a Node>) -> Option<Self> {
        let known = |node| string_value(node).filter(|text| !has_placeholder(text));
        let mut known_labels = Vec::new();
        if let Some(labels) = labels.filter(|labels| !labels.is_kubernetes_null()) {
            labels.as_mapping()?;
            for entry in labels.entries() {
                known_labels.push(PodLabel {
                    key: known(&entry.key)?,
                    value: known(&entry.value)?,
                    entry,
                });
            }
        }
        Some(Self {
            object,
            namespace: object
                .namespace()
                .and_then(string_value)
                .filter(|namespace| !namespace.is_empty()),
            labels: known_labels,
        })
    }

    fn name(&self) -> Option<&'a str> {
        self.object.name().and_then(string_value)
    }

    fn label(&self, key: &str) -> Option<&PodLabel<'a>> {
        self.labels.iter().find(|label| label.key == key)
    }

    /// The labels of this selector that the pods of `workload` lack.
    fn unmet(&self, workload: &Self) -> impl Iterator<Item = &PodLabel<'a>> {
        self.labels.iter().filter(|label| {
            workload
                .label(label.key)
                .is_none_or(|other| other.value != label.value)
        })
    }

    /// Whether this selector matches the pods of `workload`. A missing namespace can be any
    /// namespace (`kubectl apply -n` decides), and so can a template placeholder.
    fn selects(&self, workload: &Self) -> bool {
        let may_share_namespace = match (self.namespace, workload.namespace) {
            (Some(a), Some(b)) => a == b || has_placeholder(a) || has_placeholder(b),
            _ => true,
        };
        may_share_namespace && self.unmet(workload).next().is_none()
    }

    /// Whether this Service was probably written for `workload`: only the values of its
    /// selector differ from the pod labels, and it has the name of the workload, selects
    /// that name, or differs by a typo.
    fn is_meant_for(&self, workload: &Self) -> bool {
        let uses_its_keys = self
            .labels
            .iter()
            .all(|label| workload.label(label.key).is_some());
        let has_its_name = workload.name().is_some_and(|name| {
            self.name() == Some(name) || self.unmet(workload).any(|label| label.value == name)
        });
        uses_its_keys
            && (has_its_name
                || self.unmet(workload).all(|label| {
                    workload
                        .label(label.key)
                        .is_some_and(|other| self.is_typo(label.value, other.value))
                }))
    }

    /// Whether the selected `value` is probably a typo of `label`: one character differs, or
    /// two in a longer value. Short values such as `be` and `fe` are too close to tell. A
    /// value that is in the Service's name is not a typo, and neither is one that differs in
    /// digits only, as `api-v1` and `api-v2` can be two workloads.
    fn is_typo(&self, value: &str, label: &str) -> bool {
        let without_digits = |text: &str| text.replace(|c: char| c.is_ascii_digit(), "");
        edit_distance(value, label) <= (value.len() / 3).min(2)
            && without_digits(value) != without_digits(label)
            && self.name().is_none_or(|name| !name.contains(value))
    }
}
