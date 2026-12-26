use std::fmt;

/// An API group and version, parsed from an `apiVersion` value such as `apps/v1`.
///
/// The core group (Pod, Service, `ConfigMap`...) has an empty name and is written as
/// just the version: `apiVersion: v1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GroupVersion<'a> {
    /// The API group, empty for the core group.
    pub group: &'a str,
    pub version: &'a str,
}

impl<'a> GroupVersion<'a> {
    /// Parses an `apiVersion` value the way Kubernetes' `schema.ParseGroupVersion` does:
    /// no `/` means the core group, one `/` separates group and version, more than one
    /// is invalid. Unlike Kubernetes, an empty string or an empty part is also rejected,
    /// because a manifest with `apiVersion: ""` or `apiVersion: apps/` cannot be applied.
    ///
    /// Source: `staging/src/k8s.io/apimachinery/pkg/runtime/schema/group_version.go`.
    ///
    /// ```
    /// use kubelint_k8s::GroupVersion;
    ///
    /// let core = GroupVersion::parse("v1").unwrap();
    /// assert_eq!((core.group, core.version), ("", "v1"));
    /// let apps = GroupVersion::parse("apps/v1").unwrap();
    /// assert_eq!((apps.group, apps.version), ("apps", "v1"));
    /// assert!(GroupVersion::parse("a/b/c").is_none());
    /// ```
    pub fn parse(api_version: &'a str) -> Option<Self> {
        let (group, version) = match api_version.split_once('/') {
            None => ("", api_version),
            Some((group, version)) if !group.is_empty() && !version.contains('/') => {
                (group, version)
            }
            Some(_) => return None,
        };
        (!version.is_empty()).then_some(Self { group, version })
    }

    /// Whether this is the core (legacy) group, written without a group name.
    pub fn is_core(&self) -> bool {
        self.group.is_empty()
    }
}

impl fmt::Display for GroupVersion<'_> {
    /// Formats back to the `apiVersion` spelling.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_core() {
            f.write_str(self.version)
        } else {
            write!(f, "{}/{}", self.group, self.version)
        }
    }
}

/// A group, version and kind: what identifies the type of a Kubernetes object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GroupVersionKind<'a> {
    /// The API group, empty for the core group.
    pub group: &'a str,
    pub version: &'a str,
    /// Case-sensitive, as in Kubernetes.
    pub kind: &'a str,
}

impl<'a> GroupVersionKind<'a> {
    /// Combines a parsed `apiVersion` with a `kind`.
    ///
    /// ```
    /// use kubelint_k8s::{GroupVersion, GroupVersionKind};
    ///
    /// let gv = GroupVersion::parse("apps/v1").unwrap();
    /// let gvk = GroupVersionKind::new(gv, "Deployment");
    /// assert_eq!(gvk.to_string(), "apps/v1 Deployment");
    /// ```
    pub fn new(group_version: GroupVersion<'a>, kind: &'a str) -> Self {
        Self {
            group: group_version.group,
            version: group_version.version,
            kind,
        }
    }

    pub fn group_version(&self) -> GroupVersion<'a> {
        GroupVersion {
            group: self.group,
            version: self.version,
        }
    }
}

impl fmt::Display for GroupVersionKind<'_> {
    /// Formats as `apiVersion kind`, for messages.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.group_version(), self.kind)
    }
}

/// The stable `apiVersion` of a built-in kind, for help texts such as "add
/// `apiVersion: apps/v1`". `None` for custom resources and kinds not in the table.
///
/// ```
/// use kubelint_k8s::stable_api_version;
///
/// assert_eq!(stable_api_version("Deployment"), Some("apps/v1"));
/// assert_eq!(stable_api_version("Pod"), Some("v1"));
/// assert_eq!(stable_api_version("Certificate"), None);
/// ```
pub fn stable_api_version(kind: &str) -> Option<&'static str> {
    BuiltinKind::parse(kind).map(BuiltinKind::api_version)
}

