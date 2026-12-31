//! KL1010 `invalid-label`.

use kubelint_diagnostics::{Applicability, Severity};
use kubelint_k8s::{
    BuiltinKind, MAX_LABEL_LENGTH, Object, PodSpec, ValidationErrorKind, is_qualified_name,
    is_valid_label_value,
};
use kubelint_yaml::{Entry, Node, NodeKind, ResolvedScalar};

use super::invalid_object_name::subdomain_suggestion;
use super::{has_placeholder, quote_advice, quote_fix, shown};
use crate::rules::string_value;
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports a label key or value that breaks Kubernetes' label syntax, and a label value
/// that YAML reads as a number or boolean.
///
/// Checked maps: the object's `metadata.labels`, the pod template's (and a CronJob's
/// job template's) `metadata.labels`, a workload's `spec.selector.matchLabels` (a
/// ReplicationController's plain `spec.selector`), a Service's `spec.selector`, a pod's
/// `nodeSelector` and the `matchLabels` of its topology spread constraints, and of the
/// selectors of a PodDisruptionBudget, PersistentVolumeClaim and NetworkPolicy (its
/// `podSelector` and each peer's `podSelector` and `namespaceSelector`), and the
/// `labelSelector` and `namespaceSelector` of each pod affinity and anti-affinity term.
/// The keys and string values of the `matchExpressions` of the same selectors are checked
/// too, and the keys of the node selector terms of a pod's `nodeAffinity` with the values
/// of its required terms. So are the keys in a pod affinity term's `topologyKey`, and in
/// the `matchLabelKeys` and `mismatchLabelKeys` of the terms and topology spread
/// constraints that have a `labelSelector`. A null value is read as an empty string,
/// which is valid as a label value.
pub struct InvalidLabel;

static META: RuleMeta = RuleMeta {
    code: "KL1010",
    name: "invalid-label",
    category: Category::Correctness,
    default_severity: Severity::Error,
    default_enabled: true,
    fix: Some(Applicability::Safe),
    summary: "A label key or value that breaks Kubernetes' label syntax.",
    explanation: include_str!("invalid_label.md"),
};

impl Rule for InvalidLabel {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let object = cx.object();
        let selectors = label_selectors(object);
        for (map, what) in maps(object, &selectors) {
            for entry in map.entries() {
                check_entry(cx, entry, what);
            }
        }
        for selector in selectors {
            check_expressions(cx, selector, "selector expression", true);
        }
        for (term, required) in node_selector_terms(object) {
            check_expressions(cx, term, "node selector expression", required);
        }
        for (node, what, example) in key_fields(object) {
            if let Some(key) = key_text(node) {
                check_key(cx, node, key, what, example);
            }
        }
    }
}

/// The label maps of `object`, each with how messages call it.
pub(super) fn label_maps(object: Object<'_>) -> Vec<(&Node, &'static str)> {
    maps(object, &label_selectors(object))
}

