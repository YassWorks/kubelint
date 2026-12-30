/// Whether the API server accepts an empty string for a field with allowed values.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Empty {
    /// Defaulting replaces `""`, or the server accepts it and leaves the field unset.
    Defaulted,
    /// No default applies, so validation rejects `""` like any other value.
    Rejected,
}

/// The fields whose allowed values the API server's validation code fixes, which the
/// OpenAPI documents only describe in prose: the definition, the field, its values and
/// what the server does with an empty string. The values are the same in every
/// supported Kubernetes version.
const ALLOWED_VALUES: &[(&str, &str, &[&str], Empty)] = &[
    (
        "io.k8s.api.core.v1.Container",
        "imagePullPolicy",
        PULL_POLICIES,
        Empty::Defaulted,
    ),
    (
        "io.k8s.api.core.v1.Container",
        "terminationMessagePolicy",
        TERMINATION_MESSAGE_POLICIES,
        Empty::Defaulted,
    ),
    (
        "io.k8s.api.core.v1.ContainerPort",
        "protocol",
        PROTOCOLS,
        Empty::Defaulted,
    ),
    (
        "io.k8s.api.core.v1.EndpointPort",
        "protocol",
        PROTOCOLS,
        Empty::Defaulted,
    ),
    (
        "io.k8s.api.core.v1.EphemeralContainer",
        "imagePullPolicy",
        PULL_POLICIES,
        Empty::Defaulted,
    ),
    (
        "io.k8s.api.core.v1.EphemeralContainer",
        "terminationMessagePolicy",
        TERMINATION_MESSAGE_POLICIES,
        Empty::Defaulted,
    ),
    (
        "io.k8s.api.core.v1.PodSpec",
        "dnsPolicy",
        &["ClusterFirst", "ClusterFirstWithHostNet", "Default", "None"],
        Empty::Defaulted,
    ),
    (
        "io.k8s.api.core.v1.PodSpec",
        "restartPolicy",
        &["Always", "OnFailure", "Never"],
        Empty::Defaulted,
    ),
    (
        "io.k8s.api.core.v1.ServicePort",
        "protocol",
        PROTOCOLS,
        Empty::Defaulted,
    ),
    (
        "io.k8s.api.core.v1.ServiceSpec",
        "externalTrafficPolicy",
        TRAFFIC_POLICIES,
        Empty::Defaulted,
    ),
    (
        "io.k8s.api.core.v1.ServiceSpec",
        "internalTrafficPolicy",
        TRAFFIC_POLICIES,
        Empty::Rejected,
    ),
    (
        "io.k8s.api.core.v1.ServiceSpec",
        "ipFamilyPolicy",
        &["PreferDualStack", "RequireDualStack", "SingleStack"],
        Empty::Rejected,
    ),
    (
        "io.k8s.api.core.v1.ServiceSpec",
        "sessionAffinity",
        &["ClientIP", "None"],
        Empty::Defaulted,
    ),
    (
        "io.k8s.api.core.v1.ServiceSpec",
        "type",
        &["ClusterIP", "ExternalName", "LoadBalancer", "NodePort"],
        Empty::Defaulted,
    ),
    (
        "io.k8s.api.core.v1.VolumeMount",
        "mountPropagation",
        &["Bidirectional", "HostToContainer", "None"],
        Empty::Rejected,
    ),
    (
        "io.k8s.api.discovery.v1.EndpointPort",
        "protocol",
        PROTOCOLS,
        Empty::Rejected,
    ),
];

const PULL_POLICIES: &[&str] = &["Always", "IfNotPresent", "Never"];
const TERMINATION_MESSAGE_POLICIES: &[&str] = &["FallbackToLogsOnError", "File"];
const TRAFFIC_POLICIES: &[&str] = &["Cluster", "Local"];
const PROTOCOLS: &[&str] = &["SCTP", "TCP", "UDP"];

/// Whether any definition limits the values of a field named `field`, which spares the
/// definition lookup for every other field.
pub(crate) fn has_allowed_values(field: &str) -> bool {
    ALLOWED_VALUES.iter().any(|&(_, name, ..)| name == field)
}

/// The values the API server accepts for `field` of `definition`, if it limits them,
/// and what it does with an empty string.
pub(crate) fn allowed_values(
    definition: &str,
    field: &str,
) -> Option<(&'static [&'static str], Empty)> {
    ALLOWED_VALUES
        .iter()
        .find(|&&(owner, name, ..)| owner == definition && name == field)
        .map(|&(_, _, values, empty)| (values, empty))
}
