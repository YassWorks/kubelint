//! KL1007 `invalid-resource-quantity`.

use kubelint_diagnostics::Severity;
use kubelint_k8s::{BuiltinKind, Object, Quantity, QuantityError};
use kubelint_yaml::{Node, NodeKind, ResolvedScalar};

use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports a resource quantity that the API server rejects: one it cannot parse, such
/// as `512mb` or `0.5cores`, or a negative one where the server wants zero or more.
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
    summary: "A resource quantity that Kubernetes cannot parse, or a negative one.",
    explanation: include_str!("invalid_resource_quantity.md"),
};

/// The `LimitRange` item fields that hold resource lists.
const LIMIT_RANGE_FIELDS: [&str; 5] = [
    "max",
    "min",
    "default",
    "defaultRequest",
    "maxLimitRequestRatio",
];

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
    /// Whether the server rejects a negative value here.
    pub(super) non_negative: bool,
}

/// Which values of a resource list the server wants to be zero or more.
#[derive(Clone, Copy)]
enum Sign {
    Any,
    NonNegative,
    /// Only `storage`, in the `requests` of a claim.
    StorageRequest,
}

/// The quantities this rule checks.
pub(super) fn quantity_values(object: Object<'_>) -> Vec<QuantityValue<'_>> {
    let kind = object.builtin_kind();
    let mut lists: Vec<(&Node, Sign)> = Vec::new();
    let mut single: Vec<QuantityValue<'_>> = Vec::new();
    if let Some(pod) = object.pod_spec() {
        for container in pod.containers() {
            push_requirements(
                &mut lists,
                container.resources(),
                Sign::NonNegative,
                Sign::NonNegative,
            );
        }
        push_requirements(
            &mut lists,
            pod.node().get("resources"),
            Sign::NonNegative,
            Sign::NonNegative,
        );
        lists.extend(
            pod.node()
                .get("overhead")
                .map(|list| (list, Sign::NonNegative)),
        );
        for volume in pod.volumes() {
            if let Some(size) = volume.get_path(&["emptyDir", "sizeLimit"]) {
                single.push(QuantityValue {
                    value: size,
                    resource: "sizeLimit",
                    non_negative: true,
                });
            }
        }
        if kind == Some(BuiltinKind::StatefulSet) {
            let templates = object.node().get_path(&["spec", "volumeClaimTemplates"]);
            for template in templates.into_iter().flat_map(Node::items) {
                push_requirements(
                    &mut lists,
                    template.get_path(&["spec", "resources"]),
                    Sign::StorageRequest,
                    Sign::Any,
                );
            }
        }
    } else {
        match kind {
            Some(BuiltinKind::PersistentVolumeClaim) => {
                push_requirements(
                    &mut lists,
                    object.node().get_path(&["spec", "resources"]),
                    Sign::StorageRequest,
                    Sign::Any,
                );
            }
            Some(BuiltinKind::ResourceQuota) => {
                lists.extend(
                    object
                        .node()
                        .get_path(&["spec", "hard"])
                        .map(|list| (list, Sign::NonNegative)),
                );
            }
            Some(BuiltinKind::LimitRange) => {
                let limits = object.node().get_path(&["spec", "limits"]);
                for item in limits.into_iter().flat_map(Node::items) {
                    lists.extend(
                        LIMIT_RANGE_FIELDS
                            .iter()
                            .filter_map(|field| item.get(field))
                            .map(|list| (list, Sign::Any)),
                    );
                }
            }
            _ => {}
        }
    }
    for (list, sign) in lists {
        for entry in list.entries() {
            if let Some(resource) = entry.key.as_str() {
                let non_negative = match sign {
                    Sign::Any => false,
                    Sign::NonNegative => true,
                    Sign::StorageRequest => resource == "storage",
                };
                single.push(QuantityValue {
                    value: &entry.value,
                    resource,
                    non_negative,
                });
            }
        }
    }
    single
}

/// Adds the `requests` and `limits` lists of a `resources` block.
fn push_requirements<'a>(
    lists: &mut Vec<(&'a Node, Sign)>,
    resources: Option<&'a Node>,
    requests: Sign,
    limits: Sign,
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
    let (negative, problem) = match scalar.resolve_kubernetes() {
        ResolvedScalar::Null | ResolvedScalar::Uint(_) => (false, None),
        ResolvedScalar::Int(number) => (number < 0, None),
        ResolvedScalar::Float(number) if number.is_finite() => (number < 0.0, None),
        ResolvedScalar::Float(_) => (false, Some(("it is not a finite number".to_owned(), None))),
        ResolvedScalar::Bool(_) => (false, Some(("YAML reads it as a boolean".to_owned(), None))),
        ResolvedScalar::String => match Quantity::parse(trimmed) {
            Ok(parsed) => (parsed.is_negative(), None),
            Err(error) => {
                let help = match error {
                    QuantityError::InvalidSuffix(suffix) => {
                        suggest_suffix(&trimmed[..trimmed.len() - suffix.len()], suffix)
                    }
                    QuantityError::Empty | QuantityError::InvalidNumber => None,
                };
                (false, Some((error.to_string(), help)))
            }
        },
    };
    let diagnostic = if let Some((reason, help)) = problem {
        cx.diagnostic(
            quantity.value.range,
            invalid(text, quantity.resource, &reason),
        )
        .with_help(help.as_deref().unwrap_or(GENERIC_HELP))
    } else if negative && quantity.non_negative {
        let message = format!(
            "negative quantity `{trimmed}` for `{}`: an amount cannot be below zero",
            quantity.resource
        );
        cx.diagnostic(quantity.value.range, message)
            .with_help("remove the minus sign")
    } else {
        return;
    };
    cx.report(diagnostic);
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
