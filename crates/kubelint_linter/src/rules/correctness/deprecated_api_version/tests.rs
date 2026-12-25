use kubelint_schema::KubernetesVersion;

use super::DeprecatedApiVersion;
use crate::testing::check_fixture_at;

#[test]
fn resource_v1beta1_is_deprecated_up_to_1_37() {
    let version = KubernetesVersion::parse("1.37").expect("a supported version");
    insta::assert_snapshot!(
        "KL1105@1.37",
        check_fixture_at(&DeprecatedApiVersion, version)
    );
}