/// The label maps of `object`, with the `matchLabels` of its label `selectors`.
fn maps<'a>(object: Object<'a>, selectors: &[&'a Node]) -> Vec<(&'a Node, &'static str)> {
    let mut maps: Vec<(&Node, &'static str)> = Vec::new();
    maps.extend(object.labels().map(|labels| (labels, "label")));
    let spec = object.node().get("spec");
    let pod = object.pod_spec().map(PodSpec::node);
    match (workload_kind(object), spec) {
        (Some(BuiltinKind::PodTemplate), _) => {
            let labels = object.node().get_path(&["template", "metadata", "labels"]);
            maps.extend(labels.map(|labels| (labels, "label")));
        }
        (Some(kind), Some(spec)) => {
            let templates: &[&[&str]] = match kind {
                BuiltinKind::CronJob => &[
                    &["jobTemplate", "metadata", "labels"],
                    &["jobTemplate", "spec", "template", "metadata", "labels"],
                ],
                BuiltinKind::Pod => &[],
                _ => &[&["template", "metadata", "labels"]],
            };
            for path in templates {
                maps.extend(spec.get_path(path).map(|labels| (labels, "label")));
            }
            if kind == BuiltinKind::ReplicationController {
                maps.extend(
                    spec.get("selector")
                        .map(|labels| (labels, "selector label")),
                );
            }
        }
        (None, Some(spec)) if object.builtin_kind() == Some(BuiltinKind::Service) => {
            maps.extend(
                spec.get("selector")
                    .map(|labels| (labels, "selector label")),
            );
        }
        _ => {}
    }
    maps.extend(
        pod.and_then(|pod| pod.get("nodeSelector"))
            .map(|labels| (labels, "node selector")),
    );
    maps.extend(
        selectors
            .iter()
            .filter_map(|selector| selector.get("matchLabels"))
            .map(|labels| (labels, "selector label")),
    );
    distinct(maps.into_iter(), |(map, what)| (map.range, *what))
}

/// The kind of an object with a pod spec, which `pod_spec` has checked the API group of.
fn workload_kind(object: Object<'_>) -> Option<BuiltinKind> {
    object
        .pod_spec()
        .and(object.kind())
        .and_then(Node::as_str)
        .and_then(BuiltinKind::parse)
}

/// The label selectors of `object` (`LabelSelector` in the Kubernetes API), which have
/// `matchLabels` and `matchExpressions`.
fn label_selectors(object: Object<'_>) -> Vec<&Node> {
    let spec = object.node().get("spec");
    let mut selectors: Vec<Option<&Node>> = Vec::new();
    if let Some(kind) = workload_kind(object)
        && let Some(pod) = object.pod_spec().map(PodSpec::node)
    {
        if !matches!(
            kind,
            BuiltinKind::Pod | BuiltinKind::PodTemplate | BuiltinKind::ReplicationController
        ) {
            selectors.push(spec.and_then(|spec| spec.get("selector")));
        }
        selectors
            .extend(items(pod, "topologySpreadConstraints").map(|item| item.get("labelSelector")));
        selectors.extend(items(pod, "volumes").map(|volume| {
            volume.get_path(&["ephemeral", "volumeClaimTemplate", "spec", "selector"])
        }));
        selectors.extend(
            pod_affinity_terms(pod)
                .flat_map(|term| [term.get("labelSelector"), term.get("namespaceSelector")]),
        );
    }
    if let Some(spec) = spec {
        match object.builtin_kind() {
            Some(BuiltinKind::PodDisruptionBudget | BuiltinKind::PersistentVolumeClaim) => {
                selectors.push(spec.get("selector"));
            }
            Some(BuiltinKind::StatefulSet) => {
                selectors.extend(
                    items(spec, "volumeClaimTemplates")
                        .map(|claim| claim.get_path(&["spec", "selector"])),
                );
            }
            Some(BuiltinKind::NetworkPolicy) => {
                let peers_of = |rules: &str, peers: &'static str| {
                    items(spec, rules)
                        .flat_map(move |rule| items(rule, peers))
                        .flat_map(|peer| [peer.get("podSelector"), peer.get("namespaceSelector")])
                };
                selectors.push(spec.get("podSelector"));
                selectors.extend(peers_of("ingress", "from").chain(peers_of("egress", "to")));
            }
            _ => {}
        }
    }
    distinct(selectors.into_iter().flatten(), |node| node.range)
}

/// The items of `nodes` whose key was not seen before: an alias or a merge key repeats
/// the anchored node with its range, which would report the same text twice.
fn distinct<T, K: PartialEq>(nodes: impl Iterator<Item = T>, key: impl Fn(&T) -> K) -> Vec<T> {
    let mut seen = Vec::new();
    nodes
        .filter(|node| {
            let key = key(node);
            let new = !seen.contains(&key);
            if new {
                seen.push(key);
            }
            new
        })
        .collect()
}

/// The terms of a pod's `podAffinity` and `podAntiAffinity`, required and preferred.
fn pod_affinity_terms(pod: &Node) -> impl Iterator<Item = &Node> {
    ["podAffinity", "podAntiAffinity"]
        .into_iter()
        .filter_map(|kind| pod.get_path(&["affinity", kind]))
        .flat_map(|affinity| {
            let preferred = items(affinity, "preferredDuringSchedulingIgnoredDuringExecution")
                .filter_map(|weighted| weighted.get("podAffinityTerm"));
            items(affinity, "requiredDuringSchedulingIgnoredDuringExecution").chain(preferred)
        })
}

