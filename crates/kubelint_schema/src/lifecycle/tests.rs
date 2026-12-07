use kubelint_k8s::{GroupVersion, GroupVersionKind};

use super::{DEPRECATED, REMOVED, deprecation, deprecation_at, removal};
use crate::{KubernetesVersion, Schema, VERSIONS};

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
            if row.removal.removed_in > version.minor() {
                continue;
            }
            for &kind in row.kinds {
                assert!(
                    schema.lookup(gvk(row.api_version, kind)).is_none(),
                    "{version} has {} {kind}",
                    row.api_version
                );
                if let Some(replacement) = row.removal.replacement {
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
        .collect();
    let count = rows.len();
    rows.sort_unstable();
    rows.dedup();
    assert_eq!(rows.len(), count);
}

#[test]
fn a_kind_without_replacement_has_no_changed_fields() {
    for row in REMOVED {
        assert!(row.removal.replacement.is_some() || !row.removal.fields_changed);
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
        ("storage.k8s.io/v1beta1", "VolumeAttributesClass"),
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
            let deprecated = row.deprecation;
            if deprecated.deprecated_in > version.minor() {
                continue;
            }
            let replacement = gvk(
                deprecated.replacement_api_version,
                deprecated.replacement_kind,
            );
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
