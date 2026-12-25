use std::collections::{BTreeSet, HashSet};

use kubelint_k8s::{GroupVersion, GroupVersionKind};

use super::{
    DEPRECATED, PRERELEASE_DEPRECATED, PRERELEASE_REMOVED, REMOVED, breaks, deprecation,
    deprecation_at, prerelease_deprecated, removal, stability,
};
use crate::{KubernetesVersion, Schema, Shape, VERSIONS};

fn gvk<'a>(api_version: &'a str, kind: &'a str) -> GroupVersionKind<'a> {
    GroupVersionKind::new(
        GroupVersion::parse(api_version).expect("the tests use valid versions"),
        kind,
    )
}

#[test]
fn removed_kinds_are_absent_and_replacements_present() {
    for version in VERSIONS
        .iter()
        .filter_map(|version| KubernetesVersion::parse(version))
    {
        let schema = Schema::embedded(version);
        for row in REMOVED {
            if row.removed_in > version.minor() {
                continue;
            }
            for &kind in row.kinds {
                assert!(
                    schema.lookup(gvk(row.api_version, kind)).is_none(),
                    "{version} has {} {kind}",
                    row.api_version
                );
                if let Some(replacement) = row.replacement {
                    assert!(
                        schema.lookup(gvk(replacement, kind)).is_some(),
                        "{version} lacks {replacement} {kind}"
                    );
                }
            }
        }
    }
}

#[test]
fn each_kind_is_listed_once() {
    let mut rows: Vec<(&str, &str)> = REMOVED
        .iter()
        .flat_map(|row| row.kinds.iter().map(|&kind| (row.api_version, kind)))
        .chain(
            PRERELEASE_REMOVED
                .iter()
                .flat_map(|row| row.kinds.iter().map(|&kind| (row.api_version, kind))),
        )
        .collect();
    let count = rows.len();
    rows.sort_unstable();
    rows.dedup();
    assert_eq!(rows.len(), count);
}

#[test]
fn a_kind_without_replacement_has_no_changed_fields() {
    for row in REMOVED {
        assert!(row.replacement.is_some() || !row.fields_changed);
    }
}

#[test]
fn lookup_matches_as_written() {
    let latest = KubernetesVersion::LATEST;
    let psp = removal(gvk("policy/v1beta1", "PodSecurityPolicy"), latest);
    assert_eq!(psp.map(|removed| removed.replacement), Some(None));
    assert!(removal(gvk("apps/v1beta2", "Deployment"), latest).is_some_and(|r| r.fields_changed));
    assert!(removal(gvk("batch/v1beta1", "CronJob"), latest).is_some_and(|r| !r.fields_changed));
    for (api_version, kind) in [
        ("apps/v1", "Deployment"),
        ("Apps/v1beta2", "Deployment"),
        ("apps/v1beta2", "deployment"),
        ("example.com/v1beta1", "Ingress"),
        ("storage.k8s.io/v1", "VolumeAttributesClass"),
    ] {
        assert_eq!(
            removal(gvk(api_version, kind), latest),
            None,
            "{api_version} {kind}"
        );
    }
}

#[test]
fn deprecated_kinds_and_their_replacements_are_present() {
    for version in VERSIONS
        .iter()
        .filter_map(|version| KubernetesVersion::parse(version))
    {
        let schema = Schema::embedded(version);
        for row in DEPRECATED {
            if row.deprecated_in > version.minor() {
                continue;
            }
            let replacement = gvk(row.replacement_api_version, row.replacement_kind);
            assert!(schema.lookup(gvk(row.api_version, row.kind)).is_some());
            assert!(schema.lookup(replacement).is_some());
            assert!(removal(gvk(row.api_version, row.kind), version).is_none());
        }
    }
}

#[test]
fn deprecation_lookup() {
    let latest = KubernetesVersion::LATEST;
    assert!(deprecation(gvk("v1", "Endpoints"), latest).is_some());
    assert!(deprecation_at(gvk("v1", "Endpoints"), 33).is_some());
    assert_eq!(deprecation_at(gvk("v1", "Endpoints"), 32), None);
    for (api_version, kind) in [
        ("discovery.k8s.io/v1", "EndpointSlice"),
        ("example.com/v1", "Endpoints"),
        ("v1", "endpoints"),
    ] {
        assert_eq!(
            deprecation(gvk(api_version, kind), latest),
            None,
            "{api_version} {kind}"
        );
    }
}

