//! `KL2xxx`: settings that weaken the isolation between a container and its node.

mod custom_selinux_options;
mod dangerous_capability;
mod docker_socket_mount;
mod host_namespace;
mod host_path_volume;
mod host_port;
mod missing_seccomp_profile;
mod privilege_escalation_allowed;
mod privileged_container;
mod probe_or_lifecycle_host;
mod restricted_volume_type;
mod run_as_root;
mod secret_in_env_literal;
mod unconfined_apparmor_profile;
mod unconfined_seccomp_profile;
mod unmasked_proc_mount;
mod unrestricted_capabilities;
mod unsafe_sysctl;
mod user_namespace_proc_mount;
mod windows_host_process;
mod writable_cgroup_mount;
mod writable_root_filesystem;

pub use custom_selinux_options::CustomSelinuxOptions;
pub use dangerous_capability::DangerousCapability;
pub use docker_socket_mount::DockerSocketMount;
pub use host_namespace::HostNamespace;
pub use host_path_volume::HostPathVolume;
pub use host_port::HostPort;
pub use missing_seccomp_profile::MissingSeccompProfile;
pub use privilege_escalation_allowed::PrivilegeEscalationAllowed;
pub use privileged_container::PrivilegedContainer;
pub use probe_or_lifecycle_host::ProbeOrLifecycleHost;
pub use restricted_volume_type::RestrictedVolumeType;
pub use run_as_root::RunAsRoot;
pub use secret_in_env_literal::SecretInEnvLiteral;
pub use unconfined_apparmor_profile::UnconfinedApparmorProfile;
pub use unconfined_seccomp_profile::UnconfinedSeccompProfile;
pub use unmasked_proc_mount::UnmaskedProcMount;
pub use unrestricted_capabilities::UnrestrictedCapabilities;
pub use unsafe_sysctl::UnsafeSysctl;
pub use user_namespace_proc_mount::UserNamespaceProcMount;
pub use windows_host_process::WindowsHostProcess;
pub use writable_cgroup_mount::WritableCgroupMount;
pub use writable_root_filesystem::WritableRootFilesystem;

use kubelint_k8s::{Container, PodSpec};
use kubelint_source::TextRange;
use kubelint_yaml::{Entry, Node};

use crate::rules::correctness::has_placeholder;

use super::{container_range, container_subject, string_value};

/// The capabilities the `baseline` profile allows adding (`check_capabilities_baseline.go` in
/// `k8s.io/pod-security-admission/policy`).
const BASELINE_CAPABILITIES: [&str; 13] = [
    "AUDIT_WRITE",
    "CHOWN",
    "DAC_OVERRIDE",
    "FOWNER",
    "FSETID",
    "KILL",
    "MKNOD",
    "NET_BIND_SERVICE",
    "SETFCAP",
    "SETGID",
    "SETPCAP",
    "SETUID",
    "SYS_CHROOT",
];

/// File names of the container runtime sockets: Docker, cri-dockerd, containerd, CRI-O
/// and Podman.
const RUNTIME_SOCKETS: [&str; 5] = [
    "docker.sock",
    "cri-dockerd.sock",
    "containerd.sock",
    "crio.sock",
    "podman.sock",
];

/// A `hostPath` volume of a pod spec. A `hostPath` that is not a mapping is a schema
/// problem and is skipped.
#[derive(Clone, Copy)]
struct HostPathMount<'a> {
    volume: &'a Node,
    host_path: &'a Entry,
}

impl<'a> HostPathMount<'a> {
    fn all(pod: PodSpec<'a>) -> impl Iterator<Item = Self> {
        pod.volumes().filter_map(|volume| {
            let host_path = volume
                .get_entry("hostPath")
                .filter(|entry| entry.value.as_mapping().is_some())?;
            Some(Self { volume, host_path })
        })
    }

    fn path(self) -> Option<&'a str> {
        self.host_path
            .value
            .get("path")
            .and_then(Node::as_str)
            .filter(|path| !path.is_empty())
    }

    /// The `path` entry, or the `hostPath` key when there is no `path`.
    fn range(self) -> TextRange {
        self.host_path
            .value
            .get_entry("path")
            .map_or(self.host_path.key.range, |entry| {
                entry.key.range.cover(entry.value.range)
            })
    }

    /// The `path`, when it names a container runtime socket.
    fn runtime_socket(self) -> Option<&'a str> {
        self.path().filter(|path| {
            path.trim_end_matches('/')
                .rsplit('/')
                .next()
                .is_some_and(|file| RUNTIME_SOCKETS.contains(&file))
        })
    }
}

/// Each `<field>.type: Unconfined` in the pod's or a container's `securityContext`, with
/// the container (`None` for the pod).
fn unconfined_profiles<'a>(
    pod: PodSpec<'a>,
    field: &'a str,
) -> impl Iterator<Item = (Option<Container<'a>>, &'a Entry)> {
    security_contexts(pod).filter_map(move |(container, context)| {
        let entry = context?.get(field)?.get_entry("type")?;
        (entry.value.as_str() == Some("Unconfined")).then_some((container, entry))
    })
}

/// The pod's `securityContext` and each container's, with the container (`None` for the
/// pod).
fn security_contexts(
    pod: PodSpec<'_>,
) -> impl Iterator<Item = (Option<Container<'_>>, Option<&Node>)> {
    std::iter::once((None, pod.security_context())).chain(
        pod.containers()
            .map(|container| (Some(container), container.security_context())),
    )
}

/// The text of `value` when it is a non-empty string written in full, without a template
/// placeholder. A number or boolean there is a schema problem that other rules own.
fn written_string(value: &Node) -> Option<&str> {
    string_value(value).filter(|text| !text.is_empty() && !has_placeholder(text))
}

/// Whether the pod is a Linux pod by what it writes: no `os`, a null one, or
/// `os.name: linux`. Any other `os` is Windows, a template placeholder or a validation
/// error.
fn runs_linux(pod: PodSpec<'_>) -> bool {
    pod.node().get("os").is_none_or(Node::is_kubernetes_null) || pod.is_linux()
}

/// Whether `node` is absent, null or a mapping. Anything else is a template placeholder or
/// a schema problem.
fn readable(node: Option<&Node>) -> bool {
    node.is_none_or(|node| node.is_kubernetes_null() || node.as_mapping().is_some())
}

/// Each container `securityContext.procMount` other than `Default`, with its container
/// and text. A value that is not a non-empty string written in full is skipped.
fn proc_mounts(pod: PodSpec<'_>) -> impl Iterator<Item = (Container<'_>, &Entry, &str)> {
    pod.containers().filter_map(|container| {
        let entry = container.security_context()?.get_entry("procMount")?;
        let value = written_string(&entry.value).filter(|value| *value != "Default")?;
        Some((container, entry, value))
    })
}

/// "volume `data`", or "volume" when it has no usable name.
fn volume_subject(volume: &Node) -> String {
    match volume.get("name").and_then(Node::as_str) {
        Some(name) if !name.is_empty() => format!("volume `{name}`"),
        _ => "volume".to_owned(),
    }
}

/// "container `web`", or "the pod" for a pod-level setting.
fn setter_subject(container: Option<Container<'_>>) -> String {
    container.map_or_else(|| "the pod".to_owned(), container_subject)
}
