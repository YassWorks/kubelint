use kubelint_k8s::{
    BuiltinKind, GroupVersion, NameSyntax, cluster_scoped_group, name_syntax, stable_api_version,
};

#[test]
fn parses_api_versions() {
    let cases = [
        ("v1", Some(("", "v1"))),
        ("apps/v1", Some(("apps", "v1"))),
        ("networking.k8s.io/v1", Some(("networking.k8s.io", "v1"))),
        ("batch/v1beta1", Some(("batch", "v1beta1"))),
        ("", None),
        ("apps/", None),
        ("/v1", None),
        ("a/b/c", None),
        ("/", None),
    ];
    for (input, expected) in cases {
        let got = GroupVersion::parse(input).map(|gv| (gv.group, gv.version));
        assert_eq!(got, expected, "input {input:?}");
    }
}

#[test]
fn display_round_trips() {
    for input in ["v1", "apps/v1", "rbac.authorization.k8s.io/v1"] {
        let gv = GroupVersion::parse(input).map(|gv| gv.to_string());
        assert_eq!(gv.as_deref(), Some(input));
    }
}

#[test]
fn builtin_kinds() {
    let cases = [
        ("Pod", BuiltinKind::Pod, "v1", ""),
        ("StatefulSet", BuiltinKind::StatefulSet, "apps/v1", "apps"),
        ("CronJob", BuiltinKind::CronJob, "batch/v1", "batch"),
        (
            "HorizontalPodAutoscaler",
            BuiltinKind::HorizontalPodAutoscaler,
            "autoscaling/v2",
            "autoscaling",
        ),
        (
            "CSIDriver",
            BuiltinKind::CSIDriver,
            "storage.k8s.io/v1",
            "storage.k8s.io",
        ),
        (
            "ValidatingWebhookConfiguration",
            BuiltinKind::ValidatingWebhookConfiguration,
            "admissionregistration.k8s.io/v1",
            "admissionregistration.k8s.io",
        ),
    ];
    for (name, kind, api_version, group) in cases {
        assert_eq!(BuiltinKind::parse(name), Some(kind));
        assert_eq!(
            (kind.as_str(), kind.api_version(), kind.group()),
            (name, api_version, group)
        );
        assert_eq!(stable_api_version(name), Some(api_version));
    }
}

#[test]
fn other_kinds_are_not_builtin() {
    for name in [
        "pod",
        "STATEFULSET",
        "CsiDriver",
        "Certificate",
        "List",
        "",
        " Pod",
    ] {
        assert_eq!(BuiltinKind::parse(name), None, "{name:?}");
        assert_eq!(stable_api_version(name), None, "{name:?}");
    }
}

#[test]
fn scopes() {
    let cluster = [
        "Namespace",
        "PersistentVolume",
        "IngressClass",
        "ClusterRole",
        "ClusterRoleBinding",
        "CSIDriver",
        "StorageClass",
        "VolumeAttachment",
        "PriorityClass",
        "CustomResourceDefinition",
        "MutatingWebhookConfiguration",
        "ValidatingWebhookConfiguration",
    ];
    let namespaced = [
        "ConfigMap",
        "Endpoints",
        "LimitRange",
        "PersistentVolumeClaim",
        "Pod",
        "PodTemplate",
        "ReplicationController",
        "ResourceQuota",
        "Secret",
        "Service",
        "ServiceAccount",
        "ControllerRevision",
        "DaemonSet",
        "Deployment",
        "ReplicaSet",
        "StatefulSet",
        "CronJob",
        "Job",
        "HorizontalPodAutoscaler",
        "Ingress",
        "NetworkPolicy",
        "Role",
        "RoleBinding",
        "PodDisruptionBudget",
        "Lease",
    ];
    for (kinds, expected) in [(cluster.as_slice(), true), (namespaced.as_slice(), false)] {
        for kind in kinds {
            let parsed = BuiltinKind::parse(kind);
            assert_eq!(
                parsed.map(BuiltinKind::is_cluster_scoped),
                Some(expected),
                "{kind}"
            );
        }
    }
}

#[test]
fn cluster_scoped_groups() {
    let cases = [
        ("Node", Some("")),
        ("ComponentStatus", Some("")),
        ("RuntimeClass", Some("node.k8s.io")),
        ("CSINode", Some("storage.k8s.io")),
        ("APIService", Some("apiregistration.k8s.io")),
        ("ClusterRole", Some("rbac.authorization.k8s.io")),
        ("Role", None),
        ("node", None),
        ("Widget", None),
        ("", None),
    ];
    for (kind, expected) in cases {
        assert_eq!(cluster_scoped_group(kind), expected, "{kind}");
    }
}

#[test]
fn name_syntaxes() {
    let subdomain = Some(NameSyntax::Subdomain);
    let cases = [
        ("", "Node", subdomain),
        ("node.k8s.io", "RuntimeClass", subdomain),
        ("events.k8s.io", "Event", subdomain),
        ("scheduling.k8s.io", "Workload", subdomain),
        ("certificates.k8s.io", "PodCertificateRequest", subdomain),
        (
            "certificates.k8s.io",
            "CertificateSigningRequest",
            Some(NameSyntax::PathSegment),
        ),
        (
            "networking.k8s.io",
            "IPAddress",
            Some(NameSyntax::IpAddress),
        ),
        (
            "internal.apiserver.k8s.io",
            "StorageVersion",
            Some(NameSyntax::GroupResource),
        ),
        (
            "coordination.k8s.io",
            "LeaseCandidate",
            Some(NameSyntax::ConfigMapKey),
        ),
        ("coordination.k8s.io", "Lease", None),
        ("", "Event", None),
        ("", "Binding", None),
        (
            "certificates.k8s.io",
            "ClusterTrustBundle",
            Some(NameSyntax::SignerPrefixed),
        ),
        (
            "apiregistration.k8s.io",
            "APIService",
            Some(NameSyntax::VersionGroup),
        ),
        ("authorization.k8s.io", "SubjectAccessReview", None),
        ("example.com", "Node", None),
        ("", "node", None),
        ("", "Deployment", None),
    ];
    for (group, kind, expected) in cases {
        assert_eq!(name_syntax(group, kind), expected, "{group} {kind}");
    }
}
