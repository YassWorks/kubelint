use kubelint_schema::{KubernetesVersion, VERSIONS};

use super::InvalidEnumValue;
use crate::testing::{check_fixture, check_fixture_at};

#[test]
fn every_version_checks_container_restart_policies() {
    for text in VERSIONS {
        let version = KubernetesVersion::parse(text).expect("a supported version");
        assert_eq!(
            check_fixture_at(&InvalidEnumValue, version),
            check_fixture(&InvalidEnumValue),
            "{text}"
        );
    }
}
