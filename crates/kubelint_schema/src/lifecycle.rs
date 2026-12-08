use std::collections::HashSet;

use kubelint_k8s::{GroupVersion, GroupVersionKind};

use crate::{DefinitionId, KubernetesVersion, Schema, Shape, VERSIONS};

/// An `apiVersion` that the API server no longer serves for a kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Removal {
    /// The minor version of the first Kubernetes release that does not serve it.
    pub removed_in: u32,
    /// The `apiVersion` that serves the kind instead, `None` when the kind itself is gone.
    pub replacement: Option<GroupVersion<'static>>,
    /// Whether the replacement renamed, moved or changed the defaults of fields, which the
    /// deprecation guide lists as notable changes. For an alpha or beta version removed
    /// inside the window, whether the replacement lacks a field, gives one another type or
    /// requires one that the removed version did not.
    pub fields_changed: bool,
}

struct Row {
    api_version: &'static str,
    kinds: &'static [&'static str],
    removal: RemovalRow,
}

struct RemovalRow {
    removed_in: u32,
    replacement: Option<&'static str>,
    fields_changed: bool,
}

/// Defines `REMOVED` from `"apiVersion": Kind | Kind in <minor> => "replacement" <changed
/// or same>,` rows, with no replacement after `=>` for a kind that is gone.
macro_rules! removed {
    (@replacement) => { None };
    (@replacement $replacement:literal) => { Some($replacement) };
    (@changed) => { false };
    (@changed same) => { false };
    (@changed changed) => { true };
    ($($api_version:literal: $($kind:ident)|+ in $minor:literal
        => $($replacement:literal $fields:ident)?,)+) => {
        const REMOVED: &[Row] = &[$(Row {
            api_version: $api_version,
            kinds: &[$(stringify!($kind)),+],
            removal: RemovalRow {
                removed_in: $minor,
                replacement: removed!(@replacement $($replacement)?),
                fields_changed: removed!(@changed $($fields)?),
            },
        },)+];
    };
}

// The removals of the Kubernetes deprecation guide:
// https://kubernetes.io/docs/reference/using-api/deprecation-guide/
removed! {
    "admissionregistration.k8s.io/v1beta1": MutatingWebhookConfiguration
        | ValidatingWebhookConfiguration in 22 => "admissionregistration.k8s.io/v1" changed,
    "apiextensions.k8s.io/v1beta1": CustomResourceDefinition in 22
        => "apiextensions.k8s.io/v1" changed,
    "apiregistration.k8s.io/v1beta1": APIService in 22 => "apiregistration.k8s.io/v1" same,
    "apps/v1beta1": Deployment | ReplicaSet | StatefulSet in 16 => "apps/v1" changed,
    "apps/v1beta2": DaemonSet | Deployment | ReplicaSet | StatefulSet in 16
        => "apps/v1" changed,
    "authentication.k8s.io/v1beta1": TokenReview in 22 => "authentication.k8s.io/v1" same,
    "authorization.k8s.io/v1beta1": LocalSubjectAccessReview | SelfSubjectAccessReview
        | SelfSubjectRulesReview | SubjectAccessReview in 22
        => "authorization.k8s.io/v1" changed,
    "autoscaling/v2beta1": HorizontalPodAutoscaler in 25 => "autoscaling/v2" changed,
    "autoscaling/v2beta2": HorizontalPodAutoscaler in 26 => "autoscaling/v2" changed,
    "batch/v1beta1": CronJob in 25 => "batch/v1" same,
    "certificates.k8s.io/v1beta1": CertificateSigningRequest in 22
        => "certificates.k8s.io/v1" changed,
    "coordination.k8s.io/v1beta1": Lease in 22 => "coordination.k8s.io/v1" same,
    "discovery.k8s.io/v1beta1": EndpointSlice in 25 => "discovery.k8s.io/v1" changed,
    "events.k8s.io/v1beta1": Event in 25 => "events.k8s.io/v1" changed,
    "extensions/v1beta1": DaemonSet | Deployment | ReplicaSet in 16 => "apps/v1" changed,
    "extensions/v1beta1": Ingress in 22 => "networking.k8s.io/v1" changed,
    "extensions/v1beta1": NetworkPolicy in 16 => "networking.k8s.io/v1" same,
    "extensions/v1beta1": PodSecurityPolicy in 16 =>,
    "flowcontrol.apiserver.k8s.io/v1beta1": FlowSchema | PriorityLevelConfiguration in 26
        => "flowcontrol.apiserver.k8s.io/v1" changed,
    "flowcontrol.apiserver.k8s.io/v1beta2": FlowSchema | PriorityLevelConfiguration in 29
        => "flowcontrol.apiserver.k8s.io/v1" changed,
    "flowcontrol.apiserver.k8s.io/v1beta3": FlowSchema | PriorityLevelConfiguration in 32
        => "flowcontrol.apiserver.k8s.io/v1" changed,
    "networking.k8s.io/v1beta1": Ingress in 22 => "networking.k8s.io/v1" changed,
    "networking.k8s.io/v1beta1": IngressClass in 22 => "networking.k8s.io/v1" same,
    "node.k8s.io/v1beta1": RuntimeClass in 25 => "node.k8s.io/v1" same,
    "policy/v1beta1": PodDisruptionBudget in 25 => "policy/v1" changed,
    "policy/v1beta1": PodSecurityPolicy in 25 =>,
    "rbac.authorization.k8s.io/v1beta1": ClusterRole | ClusterRoleBinding | Role
        | RoleBinding in 22 => "rbac.authorization.k8s.io/v1" same,
    "scheduling.k8s.io/v1beta1": PriorityClass in 22 => "scheduling.k8s.io/v1" same,
    "storage.k8s.io/v1beta1": CSIDriver | CSINode | StorageClass | VolumeAttachment in 22
        => "storage.k8s.io/v1" same,
    "storage.k8s.io/v1beta1": CSIStorageCapacity in 27 => "storage.k8s.io/v1" same,
}

