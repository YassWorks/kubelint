use kubelint_schema::KubernetesVersion;

use super::UnmaskedProcMount;
use crate::testing::{check_fixture, check_fixture_at};

fn version(text: &str) -> KubernetesVersion {
    KubernetesVersion::parse(text).expect("a supported version")
}

#[test]
fn user_namespaces_are_allowed_from_1_35() {
    insta::assert_snapshot!(
        "KL2017@1.34",
        check_fixture_at(&UnmaskedProcMount, version("1.34"))
    );
    for newer in ["1.35", "1.36", "1.37"] {
        assert_eq!(
            check_fixture_at(&UnmaskedProcMount, version(newer)),
            check_fixture(&UnmaskedProcMount),
            "{newer}"
        );
    }
}
