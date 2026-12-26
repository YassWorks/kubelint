use kubelint_schema::KubernetesVersion;

use super::HostNamespace;
use crate::testing::check_fixture_at;

#[test]
fn host_cgroup_namespace_is_reported_from_1_38() {
    let version = KubernetesVersion::parse("1.37").expect("a supported version");
    insta::assert_snapshot!("KL2004@1.37", check_fixture_at(&HostNamespace, version));
}
