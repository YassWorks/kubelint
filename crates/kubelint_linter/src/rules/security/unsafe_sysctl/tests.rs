use kubelint_schema::KubernetesVersion;

use super::UnsafeSysctl;
use crate::testing::{check_fixture, check_fixture_at};

fn version(text: &str) -> KubernetesVersion {
    KubernetesVersion::parse(text).expect("a supported version")
}

#[test]
fn the_allowed_list_follows_the_version() {
    insta::assert_snapshot!(
        "KL2013@1.35",
        check_fixture_at(&UnsafeSysctl, version("1.35"))
    );
    assert_eq!(
        check_fixture_at(&UnsafeSysctl, version("1.36")),
        check_fixture_at(&UnsafeSysctl, version("1.35"))
    );
    assert_eq!(
        check_fixture_at(&UnsafeSysctl, version("1.37")),
        check_fixture(&UnsafeSysctl)
    );
}
