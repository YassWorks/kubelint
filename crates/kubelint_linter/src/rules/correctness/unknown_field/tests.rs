use kubelint_schema::KubernetesVersion;

use super::UnknownField;
use crate::testing::{check_fixture, check_fixture_at};

fn version(text: &str) -> KubernetesVersion {
    KubernetesVersion::parse(text).expect("a supported version")
}

#[test]
fn fields_follow_the_version() {
    let older = check_fixture_at(&UnknownField, version("1.35"));
    assert_eq!(
        older,
        check_fixture_at(&UnknownField, version("1.34")).replace("1.34", "1.35")
    );
    insta::assert_snapshot!("KL1101@1.35", older);
    assert_eq!(
        check_fixture_at(&UnknownField, version("1.36")).replace("1.36", "1.37"),
        check_fixture(&UnknownField)
    );
}
