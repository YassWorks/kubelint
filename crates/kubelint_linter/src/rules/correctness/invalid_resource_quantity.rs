//! KL1007 `invalid-resource-quantity`.

use std::cmp::Ordering;

use kubelint_diagnostics::Severity;
use kubelint_k8s::{BuiltinKind, Object, Quantity, QuantityError};
use kubelint_yaml::{Node, NodeKind, ResolvedScalar, Scalar};

use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports a resource quantity that the API server rejects: one it cannot parse, such
/// as `512mb` or `0.5cores`, a negative one where the server wants zero or more, or a
/// zero `storage` request of a claim, which the server wants above zero, or a
/// `LimitRange` `maxLimitRequestRatio` below 1.
///
/// Checked places: container and pod-level `resources.requests`/`limits`, pod
/// `overhead`, `emptyDir.sizeLimit`, `PersistentVolumeClaim` resources (also in a
/// StatefulSet's `volumeClaimTemplates`), `ResourceQuota` `spec.hard` and `LimitRange`
/// limits. YAML numbers (`cpu: 0.5`, `memory: 1e9`) are valid quantities, and so is
/// null (Kubernetes reads it as zero). Mappings and sequences are schema problems and
/// are left to schema validation. The server takes a negative value on its own in a
/// `LimitRange`'s `max`, `min`, `default` and `defaultRequest`, in a claim's `limits` and in
/// a claim's requests other than `storage`.
pub struct InvalidResourceQuantity;

static META: RuleMeta = RuleMeta {
    code: "KL1007",
    name: "invalid-resource-quantity",
    category: Category::Correctness,
    default_severity: Severity::Error,
    default_enabled: true,
    fix: None,
    summary: "A resource quantity that Kubernetes cannot parse, a negative one, a claim for zero storage, or a limit range ratio below 1.",
    explanation: include_str!("invalid_resource_quantity.md"),
};

/// The `LimitRange` item fields that hold resource lists, other than
/// `maxLimitRequestRatio`.
const LIMIT_RANGE_FIELDS: [&str; 4] = ["max", "min", "default", "defaultRequest"];

impl Rule for InvalidResourceQuantity {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        for quantity in quantity_values(cx.object()) {
            check_value(cx, quantity);
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct QuantityValue<'a> {
    pub(super) value: &'a Node,
    pub(super) resource: &'a str,
    pub(super) bound: Bound,
}

/// The values the server accepts for a quantity.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Bound {
    Any,
    NonNegative,
    /// Above zero. Only a claim's `storage` request: its other requests take any value.
    Positive,
    /// 1 or more: a `LimitRange` `maxLimitRequestRatio`.
    AtLeastOne,
}

