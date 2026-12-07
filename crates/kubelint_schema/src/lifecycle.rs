use kubelint_k8s::{GroupVersion, GroupVersionKind};

use crate::KubernetesVersion;

/// An `apiVersion` that the API server no longer serves for a kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Removal {
    /// The minor version of the first Kubernetes release that does not serve it.
    pub removed_in: u32,
    /// The `apiVersion` that serves the kind instead, `None` when the kind itself is gone.
    pub replacement: Option<&'static str>,
    /// Whether the replacement renamed, moved or changed the defaults of fields, which the
    /// deprecation guide lists as notable changes.
    pub fields_changed: bool,
}

struct Row {
    api_version: &'static str,
    kinds: &'static [&'static str],
    removal: Removal,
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
            removal: Removal {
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
/// assert_eq!(removed.replacement, Some("networking.k8s.io/v1"));
/// assert_eq!(removal(gvk("networking.k8s.io/v1", "Ingress"), latest), None);
/// ```
pub fn removal(gvk: GroupVersionKind<'_>, version: KubernetesVersion) -> Option<Removal> {
    REMOVED
        .iter()
        .find(|row| {
            GroupVersion::parse(row.api_version) == Some(gvk.group_version())
                && row.kinds.contains(&gvk.kind)
                && row.removal.removed_in <= version.minor()
        })
        .map(|row| row.removal)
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
