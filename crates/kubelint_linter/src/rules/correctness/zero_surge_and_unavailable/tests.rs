use kubelint_schema::KubernetesVersion;

use super::ZeroSurgeAndUnavailable;
use crate::testing::check_fixture_at;

#[test]
fn stateful_sets_are_checked_from_1_37() {
    let version = KubernetesVersion::parse("1.36").expect("a supported version");
    insta::assert_snapshot!(
        "KL1014@1.36",
        check_fixture_at(&ZeroSurgeAndUnavailable, version)
    );
}
