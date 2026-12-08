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
            removed_in: $minor,
            replacement: removed!(@replacement $($replacement)?),
            fields_changed: removed!(@changed $($fields)?),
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
        .find(|row| matches(row.api_version, row.kinds, row.removed_in))
    {
        return Some(Removal {
            removed_in: row.removed_in,
            replacement: row.replacement.and_then(GroupVersion::parse),
            fields_changed: row.fields_changed,
        });
    }
    PRERELEASE_REMOVED.iter().find_map(|row| {
        let kind = listed_kind(row.api_version, row.kinds, gvk)?;
        (row.removed_in <= version.minor()).then(|| prerelease_removal(row, kind, version))
    })
}

fn prerelease_removal(
    row: &PrereleaseRow,
    kind: &'static str,
    version: KubernetesVersion,
) -> Removal {
    let removed = GroupVersion::parse(row.api_version).expect("the table holds valid versions");
    let replacement = successor(version, removed.group, kind, None);
    let last_served = VERSIONS
        .iter()
        .filter_map(|text| KubernetesVersion::parse(text))
        .rfind(|older| older.minor() < row.removed_in);
    let fields_changed = match (replacement, last_served) {
        (Some(replacement), Some(old)) => changes_fields(
            Schema::embedded(old),
            GroupVersionKind::new(removed, kind),
            Schema::embedded(version),
            replacement,
        ),
        (Some(_), None) => true,
        (None, _) => false,
    };
    Removal {
        removed_in: row.removed_in,
        replacement: replacement.map(|replacement| replacement.group_version()),
        fields_changed,
    }
}

/// The `'static` spelling of `gvk.kind` when `api_version` and `kinds` list `gvk`.
fn listed_kind(
    api_version: &str,
    kinds: &[&'static str],
    gvk: GroupVersionKind<'_>,
) -> Option<&'static str> {
    if GroupVersion::parse(api_version) != Some(gvk.group_version()) {
        return None;
    }
    kinds.iter().copied().find(|&kind| kind == gvk.kind)
}

/// The most stable version of `group` that `version` has for `kind` and does not deprecate,
/// more stable than `above` when given.
fn successor(
    version: KubernetesVersion,
    group: &'static str,
    kind: &'static str,
    above: Option<&str>,
) -> Option<GroupVersionKind<'static>> {
    Schema::embedded(version)
        .versions_of(group, kind)
        .filter(|candidate| above.is_none_or(|above| stability(candidate) > stability(above)))
        .map(|candidate| GroupVersionKind {
            group,
            version: candidate,
            kind,
        })
        .filter(|candidate| !prerelease_deprecated(*candidate, version.minor()))
        .max_by_key(|candidate| stability(candidate.version))
}

/// Whether an object of `old` in `old_schema` may need changes to fit `new` in
/// `new_schema`, true when either is missing.
fn changes_fields(
    old_schema: &Schema,
    old: GroupVersionKind<'_>,
    new_schema: &Schema,
    new: GroupVersionKind<'_>,
) -> bool {
    old_schema
        .lookup(old)
        .zip(new_schema.lookup(new))
        .is_none_or(|(old_id, new_id)| {
            breaks(
                old_schema,
                &Shape::Ref(old_id),
                new_schema,
                &Shape::Ref(new_id),
                &mut HashSet::new(),
            )
        })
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

/// A kind or `apiVersion` that the API server accepts with a deprecation warning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deprecation {
    /// The minor version of the first Kubernetes release that warns about it.
    pub deprecated_in: u32,
    /// `None` for an alpha or beta version when the selected schema has no more stable
    /// version of the kind.
    pub replacement: Option<GroupVersionKind<'static>>,
    /// Whether only the alpha or beta `apiVersion` is deprecated, not the kind.
    pub version_only: bool,
    /// Whether the replacement lacks a field, gives one another type or requires one that
    /// the deprecated kind does not.
    pub fields_changed: bool,
}

struct DeprecatedRow {
    api_version: &'static str,
    kind: &'static str,
    deprecated_in: u32,
    replacement_api_version: &'static str,
    replacement_kind: &'static str,
}

/// The deprecated kinds of stable versions that the API server warns about.
const DEPRECATED: &[DeprecatedRow] = &[DeprecatedRow {
    api_version: "v1",
    kind: "Endpoints",
    deprecated_in: 33,
    replacement_api_version: "discovery.k8s.io/v1",
    replacement_kind: "EndpointSlice",
}];

/// An alpha or beta `apiVersion` that the API server warns about for some kinds, from the
/// `APILifecycleDeprecated` methods of `zz_generated.prerelease-lifecycle.go`. The
/// replacement is the most stable version of the same group that the selected schema has
/// for the kind.
struct PrereleaseDeprecatedRow {
    api_version: &'static str,
    kinds: &'static [&'static str],
    deprecated_in: u32,
}

