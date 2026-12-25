use kubelint_schema::{KubernetesVersion, VERSIONS};

use super::UnmaskedProcMount;
use crate::testing::{check_fixture, check_fixture_at};

#[test]
fn every_version_allows_user_namespaces() {
    for text in VERSIONS {
        let version = KubernetesVersion::parse(text).expect("a supported version");
        assert_eq!(
            check_fixture_at(&UnmaskedProcMount, version),
            check_fixture(&UnmaskedProcMount),
            "{text}"
        );
    }
}
