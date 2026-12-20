use kubelint_schema::KubernetesVersion;

use super::InvalidEnumValue;
use crate::testing::{check_fixture, check_fixture_at};

fn version(text: &str) -> KubernetesVersion {
    KubernetesVersion::parse(text).expect("a supported version")
}

#[test]
fn container_restart_policies_are_checked_from_1_35() {
    insta::assert_snapshot!(
        "KL1106@1.34",
        check_fixture_at(&InvalidEnumValue, version("1.34"))
    );
    for newer in ["1.35", "1.36"] {
        assert_eq!(
            check_fixture_at(&InvalidEnumValue, version(newer)),
            check_fixture(&InvalidEnumValue),
            "{newer}"
        );
    }
}
