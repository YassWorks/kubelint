use kubelint_schema::KubernetesVersion;

use super::formats::{
    canonical_ip_address, check_config_map_key, check_group_resource, check_ip_address,
};
use super::{InvalidObjectName, NameFormat, NameRule, mask_trailing_dash, suggestion};
use crate::testing::{check_fixture, check_fixture_at};

fn version(text: &str) -> KubernetesVersion {
    KubernetesVersion::parse(text).expect("a supported version")
}

#[test]
fn service_and_replication_controller_names_follow_the_version() {
    insta::assert_snapshot!(
        "KL1008@1.35",
        check_fixture_at(&InvalidObjectName, version("1.35"))
    );
    assert_eq!(
        check_fixture_at(&InvalidObjectName, version("1.36")),
        check_fixture(&InvalidObjectName)
    );
}

#[test]
fn suggestions() {
    let cases = [
        ("My_App", NameFormat::Subdomain, Some("my-app")),
        ("web.", NameFormat::Subdomain, Some("web")),
        ("a__.b", NameFormat::Subdomain, Some("a.b")),
        ("api.v2", NameFormat::Label, Some("api-v2")),
        ("Web Server", NameFormat::Dns1035, Some("web-server")),
        ("1web", NameFormat::Dns1035, None),
        ("café", NameFormat::Dns1035, None),
        ("___", NameFormat::Subdomain, None),
        ("a/b", NameFormat::PathSegment, None),
    ];
    for (name, format, expected) in cases {
        assert_eq!(suggestion(name, format).as_deref(), expected, "{name}");
    }
    let long = "a".repeat(70);
    assert_eq!(suggestion(&long, NameFormat::Label), Some("a".repeat(63)));
}

#[test]
fn trailing_dash_is_masked() {
    let cases = [
        ("a-", "a"),
        ("ab-", "aa"),
        ("a.-", "aa"),
        ("-", "-"),
        ("a", "a"),
        ("é-", "é-"),
    ];
    for (input, expected) in cases {
        assert_eq!(mask_trailing_dash(input), expected, "{input}");
    }
}

#[test]
fn prefixes() {
    let prefix = |format, generated, max_len| NameRule {
        prefix: true,
        generated,
        max_len,
        ..NameRule::of(format)
    };
    let label = prefix(NameFormat::Label, true, None);
    let subdomain = prefix(NameFormat::Subdomain, true, None);
    let cron = prefix(NameFormat::Subdomain, true, Some(47));
    let with_name = prefix(NameFormat::Subdomain, false, None);
    let cases = [
        (label, "web-", true),
        (label, "a.b-", false),
        (label, "-", false),
        (subdomain, "a.-", false),
        (subdomain, "a.b-", true),
        (with_name, "a.-", true),
        (with_name, "Bad_Gen-", false),
        (label, &format!("{}-", "a".repeat(63)), true),
        (label, &format!("{}-", "a".repeat(64)), false),
        (cron, &"a".repeat(47), true),
        (cron, &"a".repeat(48), false),
        (cron, &format!("{}-", "a".repeat(47)), false),
        (with_name, &"a".repeat(60), true),
    ];
    for (rule, text, ok) in cases {
        assert_eq!(rule.check(text).is_ok(), ok, "{text}");
    }
    assert!(NameRule::of(NameFormat::Label).check("web-").is_err());
}

#[test]
fn ip_addresses() {
    let cases = [
        ("10.0.0.1", Ok(())),
        ("::", Ok(())),
        ("1:0:0:2::3", Ok(())),
        ("1:0:2:3:4:5:6:7", Ok(())),
        ("010.0.0.1", Err("must not have leading zeros")),
        ("10.0.0.", Err("must be an IPv4 or IPv6 address")),
        ("fe80::1%eth0", Err("must be an IPv4 or IPv6 address")),
        (
            "::ffff:10.0.0.1",
            Err("must not be an IPv4-mapped IPv6 address"),
        ),
        ("2001:DB8::1", Err("must be written in canonical form")),
        ("1::2:3:4:5:6:7", Err("must be written in canonical form")),
        ("::10.0.0.1", Err("must be written in canonical form")),
    ];
    for (name, expected) in cases {
        assert_eq!(
            check_ip_address(name),
            expected.map_err(str::to_owned),
            "{name}"
        );
    }
    let canonical = [
        ("2001:DB8:0::1", "2001:db8::1"),
        ("1:0:0:2:0:0:3:4", "1::2:0:0:3:4"),
        ("::ffff:a00:1", "10.0.0.1"),
    ];
    for (name, expected) in canonical {
        assert_eq!(
            canonical_ip_address(name).as_deref(),
            Some(expected),
            "{name}"
        );
    }
    assert_eq!(canonical_ip_address("web"), None);
}

#[test]
fn group_resources() {
    assert!(check_group_resource("core.pods").is_ok());
    assert!(check_group_resource("flowcontrol.apiserver.k8s.io.flowschemas").is_ok());
    assert!(check_group_resource(&format!("{}.pods", "a".repeat(250))).is_ok());
    for name in [
        "pods",
        ".pods",
        "apps.",
        "Apps.pods",
        "apps.1a",
        "apps.Pods",
    ] {
        assert!(check_group_resource(name).is_err(), "{name}");
    }
    assert_eq!(
        check_group_resource(&format!("apps.{}", "a".repeat(64))),
        Err("the resource after the last `.` must be no more than 63 characters".to_owned())
    );
}

#[test]
fn config_map_keys() {
    for name in ["Cand_1", ".a", "a..b", &"a".repeat(253)] {
        assert!(check_config_map_key(name).is_ok(), "{name}");
    }
    let cases = [
        ("a:b", "must contain only letters, digits, `-`, `_` and `.`"),
        ("é", "must contain only letters, digits, `-`, `_` and `.`"),
        (".", "may not be `.`"),
        ("..", "may not be `..`"),
        ("..a", "may not start with `..`"),
    ];
    for (name, expected) in cases {
        assert_eq!(
            check_config_map_key(name),
            Err(expected.to_owned()),
            "{name}"
        );
    }
    assert!(check_config_map_key(&"a".repeat(254)).is_err());
}