/// The fields of a pod spec that hold a label key, each with how messages call it and an
/// example key for the help: the `topologyKey` of each pod affinity term, and the
/// `matchLabelKeys` and `mismatchLabelKeys` of the terms and topology spread constraints
/// that have a `labelSelector`. Without one, the server forbids the lists and does not
/// check them.
fn key_fields(object: Object<'_>) -> Vec<(&Node, &'static str, &'static str)> {
    let Some(pod) = object.pod_spec().map(PodSpec::node) else {
        return Vec::new();
    };
    let has_selector = |node: &Node| {
        node.get("labelSelector")
            .is_some_and(|selector| !selector.is_kubernetes_null())
    };
    let mut fields: Vec<(&Node, &'static str, &'static str)> = Vec::new();
    for term in pod_affinity_terms(pod) {
        fields.extend(
            term.get("topologyKey")
                .map(|key| (key, "topology", "topology.kubernetes.io/zone")),
        );
        if has_selector(term) {
            fields
                .extend(items(term, "matchLabelKeys").map(|key| (key, "match label", EXAMPLE_KEY)));
            fields.extend(
                items(term, "mismatchLabelKeys").map(|key| (key, "mismatch label", EXAMPLE_KEY)),
            );
        }
    }
    for constraint in
        items(pod, "topologySpreadConstraints").filter(|constraint| has_selector(constraint))
    {
        fields.extend(
            items(constraint, "matchLabelKeys").map(|key| (key, "match label", EXAMPLE_KEY)),
        );
    }
    distinct(fields.into_iter(), |(node, _, _)| node.range)
}

/// The node selector terms of a pod's `nodeAffinity`, which have `matchExpressions` but
/// no `matchLabels`, each with whether it is required: the server checks the values of
/// required terms only.
fn node_selector_terms(object: Object<'_>) -> Vec<(&Node, bool)> {
    let Some(affinity) = object
        .pod_spec()
        .and_then(|pod| pod.node().get_path(&["affinity", "nodeAffinity"]))
    else {
        return Vec::new();
    };
    let required = affinity
        .get("requiredDuringSchedulingIgnoredDuringExecution")
        .into_iter()
        .flat_map(|selector| items(selector, "nodeSelectorTerms"))
        .map(|term| (term, true));
    let preferred = items(affinity, "preferredDuringSchedulingIgnoredDuringExecution")
        .filter_map(|weighted| weighted.get("preference"))
        .map(|term| (term, false));
    distinct(required.chain(preferred), |(term, _)| term.range)
}

/// The items of the list at `key` of `node`.
fn items<'a>(node: &'a Node, key: &str) -> impl Iterator<Item = &'a Node> + use<'a> {
    node.get(key).into_iter().flat_map(Node::items)
}

/// Checks the string keys and values of each `matchExpressions` requirement.
fn check_expressions(cx: &mut ObjectContext<'_>, selector: &Node, what: &str, values: bool) {
    for requirement in items(selector, "matchExpressions") {
        let Some((key_node, key)) = requirement
            .get("key")
            .and_then(|node| Some((node, key_text(node)?)))
        else {
            continue;
        };
        check_key(cx, key_node, key, what, EXAMPLE_KEY);
        if !values {
            continue;
        }
        for value in items(requirement, "values") {
            if let Some(text) = string_value(value) {
                check_value(cx, value, key, text, what);
            }
        }
    }
}

