use kubelint_schema::KubernetesVersion;

use super::RequestLimitMismatch;
use crate::testing::check_fixture_at;

#[test]
fn init_container_limits_are_compared_from_1_38() {
    let version = KubernetesVersion::parse("1.37").expect("a supported version");
    insta::assert_snapshot!(
        "KL1013@1.37",
        check_fixture_at(&RequestLimitMismatch, version)
    );
}