/// An alpha or beta `apiVersion` that a release inside the window stopped serving for
/// some kinds. The deprecation guide does not list them, as no default API server served
/// them. The replacement is the most stable version of the same group that the selected
/// schema has for the kind.
struct PrereleaseRow {
    api_version: &'static str,
    kinds: &'static [&'static str],
    removed_in: u32,
}

const PRERELEASE_REMOVED: &[PrereleaseRow] = &[
    PrereleaseRow {
        api_version: "certificates.k8s.io/v1alpha1",
        kinds: &["PodCertificateRequest"],
        removed_in: 35,
    },
    PrereleaseRow {
        api_version: "storage.k8s.io/v1alpha1",
        kinds: &["VolumeAttributesClass"],
        removed_in: 35,
    },
    PrereleaseRow {
        api_version: "storagemigration.k8s.io/v1alpha1",
        kinds: &["StorageVersionMigration"],
        removed_in: 35,
    },
    PrereleaseRow {
        api_version: "scheduling.k8s.io/v1alpha1",
        kinds: &["Workload"],
        removed_in: 36,
    },
    PrereleaseRow {
        api_version: "certificates.k8s.io/v1alpha1",
        kinds: &["ClusterTrustBundle"],
        removed_in: 37,
    },
    PrereleaseRow {
        api_version: "networking.k8s.io/v1beta1",
        kinds: &["IPAddress", "ServiceCIDR"],
        removed_in: 37,
    },
    PrereleaseRow {
        api_version: "scheduling.k8s.io/v1alpha2",
        kinds: &["PodGroup", "Workload"],
        removed_in: 37,
    },
    PrereleaseRow {
        api_version: "storage.k8s.io/v1beta1",
        kinds: &["VolumeAttributesClass"],
        removed_in: 37,
    },
];

/// The removal of `gvk`, if `version` no longer serves it.
///
/// ```
/// use kubelint_k8s::{GroupVersion, GroupVersionKind};
/// use kubelint_schema::{KubernetesVersion, removal};
///
/// let gvk = |api_version, kind| {
///     GroupVersionKind::new(GroupVersion::parse(api_version).unwrap(), kind)
/// };
/// let latest = KubernetesVersion::LATEST;
/// let removed = removal(gvk("extensions/v1beta1", "Ingress"), latest).unwrap();
/// assert_eq!(removed.removed_in, 22);
/// assert_eq!(removed.replacement, GroupVersion::parse("networking.k8s.io/v1"));
/// assert_eq!(removal(gvk("networking.k8s.io/v1", "Ingress"), latest), None);
/// ```
pub fn removal(gvk: GroupVersionKind<'_>, version: KubernetesVersion) -> Option<Removal> {
    let matches = |api_version: &str, kinds: &[&str], removed_in: u32| {
        GroupVersion::parse(api_version) == Some(gvk.group_version())
            && kinds.contains(&gvk.kind)
            && removed_in <= version.minor()
    };
    if let Some(row) = REMOVED
        .iter()
        .find(|row| matches(row.api_version, row.kinds, row.removal.removed_in))
    {
        return Some(Removal {
            removed_in: row.removal.removed_in,
            replacement: row.removal.replacement.and_then(GroupVersion::parse),
            fields_changed: row.removal.fields_changed,
        });
    }
    PRERELEASE_REMOVED
        .iter()
        .find(|row| matches(row.api_version, row.kinds, row.removed_in))
        .map(|row| prerelease_removal(row, gvk.kind, version))
}

