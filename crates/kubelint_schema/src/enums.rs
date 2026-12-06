/// The fields whose allowed values the API server's validation code fixes, which the
/// OpenAPI documents only describe in prose: the definition, the field and its values.
/// The values are the same in every supported Kubernetes version.
const ALLOWED_VALUES: &[(&str, &str, &[&str])] = &[
    (
        "io.k8s.api.core.v1.Container",
        "imagePullPolicy",
        PULL_POLICIES,
    ),
    ("io.k8s.api.core.v1.ContainerPort", "protocol", PROTOCOLS),
    (
        "io.k8s.api.core.v1.PodSpec",
        "restartPolicy",
        &["Always", "OnFailure", "Never"],
    ),
    ("io.k8s.api.core.v1.ServicePort", "protocol", PROTOCOLS),
    (
        "io.k8s.api.core.v1.ServiceSpec",
        "type",
        &["ClusterIP", "ExternalName", "LoadBalancer", "NodePort"],
    ),
];

const PULL_POLICIES: &[&str] = &["Always", "IfNotPresent", "Never"];
const PROTOCOLS: &[&str] = &["SCTP", "TCP", "UDP"];

/// Whether any definition limits the values of a field named `field`, which spares the
/// definition lookup for every other field.
pub(crate) fn has_allowed_values(field: &str) -> bool {
    ALLOWED_VALUES.iter().any(|&(_, name, _)| name == field)
}

/// The values the API server accepts for `field` of `definition`, if it limits them.
pub(crate) fn allowed_values(definition: &str, field: &str) -> Option<&'static [&'static str]> {
    ALLOWED_VALUES
        .iter()
        .find(|&&(owner, name, _)| owner == definition && name == field)
        .map(|&(_, _, values)| values)
}