fn check_entry(cx: &mut ObjectContext<'_>, entry: &Entry, what: &str) {
    // A key that is not a string is a schema problem.
    let Some(key) = entry.key_str() else {
        return;
    };
    check_key(cx, &entry.key, key, what, EXAMPLE_KEY);
    let NodeKind::Scalar(scalar) = &entry.value.kind else {
        return;
    };
    let type_name = match scalar.resolve_kubernetes() {
        ResolvedScalar::Null => return,
        ResolvedScalar::String => None,
        ResolvedScalar::Bool(_) => Some("a boolean"),
        ResolvedScalar::Int(_) | ResolvedScalar::Uint(_) | ResolvedScalar::Float(_) => {
            Some("a number")
        }
    };
    let value = scalar.value.as_str();
    let Some(type_name) = type_name else {
        check_value(cx, &entry.value, key, value, what);
        return;
    };
    let message = format!(
        "{what} `{}` has a value that YAML reads as {type_name}, not a string",
        shown(key)
    );
    let mut diagnostic = cx
        .diagnostic(entry.value.range, message)
        .with_help(format!("{}: `{key}: \"{value}\"`", quote_advice(scalar)));
    if let Some(fix) = quote_fix(cx.file().text(), &entry.value) {
        diagnostic = diagnostic.with_fix(fix);
    }
    cx.report(diagnostic);
}

/// The text of a node that holds a label key. The API server reads a null key as an
/// empty one. A number or boolean is a schema problem.
fn key_text(node: &Node) -> Option<&str> {
    if node.is_kubernetes_null() {
        Some("")
    } else {
        string_value(node)
    }
}

const EXAMPLE_KEY: &str = "app.kubernetes.io/name";

fn check_key(cx: &mut ObjectContext<'_>, node: &Node, key: &str, what: &str, example: &str) {
    if !has_placeholder(key)
        && let Err(error) = is_qualified_name(key)
    {
        let message = format!("{what} key `{}` is invalid: {error}", shown(key));
        // Only a wrong character has one obvious fix. A key that is too long or has two
        // slashes needs the author to choose what to drop.
        let suggested = match error.kind {
            ValidationErrorKind::Format(_) => key_suggestion(key),
            _ => None,
        };
        let help = format!(
            "write the key as an optional lowercase DNS prefix and `/`, then up to \
             {MAX_LABEL_LENGTH} letters, digits, `-`, `_` and `.`, for example `{}`",
            suggested.as_deref().unwrap_or(example)
        );
        cx.report(cx.diagnostic(node.range, message).with_help(help));
    }
}

fn check_value(cx: &mut ObjectContext<'_>, node: &Node, key: &str, value: &str, what: &str) {
    if !has_placeholder(value)
        && let Err(error) = is_valid_label_value(value)
    {
        let message = format!(
            "{what} value `{}` of `{}` is invalid: {error}",
            shown(value),
            shown(key)
        );
        let help = match suggestion(value) {
            _ if value.len() > MAX_LABEL_LENGTH => format!(
                "shorten the value to at most {MAX_LABEL_LENGTH} characters, or move it to \
                 an annotation"
            ),
            Some(fixed) => format!(
                "use letters, digits, `-`, `_` and `.`, for example `{fixed}`; free text \
                 belongs in an annotation"
            ),
            None => "use letters, digits, `-`, `_` and `.`; free text belongs in an \
                     annotation"
                .to_owned(),
        };
        cx.report(cx.diagnostic(node.range, message).with_help(help));
    }
}

/// A valid label key close to `key`: the prefix fixed like a DNS subdomain object name
/// (lowercased, at most 253 characters) and the name part like a label value (at most
/// 63). `None` when either part has nothing usable left or is not ASCII.
pub(super) fn key_suggestion(key: &str) -> Option<String> {
    match key.split_once('/') {
        Some((prefix, name)) => Some(format!(
            "{}/{}",
            subdomain_suggestion(prefix)?,
            suggestion(name)?
        )),
        None => suggestion(key),
    }
}

/// A valid label value close to `value`: runs of other characters become one `-`, the
/// ends are trimmed and it is shortened to 63 characters. `None` for non-ASCII values
/// and when nothing usable is left.
fn suggestion(value: &str) -> Option<String> {
    if !value.is_ascii() {
        return None;
    }
    let allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    let mut out = String::new();
    for c in value.chars() {
        if allowed(c) {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let not_alnum = |c: char| !c.is_ascii_alphanumeric();
    let trimmed = out.trim_matches(not_alnum);
    let shortened = trimmed
        .get(..MAX_LABEL_LENGTH.min(trimmed.len()))?
        .trim_end_matches(not_alnum);
    (!shortened.is_empty() && is_valid_label_value(shortened).is_ok()).then(|| shortened.to_owned())
}

#[cfg(test)]
mod tests;
