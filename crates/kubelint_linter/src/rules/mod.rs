//! The built-in rules.
//!
//! Adding a rule: one file and its `.md` explanation under the category's module, one
//! fixture, one line in [`ALL`]. See `docs/CONTRIBUTING.md`.

pub mod correctness;
mod edit;
pub mod reliability;
pub mod security;
pub mod syntax;
#[cfg(test)]
mod tests;

use kubelint_k8s::{Container, Object};
use kubelint_source::TextRange;
use kubelint_yaml::{Node, ResolvedScalar};

use crate::{Rule, RuleMeta};

/// Every built-in rule, in code order. Tests snapshot each rule's fixture and check that
/// codes and names are unique and well-formed.
pub static ALL: &[&dyn Rule] = &[
    &syntax::InvalidYaml,
    &syntax::DuplicateKey,
    &syntax::InvalidSuppression,
    &syntax::InvalidEncoding,
    &correctness::MissingApiVersion,
    &correctness::MissingKind,
    &correctness::MissingObjectName,
    &correctness::DuplicateObject,
    &correctness::SelectorMismatch,
    &correctness::DuplicateContainerName,
    &correctness::InvalidResourceQuantity,
    &correctness::InvalidObjectName,
    &correctness::NonStringEnvValue,
    &correctness::InvalidLabel,
    &correctness::DuplicateEnvName,
    &correctness::EmptySelector,
    &correctness::RequestLimitMismatch,
    &correctness::ZeroSurgeAndUnavailable,
    &correctness::InvalidAnnotationKey,
    &correctness::InvalidTypeField,
    &correctness::UnknownField,
    &correctness::InvalidFieldType,
    &correctness::MissingRequiredField,
    &correctness::RemovedApiVersion,
    &correctness::DeprecatedApiVersion,
    &correctness::InvalidEnumValue,
    &correctness::InvalidBase64,
    &security::PrivilegedContainer,
    &security::PrivilegeEscalationAllowed,
    &security::RunAsRoot,
    &security::HostNamespace,
    &security::HostPathVolume,
    &security::DangerousCapability,
    &security::DockerSocketMount,
    &security::SecretInEnvLiteral,
    &security::WritableRootFilesystem,
    &security::HostPort,
    &security::UnconfinedSeccompProfile,
    &security::UnconfinedApparmorProfile,
    &security::UnsafeSysctl,
    &security::CustomSelinuxOptions,
    &security::WindowsHostProcess,
    &security::ProbeOrLifecycleHost,
    &security::UnmaskedProcMount,
    &security::MissingSeccompProfile,
    &security::UnrestrictedCapabilities,
    &security::RestrictedVolumeType,
    &security::UserNamespaceProcMount,
    &security::WritableCgroupMount,
    &reliability::MissingMemoryLimit,
    &reliability::MissingResourceRequests,
    &reliability::UnpinnedImageTag,
    &reliability::MissingReadinessProbe,
    &reliability::SingleReplica,
    &reliability::BlockingDisruptionBudget,
    &reliability::UnmatchedServiceSelector,
    &reliability::AutoscaledReplicas,
];

/// The metadata of the built-in rule with this code.
pub fn meta(code: &str) -> Option<&'static RuleMeta> {
    ALL.iter()
        .map(|rule| rule.meta())
        .find(|meta| meta.code == code)
}

/// What makes two objects the same object: a cluster never holds two with one identity.
///
/// The version is not part of it, because `apps/v1` and `apps/v1beta2` serve the same
/// objects. A missing namespace is kept apart from every written one, including `default`:
/// where such an object lands depends on how it is applied (`kubectl apply -n`).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Identity<'a> {
    group: &'a str,
    kind: &'a str,
    namespace: Option<&'a str>,
    name: &'a str,
}

impl<'a> Identity<'a> {
    /// `None` when `object` has no usable `apiVersion`, `kind` or `name`. A listed
    /// cluster-scoped kind has no namespace, because the API server ignores the written one.
    fn new(object: Object<'a>) -> Option<Self> {
        let gvk = object.gvk()?;
        Some(Self {
            group: gvk.group,
            kind: gvk.kind,
            namespace: written_namespace(object).filter(|_| !object.is_cluster_scoped()),
            name: object
                .name()?
                .as_str()
                .filter(|name| !name.trim().is_empty())?,
        })
    }
}

/// The `metadata.namespace` of `object`, unless it is blank, which counts as missing.
fn written_namespace(object: Object<'_>) -> Option<&str> {
    object
        .namespace()
        .and_then(Node::as_str)
        .filter(|namespace| !namespace.trim().is_empty())
}

/// "Deployment `web`", or "the Deployment" when it has no usable name.
fn object_subject(object: Object<'_>) -> String {
    let kind = object.kind().and_then(Node::as_str).unwrap_or("object");
    match object.name().and_then(Node::as_str) {
        Some(name) if !name.trim().is_empty() => format!("{kind} `{name}`"),
        _ => format!("the {kind}"),
    }
}

/// "container `web`", or "container" when it has no usable name.
fn container_subject(container: Container<'_>) -> String {
    match container.name().and_then(Node::as_str) {
        Some(name) if !name.trim().is_empty() => format!("container `{name}`"),
        _ => "container".to_owned(),
    }
}

/// Where a finding about a missing setting of `container` points: its `name`, or its
/// first key when it has none.
fn container_range(container: Container<'_>) -> TextRange {
    container
        .name()
        .or_else(|| container.node().entries().next().map(|entry| &entry.key))
        .map_or(container.node().range, |node| node.range)
}

/// The text of `value` when the API server reads it as a string. A number or boolean
/// there is a schema problem that KL1102 owns.
fn string_value(value: &Node) -> Option<&str> {
    value
        .as_scalar()
        .filter(|scalar| scalar.resolve_kubernetes() == ResolvedScalar::String)
        .map(|scalar| scalar.value.as_str())
}
