use kubelint_schema::KubernetesVersion;

use super::InvalidTypeField;
use crate::testing::check_fixture_at;

#[test]
fn kinds_come_from_the_selected_version() {
    let version = KubernetesVersion::parse("1.35").expect("a supported version");
    insta::assert_snapshot!("KL1016@1.35", check_fixture_at(&InvalidTypeField, version));
}