fn prerelease_removal(row: &PrereleaseRow, kind: &str, version: KubernetesVersion) -> Removal {
    let removed = GroupVersion::parse(row.api_version).expect("the table holds valid versions");
    let schema = Schema::embedded(version);
    let replacement = schema
        .versions_of(removed.group, kind)
        .max_by_key(|candidate| stability(candidate))
        .map(|candidate| GroupVersion {
            group: removed.group,
            version: candidate,
        });
    let last_served = VERSIONS
        .iter()
        .filter_map(|text| KubernetesVersion::parse(text))
        .rfind(|older| older.minor() < row.removed_in)
        .map(Schema::embedded);
    let fields_changed = match (replacement, last_served) {
        (Some(replacement), Some(old)) => {
            let old_id = old.lookup(GroupVersionKind::new(removed, kind));
            let new_id = schema.lookup(GroupVersionKind::new(replacement, kind));
            old_id.zip(new_id).is_none_or(|(old_id, new_id)| {
                breaks(
                    old,
                    &Shape::Ref(old_id),
                    schema,
                    &Shape::Ref(new_id),
                    &mut HashSet::new(),
                )
            })
        }
        (Some(_), None) => true,
        (None, _) => false,
    };
    Removal {
        removed_in: row.removed_in,
        replacement,
        fields_changed,
    }
}

/// Orders versions the way Kubernetes prefers them: a stable version before a beta and a
/// beta before an alpha, then by the numbers.
fn stability(version: &str) -> (u8, u32, u32) {
    let (major, rest) = digits(version.strip_prefix('v').unwrap_or(version));
    let (level, rest) = if let Some(rest) = rest.strip_prefix("beta") {
        (1, rest)
    } else if let Some(rest) = rest.strip_prefix("alpha") {
        (0, rest)
    } else {
        (2, rest)
    };
    (level, major, digits(rest).0)
}

fn digits(text: &str) -> (u32, &str) {
    let end = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    (text[..end].parse().unwrap_or(0), &text[end..])
}

/// Whether an object written for `old_shape` may need changes to fit `new_shape`: a field
/// that is gone, a different type, or a field that only the new shape requires.
fn breaks(
    old: &Schema,
    old_shape: &Shape,
    new: &Schema,
    new_shape: &Shape,
    seen: &mut HashSet<(DefinitionId, DefinitionId)>,
) -> bool {
    if let (Shape::Ref(old_id), Shape::Ref(new_id)) = (old_shape, new_shape)
        && !seen.insert((*old_id, *new_id))
    {
        return false;
    }
    match (old.resolve(old_shape), new.resolve(new_shape)) {
        (_, Shape::Any) => false,
        (Shape::Scalar(old_type), Shape::Scalar(new_type)) => old_type != new_type,
        (Shape::Array(old_items), Shape::Array(new_items))
        | (Shape::Map(old_items), Shape::Map(new_items)) => {
            breaks(old, old_items, new, new_items, seen)
        }
        (Shape::Object(old_object), Shape::Object(new_object)) => {
            new_object
                .required
                .iter()
                .any(|field| !old_object.required.contains(field))
                || old_object.properties.iter().any(|(name, old_field)| {
                    new_object
                        .properties
                        .get(name)
                        .is_none_or(|new_field| breaks(old, old_field, new, new_field, seen))
                })
        }
        (Shape::OneOf(old_shapes), Shape::OneOf(new_shapes)) => {
            old_shapes.len() != new_shapes.len()
                || old_shapes
                    .iter()
                    .zip(new_shapes)
                    .any(|(old_one, new_one)| breaks(old, old_one, new, new_one, seen))
        }
        _ => true,
    }
}

/// A kind that a served `apiVersion` accepts with a deprecation warning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deprecation {
    /// The minor version of the first Kubernetes release that warns about it.
    pub deprecated_in: u32,
    pub replacement_api_version: &'static str,
    pub replacement_kind: &'static str,
}

struct DeprecatedRow {
    api_version: &'static str,
    kind: &'static str,
    deprecation: Deprecation,
}

/// The deprecated kinds that a default API server of the window still serves, as its
/// `Warning:` line names them.
const DEPRECATED: &[DeprecatedRow] = &[DeprecatedRow {
    api_version: "v1",
    kind: "Endpoints",
    deprecation: Deprecation {
        deprecated_in: 33,
        replacement_api_version: "discovery.k8s.io/v1",
        replacement_kind: "EndpointSlice",
    },
}];

/// The deprecation of `gvk`, if `version` serves it with a warning.
///
/// ```
/// use kubelint_k8s::{GroupVersion, GroupVersionKind};
/// use kubelint_schema::{KubernetesVersion, deprecation};
///
/// let endpoints = GroupVersionKind::new(GroupVersion::parse("v1").unwrap(), "Endpoints");
/// let deprecated = deprecation(endpoints, KubernetesVersion::LATEST).unwrap();
/// assert_eq!(deprecated.deprecated_in, 33);
/// assert_eq!(deprecated.replacement_kind, "EndpointSlice");
/// ```
pub fn deprecation(gvk: GroupVersionKind<'_>, version: KubernetesVersion) -> Option<Deprecation> {
    deprecation_at(gvk, version.minor())
}

fn deprecation_at(gvk: GroupVersionKind<'_>, minor: u32) -> Option<Deprecation> {
    DEPRECATED
        .iter()
        .find(|row| {
            GroupVersion::parse(row.api_version) == Some(gvk.group_version())
                && row.kind == gvk.kind
                && row.deprecation.deprecated_in <= minor
        })
        .map(|row| row.deprecation)
}

#[cfg(test)]
mod tests;