const PRERELEASE_DEPRECATED: &[PrereleaseDeprecatedRow] = &[
    PrereleaseDeprecatedRow {
        api_version: "admissionregistration.k8s.io/v1alpha1",
        kinds: &["MutatingAdmissionPolicy", "MutatingAdmissionPolicyBinding"],
        deprecated_in: 35,
    },
    PrereleaseDeprecatedRow {
        api_version: "admissionregistration.k8s.io/v1beta1",
        kinds: &["MutatingAdmissionPolicy", "MutatingAdmissionPolicyBinding"],
        deprecated_in: 37,
    },
    PrereleaseDeprecatedRow {
        api_version: "certificates.k8s.io/v1alpha1",
        kinds: &["ClusterTrustBundle"],
        deprecated_in: 34,
    },
    PrereleaseDeprecatedRow {
        api_version: "certificates.k8s.io/v1beta1",
        kinds: &["ClusterTrustBundle", "PodCertificateRequest"],
        deprecated_in: 37,
    },
    PrereleaseDeprecatedRow {
        api_version: "coordination.k8s.io/v1alpha2",
        kinds: &["LeaseCandidate"],
        deprecated_in: 35,
    },
    PrereleaseDeprecatedRow {
        api_version: "coordination.k8s.io/v1beta1",
        kinds: &["LeaseCandidate"],
        deprecated_in: 36,
    },
    PrereleaseDeprecatedRow {
        api_version: "networking.k8s.io/v1beta1",
        kinds: &["IPAddress", "ServiceCIDR"],
        deprecated_in: 34,
    },
    PrereleaseDeprecatedRow {
        api_version: "resource.k8s.io/v1alpha3",
        kinds: &["DeviceTaintRule"],
        deprecated_in: 36,
    },
    PrereleaseDeprecatedRow {
        api_version: "resource.k8s.io/v1beta1",
        kinds: &[
            "DeviceClass",
            "ResourceClaim",
            "ResourceClaimTemplate",
            "ResourceSlice",
        ],
        deprecated_in: 35,
    },
    PrereleaseDeprecatedRow {
        api_version: "resource.k8s.io/v1beta2",
        kinds: &[
            "DeviceClass",
            "ResourceClaim",
            "ResourceClaimTemplate",
            "ResourceSlice",
        ],
        deprecated_in: 36,
    },
    PrereleaseDeprecatedRow {
        api_version: "storage.k8s.io/v1alpha1",
        kinds: &["VolumeAttributesClass"],
        deprecated_in: 32,
    },
    PrereleaseDeprecatedRow {
        api_version: "storage.k8s.io/v1beta1",
        kinds: &["VolumeAttributesClass"],
        deprecated_in: 34,
    },
    PrereleaseDeprecatedRow {
        api_version: "storagemigration.k8s.io/v1alpha1",
        kinds: &["StorageVersionMigration"],
        deprecated_in: 33,
    },
    PrereleaseDeprecatedRow {
        api_version: "storagemigration.k8s.io/v1beta1",
        kinds: &["StorageVersionMigration"],
        deprecated_in: 37,
    },
];

/// The deprecation of `gvk`, if `version` serves it with a warning.
///
/// ```
/// use kubelint_k8s::{GroupVersion, GroupVersionKind};
/// use kubelint_schema::{KubernetesVersion, deprecation};
///
/// let endpoints = GroupVersionKind::new(GroupVersion::parse("v1").unwrap(), "Endpoints");
/// let deprecated = deprecation(endpoints, KubernetesVersion::LATEST).unwrap();
/// assert_eq!(deprecated.deprecated_in, 33);
/// assert_eq!(deprecated.replacement.unwrap().kind, "EndpointSlice");
/// ```
pub fn deprecation(gvk: GroupVersionKind<'_>, version: KubernetesVersion) -> Option<Deprecation> {
    if let Some(deprecated) = deprecation_at(gvk, version.minor()) {
        return Some(deprecated);
    }
    let (row, kind) = PRERELEASE_DEPRECATED.iter().find_map(|row| {
        let kind = listed_kind(row.api_version, row.kinds, gvk)?;
        (row.deprecated_in <= version.minor()).then_some((row, kind))
    })?;
    let schema = Schema::embedded(version);
    schema.lookup(gvk)?;
    let group = GroupVersion::parse(row.api_version)?.group;
    let replacement = successor(version, group, kind, Some(gvk.version));
    Some(Deprecation {
        deprecated_in: row.deprecated_in,
        replacement,
        version_only: true,
        fields_changed: replacement
            .is_some_and(|replacement| changes_fields(schema, gvk, schema, replacement)),
    })
}

fn prerelease_deprecated(gvk: GroupVersionKind<'_>, minor: u32) -> bool {
    PRERELEASE_DEPRECATED.iter().any(|row| {
        listed_kind(row.api_version, row.kinds, gvk).is_some() && row.deprecated_in <= minor
    })
}

fn deprecation_at(gvk: GroupVersionKind<'_>, minor: u32) -> Option<Deprecation> {
    DEPRECATED
        .iter()
        .find(|row| {
            GroupVersion::parse(row.api_version) == Some(gvk.group_version())
                && row.kind == gvk.kind
                && row.deprecated_in <= minor
        })
        .map(|row| Deprecation {
            deprecated_in: row.deprecated_in,
            replacement: GroupVersion::parse(row.replacement_api_version)
                .map(|version| GroupVersionKind::new(version, row.replacement_kind)),
            version_only: false,
            fields_changed: true,
        })
}

#[cfg(test)]
mod tests;