/// Defines [`BuiltinKind`] from `"apiVersion" => Kind | Kind,` rows.
macro_rules! builtin_kinds {
    ($($api_version:literal => $($kind:ident)|+,)+) => {
        /// A built-in kind, named as in Kubernetes. The table holds the GA (non-beta)
        /// `apiVersion` of each kind, served by every Kubernetes release since 1.25.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum BuiltinKind {
            $($($kind,)+)+
        }

        impl BuiltinKind {
            /// The built-in kind called `kind`. Case-sensitive, as in Kubernetes.
            ///
            /// ```
            /// use kubelint_k8s::BuiltinKind;
            ///
            /// assert_eq!(BuiltinKind::parse("StatefulSet"), Some(BuiltinKind::StatefulSet));
            /// assert_eq!(BuiltinKind::parse("statefulset"), None);
            /// assert_eq!(BuiltinKind::parse("Certificate"), None);
            /// ```
            pub fn parse(kind: &str) -> Option<Self> {
                match kind {
                    $($(stringify!($kind) => Some(Self::$kind),)+)+
                    _ => None,
                }
            }

            pub fn as_str(self) -> &'static str {
                match self {
                    $($(Self::$kind => stringify!($kind),)+)+
                }
            }

            /// The stable `apiVersion`, such as `apps/v1`.
            pub fn api_version(self) -> &'static str {
                match self {
                    $($(Self::$kind)|+ => $api_version,)+
                }
            }
        }
    };
}

builtin_kinds! {
    "v1" => ConfigMap | Endpoints | LimitRange | Namespace | PersistentVolume
        | PersistentVolumeClaim | Pod | PodTemplate | ReplicationController | ResourceQuota
        | Secret | Service | ServiceAccount,
    "apps/v1" => ControllerRevision | DaemonSet | Deployment | ReplicaSet | StatefulSet,
    "batch/v1" => CronJob | Job,
    "autoscaling/v2" => HorizontalPodAutoscaler,
    "networking.k8s.io/v1" => Ingress | IngressClass | NetworkPolicy,
    "rbac.authorization.k8s.io/v1" => ClusterRole | ClusterRoleBinding | Role | RoleBinding,
    "policy/v1" => PodDisruptionBudget,
    "storage.k8s.io/v1" => CSIDriver | StorageClass | VolumeAttachment,
    "scheduling.k8s.io/v1" => PriorityClass,
    "apiextensions.k8s.io/v1" => CustomResourceDefinition,
    "admissionregistration.k8s.io/v1" => MutatingWebhookConfiguration
        | ValidatingWebhookConfiguration,
    "coordination.k8s.io/v1" => Lease,
}

impl BuiltinKind {
    /// The API group, empty for the core group.
    pub fn group(self) -> &'static str {
        self.api_version()
            .split_once('/')
            .map_or("", |(group, _)| group)
    }

    /// Whether the kind is cluster-scoped, as `kubectl api-resources --namespaced=false`
    /// lists it. The API server ignores `metadata.namespace` on these kinds.
    ///
    /// ```
    /// use kubelint_k8s::BuiltinKind;
    ///
    /// assert!(BuiltinKind::ClusterRole.is_cluster_scoped());
    /// assert!(!BuiltinKind::Role.is_cluster_scoped());
    /// ```
    pub fn is_cluster_scoped(self) -> bool {
        cluster_scoped_group(self.as_str()) == Some(self.group())
    }
}

/// The API group of the built-in cluster-scoped kind called `kind`, or `None` when no
/// built-in cluster-scoped kind has that name. Case-sensitive, as in Kubernetes.
///
/// The kinds are those the API servers of the version window list in API discovery with
/// `"namespaced": false`, with every group version served and every feature gate on
/// (`docs/architecture.md`, "Object scope").
///
/// ```
/// use kubelint_k8s::cluster_scoped_group;
///
/// assert_eq!(cluster_scoped_group("RuntimeClass"), Some("node.k8s.io"));
/// assert_eq!(cluster_scoped_group("Node"), Some(""));
/// assert_eq!(cluster_scoped_group("Pod"), None);
/// ```
pub fn cluster_scoped_group(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "ComponentStatus" | "Namespace" | "Node" | "PersistentVolume" => "",
        "MutatingAdmissionPolicy"
        | "MutatingAdmissionPolicyBinding"
        | "MutatingWebhookConfiguration"
        | "ValidatingAdmissionPolicy"
        | "ValidatingAdmissionPolicyBinding"
        | "ValidatingWebhookConfiguration" => "admissionregistration.k8s.io",
        "CustomResourceDefinition" => "apiextensions.k8s.io",
        "APIService" => "apiregistration.k8s.io",
        "SelfSubjectReview" | "TokenReview" => "authentication.k8s.io",
        "SelfSubjectAccessReview" | "SelfSubjectRulesReview" | "SubjectAccessReview" => {
            "authorization.k8s.io"
        }
        "CertificateSigningRequest" | "ClusterTrustBundle" => "certificates.k8s.io",
        "FlowSchema" | "PriorityLevelConfiguration" => "flowcontrol.apiserver.k8s.io",
        "StorageVersion" => "internal.apiserver.k8s.io",
        "IPAddress" | "IngressClass" | "ServiceCIDR" => "networking.k8s.io",
        "RuntimeClass" => "node.k8s.io",
        "ClusterRole" | "ClusterRoleBinding" => "rbac.authorization.k8s.io",
        "DeviceClass" | "DeviceTaintRule" | "ResourcePoolStatusRequest" | "ResourceSlice" => {
            "resource.k8s.io"
        }
        "PriorityClass" => "scheduling.k8s.io",
        "CSIDriver" | "CSINode" | "StorageClass" | "VolumeAttachment" | "VolumeAttributesClass" => {
            "storage.k8s.io"
        }
        "StorageVersionMigration" => "storagemigration.k8s.io",
        _ => return None,
    })
}