/// The quantities this rule checks.
pub(super) fn quantity_values(object: Object<'_>) -> Vec<QuantityValue<'_>> {
    let kind = object.builtin_kind();
    let mut lists: Vec<(&Node, Bound)> = Vec::new();
    let mut single: Vec<QuantityValue<'_>> = Vec::new();
    if let Some(pod) = object.pod_spec() {
        for container in pod.containers() {
            push_requirements(
                &mut lists,
                container.resources(),
                Bound::NonNegative,
                Bound::NonNegative,
            );
        }
        push_requirements(
            &mut lists,
            pod.node().get("resources"),
            Bound::NonNegative,
            Bound::NonNegative,
        );
        lists.extend(
            pod.node()
                .get("overhead")
                .map(|list| (list, Bound::NonNegative)),
        );
        for volume in pod.volumes() {
            if let Some(size) = volume.get_path(&["emptyDir", "sizeLimit"]) {
                single.push(QuantityValue {
                    value: size,
                    resource: "sizeLimit",
                    bound: Bound::NonNegative,
                });
            }
        }
        if kind == Some(BuiltinKind::StatefulSet) {
            let templates = object.node().get_path(&["spec", "volumeClaimTemplates"]);
            for template in templates.into_iter().flat_map(Node::items) {
                push_requirements(
                    &mut lists,
                    template.get_path(&["spec", "resources"]),
                    Bound::Positive,
                    Bound::Any,
                );
            }
        }
    } else {
        match kind {
            Some(BuiltinKind::PersistentVolumeClaim) => {
                push_requirements(
                    &mut lists,
                    object.node().get_path(&["spec", "resources"]),
                    Bound::Positive,
                    Bound::Any,
                );
            }
            Some(BuiltinKind::ResourceQuota) => {
                lists.extend(
                    object
                        .node()
                        .get_path(&["spec", "hard"])
                        .map(|list| (list, Bound::NonNegative)),
                );
            }
            Some(BuiltinKind::LimitRange) => {
                let limits = object.node().get_path(&["spec", "limits"]);
                for item in limits.into_iter().flat_map(Node::items) {
                    lists.extend(
                        LIMIT_RANGE_FIELDS
                            .iter()
                            .filter_map(|field| item.get(field))
                            .map(|list| (list, Bound::Any)),
                    );
                    lists.extend(
                        item.get("maxLimitRequestRatio")
                            .map(|list| (list, Bound::AtLeastOne)),
                    );
                }
            }
            _ => {}
        }
    }
    for (list, bound) in lists {
        for entry in list.entries() {
            if let Some(resource) = entry.key.as_str() {
                let bound = match bound {
                    Bound::Positive if resource != "storage" => Bound::Any,
                    bound => bound,
                };
                single.push(QuantityValue {
                    value: &entry.value,
                    resource,
                    bound,
                });
            }
        }
    }
    single
}

/// Adds the `requests` and `limits` lists of a `resources` block.
fn push_requirements<'a>(
    lists: &mut Vec<(&'a Node, Bound)>,
    resources: Option<&'a Node>,
    requests: Bound,
    limits: Bound,
) {
    let Some(resources) = resources else {
        return;
    };
    lists.extend(resources.get("requests").map(|list| (list, requests)));
    lists.extend(resources.get("limits").map(|list| (list, limits)));
}

fn check_value(cx: &mut ObjectContext<'_>, quantity: QuantityValue<'_>) {
    let NodeKind::Scalar(scalar) = &quantity.value.kind else {
        return;
    };
    let text = scalar.value.as_str();
    // Kubernetes trims surrounding whitespace before parsing (`Quantity.UnmarshalJSON`).
    let trimmed = text.trim();
    let sign = match scalar.resolve_kubernetes() {
        // A null entry is dropped, and a missing `storage` is a check this rule does not make.
        ResolvedScalar::Null => Ok(Ordering::Greater),
        ResolvedScalar::Uint(number) => Ok(number.cmp(&0)),
        ResolvedScalar::Int(number) => Ok(number.cmp(&0)),
        ResolvedScalar::Float(number) if number.is_finite() => {
            Ok(number.partial_cmp(&0.0).unwrap_or(Ordering::Equal))
        }
        ResolvedScalar::Float(_) => Err(("it is not a finite number".to_owned(), None)),
        ResolvedScalar::Bool(_) => Err(("YAML reads it as a boolean".to_owned(), None)),
        ResolvedScalar::String => match Quantity::parse(trimmed) {
            Ok(parsed) => Ok(parsed.sign()),
            Err(error) => {
                let help = match error {
                    QuantityError::InvalidSuffix(suffix) => {
                        suggest_suffix(&trimmed[..trimmed.len() - suffix.len()], suffix)
                    }
                    QuantityError::Empty | QuantityError::InvalidNumber => None,
                };
                Err((error.to_string(), help))
            }
        },
    };
    let diagnostic = match sign {
        Err((reason, help)) => cx
            .diagnostic(
                quantity.value.range,
                invalid(text, quantity.resource, &reason),
            )
            .with_help(help.as_deref().unwrap_or(GENERIC_HELP)),
        Ok(_) if quantity.bound == Bound::AtLeastOne && below_one(scalar) => {
            let message = format!(
                "ratio `{trimmed}` for `{}` is below 1: a limit is never below its request",
                quantity.resource
            );
            cx.diagnostic(quantity.value.range, message)
                .with_help("set a ratio of 1 or more, such as `2`, or remove it")
        }
        Ok(Ordering::Less) if matches!(quantity.bound, Bound::NonNegative | Bound::Positive) => {
            let message = format!(
                "negative quantity `{trimmed}` for `{}`: an amount cannot be below zero",
                quantity.resource
            );
            cx.diagnostic(quantity.value.range, message)
                .with_help("remove the minus sign")
        }
        Ok(Ordering::Equal) if quantity.bound == Bound::Positive => {
            let message = format!(
                "zero quantity `{trimmed}` for `{}`: a claim must request some storage",
                quantity.resource
            );
            cx.diagnostic(quantity.value.range, message)
                .with_help("request the size the volume needs, such as `1Gi`")
        }
        Ok(_) => return,
    };
    cx.report(diagnostic);
}

/// Whether the server reads `scalar`, a valid quantity, as less than 1. It rounds a
/// value finer than a nano up, so `0.9999999999` is 1.
fn below_one(scalar: &Scalar) -> bool {
    let text = match scalar.resolve_kubernetes() {
        ResolvedScalar::Int(number) => return number < 1,
        // kubectl sends a YAML float as the value YAML reads, not as its text.
        ResolvedScalar::Float(number) => number.to_string(),
        ResolvedScalar::String => scalar.value.trim().to_owned(),
        _ => return false,
    };
    Quantity::parse(&text).is_ok_and(|quantity| {
        quantity
            .as_nanos()
            .map_or(quantity.is_negative(), |nanos| nanos < 1_000_000_000)
    })
}

/// The diagnostic message: `invalid quantity `512mb` for `memory`: <reason>`.
fn invalid(text: &str, resource: &str, reason: &str) -> String {
    if text.trim().is_empty() {
        format!("invalid quantity for `{resource}`: {reason}")
    } else {
        format!("invalid quantity `{text}` for `{resource}`: {reason}")
    }
}

const GENERIC_HELP: &str = "write a number with an optional suffix, such as `500m`, `256Mi` or `1G` \
     (`kubelint rule KL1007` lists the suffixes)";

/// A help text for a number followed by a suffix from another tool, such as `mb`,
/// `GiB`, `K` or `cores`. `None` when the suffix is not a recognized mistake.
fn suggest_suffix(number: &str, suffix: &str) -> Option<String> {
    // `20 Gi`, `1 CPU`: no whitespace is allowed between the number and the suffix.
    let unspaced = suffix.trim_start();
    if unspaced.len() < suffix.len() {
        let joined = format!("{number}{unspaced}");
        if Quantity::parse(&joined).is_ok() {
            return Some(format!("remove the space: write `{joined}`"));
        }
        return suggest_suffix(number, unspaced);
    }
    let lower = suffix.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "core" | "cores" | "cpu" | "cpus" | "vcpu" | "vcpus"
    ) {
        return Some(format!(
            "CPU is counted in cores without a unit: write `{number}`{}",
            millis(number).map_or_else(String::new, |m| format!(" or `{m}m`"))
        ));
    }
    if matches!(
        lower.as_str(),
        "mcore" | "mcores" | "millicore" | "millicores" | "mcpu"
    ) {
        return Some(format!(
            "millicores are written with `m`: write `{number}m`"
        ));
    }
    if matches!(lower.as_str(), "b" | "byte" | "bytes") {
        return Some(format!("bytes need no unit: write `{number}`"));
    }
    // `mb`, `MB`, `Mib`, `MiB`, `gi`, `K`: a size unit in the wrong spelling.
    let unit = lower.strip_suffix('b').unwrap_or(&lower);
    let (letter, binary_only) = match unit.strip_suffix('i') {
        Some(letter) => (letter, true),
        None => (unit, false),
    };
    let decimal = match letter {
        "k" => "k",
        "m" => "M",
        "g" => "G",
        "t" => "T",
        "p" => "P",
        "e" => "E",
        _ => return None,
    };
    let binary = format!("{}i", decimal.to_ascii_uppercase());
    Some(if binary_only {
        format!("suffixes are case-sensitive: write `{number}{binary}`")
    } else {
        format!("write `{number}{binary}` (powers of 1024) or `{number}{decimal}` (powers of 1000)")
    })
}

/// `number` in thousandths, when that is a whole number: `0.5` is `500`.
fn millis(number: &str) -> Option<String> {
    let (integer, fraction) = number.split_once('.').unwrap_or((number, ""));
    if fraction.len() > 3 || integer.starts_with(['+', '-']) {
        return None;
    }
    let digits = format!("{integer}{fraction:0<3}");
    let trimmed = digits.trim_start_matches('0');
    Some(if trimmed.is_empty() { "0" } else { trimmed }.to_owned())
}

#[cfg(test)]
mod tests;