fn window() -> Vec<KubernetesVersion> {
    VERSIONS
        .iter()
        .filter_map(|version| KubernetesVersion::parse(version))
        .collect()
}

fn lists(api_version: &str, kinds: &[&str], gvk: GroupVersionKind<'_>) -> bool {
    GroupVersion::parse(api_version) == Some(gvk.group_version()) && kinds.contains(&gvk.kind)
}

/// The resource kinds that one version of the window has and the next lacks, leaving
/// out lists, the meta kinds every group version registers (`DeleteOptions`) and the
/// removals of the deprecation guide.
fn kinds_gone_from_the_window() -> BTreeSet<(String, String, u32)> {
    let mut gone = BTreeSet::new();
    for pair in window().windows(2) {
        let (old, new) = (Schema::embedded(pair[0]), Schema::embedded(pair[1]));
        for ((group, version, kind), id) in old.kinds() {
            let gvk = GroupVersionKind::new(GroupVersion { group, version }, kind);
            if new.lookup(gvk).is_none()
                && !REMOVED
                    .iter()
                    .any(|row| lists(row.api_version, row.kinds, gvk))
                && !kind.ends_with("List")
                && !old.definition(id).name.starts_with("io.k8s.apimachinery.")
            {
                let api_version = gvk.group_version().to_string();
                gone.insert((api_version, kind.to_owned(), pair[1].minor()));
            }
        }
    }
    gone
}

#[test]
fn prerelease_removals_are_the_kinds_gone_from_the_window() {
    let first = window()[0].minor();
    let listed: BTreeSet<(String, String, u32)> = PRERELEASE_REMOVED
        .iter()
        .filter(|row| row.removed_in > first)
        .flat_map(|row| {
            row.kinds
                .iter()
                .map(|&kind| (row.api_version.to_owned(), kind.to_owned(), row.removed_in))
        })
        .collect();
    assert_eq!(listed, kinds_gone_from_the_window());
}

#[test]
fn prerelease_removals_have_a_replacement_in_each_later_version() {
    for version in window() {
        for row in PRERELEASE_REMOVED {
            for &kind in row.kinds {
                let removed = removal(gvk(row.api_version, kind), version);
                if row.removed_in > version.minor() {
                    assert_eq!(removed, None, "{version} {} {kind}", row.api_version);
                    continue;
                }
                let replacement = removed
                    .and_then(|removed| removed.replacement)
                    .unwrap_or_else(|| panic!("{version} {} {kind}", row.api_version));
                let replaced = GroupVersionKind::new(replacement, kind);
                assert!(Schema::embedded(version).lookup(replaced).is_some());
            }
        }
    }
}

#[test]
fn prerelease_replacement_depends_on_the_version() {
    let at = |minor: &str, api_version, kind| {
        let version = KubernetesVersion::parse(minor).expect("in the window");
        removal(gvk(api_version, kind), version).map(|removed| {
            (
                removed.replacement.map(|r| r.to_string()),
                removed.fields_changed,
            )
        })
    };
    let some = |api_version: &str, changed| Some((Some(api_version.to_owned()), changed));
    let workload = "scheduling.k8s.io/v1alpha1";
    assert_eq!(at("1.35", workload, "Workload"), None);
    assert_eq!(
        at("1.36", workload, "Workload"),
        some("scheduling.k8s.io/v1alpha2", true)
    );
    assert_eq!(
        at("1.37", workload, "Workload"),
        some("scheduling.k8s.io/v1beta1", true)
    );
    let request = "certificates.k8s.io/v1alpha1";
    let request_at = |minor| at(minor, request, "PodCertificateRequest");
    assert_eq!(
        request_at("1.35"),
        some("certificates.k8s.io/v1beta1", true)
    );
    assert_eq!(request_at("1.37"), some("certificates.k8s.io/v1", true));
    let cidr = "networking.k8s.io/v1beta1";
    assert_eq!(at("1.36", cidr, "ServiceCIDR"), None);
    assert_eq!(
        at("1.37", cidr, "ServiceCIDR"),
        some("networking.k8s.io/v1", false)
    );
    let device = "resource.k8s.io/v1beta1";
    assert_eq!(at("1.37", device, "DeviceClass"), None);
    assert_eq!(
        at("1.38", device, "DeviceClass"),
        some("resource.k8s.io/v1", false)
    );
    assert_eq!(
        at("1.38", device, "ResourceClaim"),
        some("resource.k8s.io/v1", true)
    );
}