/// What the API server checks the `metadata.name` of a kind against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameSyntax {
    /// A DNS-1123 subdomain: lowercase letters, digits, `-` and `.`, at most 253 bytes.
    Subdomain,
    /// Any name except `.` and `..`, without `/` or `%`.
    PathSegment,
    /// An IP address in the form the server prints it: `10.0.0.1`, `2001:db8::1`.
    IpAddress,
    /// `<group>.<resource>`: a DNS-1123 subdomain, a `.` and a DNS-1035 label.
    GroupResource,
    /// A ConfigMap key: letters, digits, `-`, `_` and `.`, at most 253 bytes, not
    /// starting with `..`.
    ConfigMapKey,
    /// An `APIService`: exactly `<spec.version>.<spec.group>`.
    VersionGroup,
    /// A `ClusterTrustBundle`: its `spec.signerName` with `:` for `/`, a `:` and a DNS-1123
    /// subdomain, or a DNS-1123 subdomain when it has no signer.
    SignerPrefixed,
}

/// The syntax of the names of a built-in kind outside [`BuiltinKind`], in its API group,
/// or `None` for a kind not listed here. The kinds are those whose names the API servers
/// of the version window were seen to check with that syntax on create
/// (`docs/architecture.md`, "Name syntax").
///
/// ```
/// use kubelint_k8s::{NameSyntax, name_syntax};
///
/// assert_eq!(name_syntax("", "Node"), Some(NameSyntax::Subdomain));
/// assert_eq!(name_syntax("events.k8s.io", "Event"), Some(NameSyntax::Subdomain));
/// assert_eq!(name_syntax("", "Event"), None);
/// ```
pub fn name_syntax(group: &str, kind: &str) -> Option<NameSyntax> {
    let subdomain = match group {
        "" => kind == "Node",
        "admissionregistration.k8s.io" => matches!(
            kind,
            "MutatingAdmissionPolicy"
                | "MutatingAdmissionPolicyBinding"
                | "ValidatingAdmissionPolicy"
                | "ValidatingAdmissionPolicyBinding"
        ),
        "apiregistration.k8s.io" if kind == "APIService" => {
            return Some(NameSyntax::VersionGroup);
        }
        "certificates.k8s.io" if kind == "CertificateSigningRequest" => {
            return Some(NameSyntax::PathSegment);
        }
        "certificates.k8s.io" if kind == "ClusterTrustBundle" => {
            return Some(NameSyntax::SignerPrefixed);
        }
        "certificates.k8s.io" => kind == "PodCertificateRequest",
        "coordination.k8s.io" if kind == "LeaseCandidate" => {
            return Some(NameSyntax::ConfigMapKey);
        }
        "discovery.k8s.io" => kind == "EndpointSlice",
        "events.k8s.io" => kind == "Event",
        "flowcontrol.apiserver.k8s.io" => {
            matches!(kind, "FlowSchema" | "PriorityLevelConfiguration")
        }
        "internal.apiserver.k8s.io" if kind == "StorageVersion" => {
            return Some(NameSyntax::GroupResource);
        }
        "lifecycle.k8s.io" => matches!(kind, "Eviction" | "EvictionRequest"),
        "networking.k8s.io" if kind == "IPAddress" => return Some(NameSyntax::IpAddress),
        "networking.k8s.io" => kind == "ServiceCIDR",
        "node.k8s.io" => kind == "RuntimeClass",
        "resource.k8s.io" => matches!(
            kind,
            "DeviceClass"
                | "DeviceTaintRule"
                | "ResourceClaim"
                | "ResourceClaimTemplate"
                | "ResourcePoolStatusRequest"
                | "ResourceSlice"
        ),
        "scheduling.k8s.io" => matches!(kind, "CompositePodGroup" | "PodGroup" | "Workload"),
        "storage.k8s.io" => {
            matches!(
                kind,
                "CSINode" | "CSIStorageCapacity" | "VolumeAttributesClass"
            )
        }
        "storagemigration.k8s.io" => kind == "StorageVersionMigration",
        _ => false,
    };
    subdomain.then_some(NameSyntax::Subdomain)
}
