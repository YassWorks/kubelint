//! KL2020 `restricted-volume-type`.

use kubelint_diagnostics::Severity;
use kubelint_yaml::{Entry, Node};

use super::volume_subject;
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports what the `restricted` check `restrictedVolumes` adds to `baseline`: a volume
/// of a type outside the allowed list, except `hostPath`, which KL2005 reports.
pub struct RestrictedVolumeType;

static META: RuleMeta = RuleMeta {
    code: "KL2020",
    name: "restricted-volume-type",
    category: Category::Security,
    default_severity: Severity::Warning,
    default_enabled: false,
    fix: None,
    summary: "A volume uses a type that the `restricted` Pod Security Standard forbids.",
    explanation: include_str!("restricted_volume_type.md"),
};

/// The volume types `restricted` allows (`check_restrictedVolumes.go` in
/// `k8s.io/pod-security-admission/policy`).
const ALLOWED: [&str; 9] = [
    "configMap",
    "csi",
    "downwardAPI",
    "emptyDir",
    "ephemeral",
    "image",
    "persistentVolumeClaim",
    "projected",
    "secret",
];

/// The volume types `restricted` forbids, other than `hostPath`.
const RESTRICTED: [&str; 20] = [
    "awsElasticBlockStore",
    "azureDisk",
    "azureFile",
    "cephfs",
    "cinder",
    "fc",
    "flexVolume",
    "flocker",
    "gcePersistentDisk",
    "gitRepo",
    "glusterfs",
    "iscsi",
    "nfs",
    "photonPersistentDisk",
    "portworxVolume",
    "quobyte",
    "rbd",
    "scaleIO",
    "storageos",
    "vsphereVolume",
];

const HELP: &str = "use a `persistentVolumeClaim` bound to a PersistentVolume of this type, or \
                    a `csi` volume";

const HELP_GIT_REPO: &str = "clone the repository into an `emptyDir` volume from an init \
                             container instead";

/// The first restricted type the volume sets, with its entry, unless it also sets an
/// allowed type or `hostPath`. A null source is no source, and one that is not a mapping
/// is a schema problem or a template placeholder.
fn restricted_source(volume: &Node) -> Option<(&'static str, &Entry)> {
    let source = |name: &str| {
        volume
            .get_entry(name)
            .filter(|entry| !entry.value.is_kubernetes_null())
    };
    if ALLOWED
        .iter()
        .chain(&["hostPath"])
        .any(|name| source(name).is_some())
    {
        return None;
    }
    RESTRICTED
        .into_iter()
        .find_map(|name| Some((name, source(name)?)))
        .filter(|(_, entry)| entry.value.as_mapping().is_some())
}

impl Rule for RestrictedVolumeType {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let Some(pod) = cx.object().pod_spec() else {
            return;
        };
        for volume in pod.volumes() {
            let Some((kind, source)) = restricted_source(volume) else {
                continue;
            };
            let message = format!(
                "{} uses the `{kind}` volume type, which `restricted` does not allow",
                volume_subject(volume)
            );
            let help = if kind == "gitRepo" {
                HELP_GIT_REPO
            } else {
                HELP
            };
            cx.report(cx.diagnostic(source.key.range, message).with_help(help));
        }
    }
}