#[test]
fn stability_orders_versions_like_kubernetes() {
    let mut versions = [
        "v1alpha1", "v1beta1", "v2beta1", "v1", "v1beta2", "v2", "v1alpha2",
    ];
    versions.sort_by_key(|version| stability(version));
    assert_eq!(
        versions,
        [
            "v1alpha1", "v1alpha2", "v1beta1", "v1beta2", "v2beta1", "v1", "v2"
        ]
    );
}

#[test]
fn a_recursive_definition_does_not_break_itself() {
    let schema = Schema::embedded(KubernetesVersion::LATEST);
    let crd = schema
        .lookup(gvk("apiextensions.k8s.io/v1", "CustomResourceDefinition"))
        .expect("every version has CustomResourceDefinition");
    let shape = Shape::Ref(crd);
    assert!(!breaks(schema, &shape, schema, &shape, &mut HashSet::new()));
}

fn gvk_in<'a>(gvk: GroupVersionKind<'a>, version: &'a str) -> GroupVersionKind<'a> {
    GroupVersionKind { version, ..gvk }
}

#[test]
fn prerelease_deprecations_have_a_more_stable_replacement() {
    for version in window() {
        let schema = Schema::embedded(version);
        for row in PRERELEASE_DEPRECATED {
            for &kind in row.kinds {
                let deprecated = gvk(row.api_version, kind);
                let found = deprecation(deprecated, version);
                let served = schema.lookup(deprecated).is_some();
                if row.deprecated_in > version.minor() || !served {
                    assert_eq!(found, None, "{version} {deprecated}");
                    continue;
                }
                let found = found.unwrap_or_else(|| panic!("{version} {deprecated}"));
                assert!(found.version_only);
                let newer = schema.versions_of(deprecated.group, kind).any(|other| {
                    stability(other) > stability(deprecated.version)
                        && !prerelease_deprecated(gvk_in(deprecated, other), version.minor())
                });
                assert_eq!(found.replacement.is_some(), newer, "{version} {deprecated}");
                if let Some(replacement) = found.replacement {
                    assert_eq!(replacement.kind, kind);
                    assert!(stability(replacement.version) > stability(deprecated.version));
                    assert!(schema.lookup(replacement).is_some());
                }
                assert_eq!(removal(deprecated, version), None);
            }
        }
    }
}

#[test]
fn each_prerelease_deprecation_is_in_the_window() {
    for row in PRERELEASE_DEPRECATED {
        for &kind in row.kinds {
            let deprecated = gvk(row.api_version, kind);
            assert!(
                window()
                    .into_iter()
                    .any(|version| Schema::embedded(version).lookup(deprecated).is_some()),
                "{deprecated}"
            );
        }
    }
}

#[test]
fn prerelease_deprecation_depends_on_the_version() {
    let at = |minor: &str, api_version, kind| {
        let version = KubernetesVersion::parse(minor).expect("in the window");
        deprecation(gvk(api_version, kind), version).map(|deprecated| {
            (
                deprecated
                    .replacement
                    .map(|r| r.group_version().to_string()),
                deprecated.fields_changed,
            )
        })
    };
    let some = |api_version: &str, changed| Some((Some(api_version.to_owned()), changed));
    let device = "resource.k8s.io/v1beta1";
    assert_eq!(
        at("1.35", device, "DeviceClass"),
        some("resource.k8s.io/v1", false)
    );
    assert_eq!(at("1.38", device, "DeviceClass"), None);
    let cidr = "networking.k8s.io/v1beta1";
    assert_eq!(
        at("1.36", cidr, "ServiceCIDR"),
        some("networking.k8s.io/v1", false)
    );
    assert_eq!(at("1.37", cidr, "ServiceCIDR"), None);
    let lease = "coordination.k8s.io/v1alpha2";
    assert_eq!(
        at("1.35", lease, "LeaseCandidate"),
        some("coordination.k8s.io/v1beta1", false)
    );
    assert_eq!(at("1.37", lease, "LeaseCandidate"), Some((None, false)));
    let newest = "coordination.k8s.io/v1beta1";
    assert_eq!(at("1.35", newest, "LeaseCandidate"), None);
    assert_eq!(at("1.37", newest, "LeaseCandidate"), Some((None, false)));
    assert_eq!(
        at("1.35", device, "ResourceClaim"),
        some("resource.k8s.io/v1", true)
    );
}
