use kubelint_schema::KubernetesVersion;

use super::formats::OwnFormat;
use super::spec_names::SpecName;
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

/// The reason and help `format` gives for `name`, or `None` when it is valid.
fn own(format: OwnFormat, name: &str) -> Option<(String, Option<String>)> {
    format
        .check(name)
        .err()
        .map(|invalid| (invalid.reason, invalid.help))
}

#[test]
fn ip_addresses() {
    for name in ["10.0.0.1", "::", "1:0:0:2::3", "1:0:2:3:4:5:6:7"] {
        assert_eq!(own(OwnFormat::IpAddress, name), None, "{name}");
    }
    let leading_zeros = "remove the leading zeros from each part of the address";
    let not_an_address =
        "use the IP address the object stands for, such as `10.96.0.10` or `2001:db8::a`";
    let cases = [
        ("010.0.0.1", "must not have leading zeros", leading_zeros),
        (
            "::ffff:010.0.0.1",
            "must not have leading zeros",
            leading_zeros,
        ),
        ("10.0.0.", "must be an IPv4 or IPv6 address", not_an_address),
        (
            "fe80::1%eth0",
            "must be an IPv4 or IPv6 address",
            not_an_address,
        ),
        (
            "::ffff:10.0.0.1",
            "must not be an IPv4-mapped IPv6 address",
            "write the address as `10.0.0.1`",
        ),
        (
            "2001:DB8:0::1",
            "must be written in canonical form",
            "write the address as `2001:db8::1`",
        ),
        (
            "1:0:0:2:0:0:3:4",
            "must be written in canonical form",
            "write the address as `1::2:0:0:3:4`",
        ),
        (
            "::10.0.0.1",
            "must be written in canonical form",
            "write the address as `::a00:1`",
        ),
    ];
    for (name, reason, help) in cases {
        assert_eq!(
            own(OwnFormat::IpAddress, name),
            Some((reason.to_owned(), Some(help.to_owned()))),
            "{name}"
        );
    }
}

#[test]
fn group_resources() {
    let long_group = format!("{}.pods", "a".repeat(250));
    for name in [
        "core.pods",
        "flowcontrol.apiserver.k8s.io.flowschemas",
        &long_group,
    ] {
        assert_eq!(own(OwnFormat::GroupResource, name), None, "{name}");
    }
    for name in [
        "pods",
        ".pods",
        "apps.",
        "Apps.pods",
        "apps.1a",
        "apps.Pods",
    ] {
        assert!(own(OwnFormat::GroupResource, name).is_some(), "{name}");
    }
    let (reason, _) = own(
        OwnFormat::GroupResource,
        &format!("apps.{}", "a".repeat(64)),
    )
    .expect("a resource of 64 characters");
    assert_eq!(
        reason,
        "the resource after the last `.` must be no more than 63 characters"
    );
}

#[test]
fn config_map_keys() {
    for name in ["Cand_1", ".a", "a..b", "cand-", &"a".repeat(253)] {
        assert_eq!(own(OwnFormat::ConfigMapKey, name), None, "{name}");
    }
    let cases = [
        ("a:b", "must contain only letters, digits, `-`, `_` and `.`"),
        ("é", "must contain only letters, digits, `-`, `_` and `.`"),
        (".", "may not be `.`"),
        ("..", "may not be `..`"),
        ("..a", "may not start with `..`"),
        (&"a".repeat(254), "must be no more than 253 characters"),
    ];
    for (name, reason) in cases {
        let found = own(OwnFormat::ConfigMapKey, name).map(|(reason, _)| reason);
        assert_eq!(found.as_deref(), Some(reason), "{name}");
    }
}

#[test]
fn own_format_prefixes() {
    let rule = |format, generated| NameRule {
        generated,
        ..NameRule::of(NameFormat::Own(format))
    };
    let storage = rule(OwnFormat::GroupResource, true);
    let long = format!("{}.pods", "a".repeat(58));
    assert!(rule(OwnFormat::GroupResource, false).check(&long).is_ok());
    assert_eq!(
        storage.check(&long).map_err(|invalid| invalid.reason),
        Err(
            "the name the server generates from its first 58 characters and 5 random ones \
             must have the form `<group>.<resource>`"
                .to_owned()
        )
    );
    assert!(storage.check("apps.d").is_ok());
    assert!(rule(OwnFormat::ConfigMapKey, true).check("cand-").is_ok());
}

#[test]
fn spec_names() {
    let api = SpecName::ApiService {
        version: "v1beta1",
        group: "example.com",
    };
    let legacy = SpecName::ApiService {
        version: "v1",
        group: "",
    };
    let bundle = SpecName::SignerPrefixed {
        signer: "example.com/mysigner",
    };
    let cases = [
        (api, "v1beta1.example.com", false, false, true),
        (api, "v1.example.com", false, false, false),
        (api, "v1beta1.example.com", true, false, true),
        (api, "v1beta1.example.com", true, true, false),
        (api, "v1-", true, false, false),
        (legacy, "v1.", false, false, true),
        (legacy, "v1", false, false, false),
        (bundle, "example.com:mysigner:b1", false, false, true),
        (bundle, "example.com:mysigner:b-", true, true, true),
        (bundle, "example.com:mysigner:a.-", true, false, true),
        (bundle, "example.com:mysigner:a.-", true, true, false),
        (bundle, "example.com:mysigner:-", true, false, false),
        (bundle, "example.com:mysigner:", false, false, false),
        (bundle, "example.com:mysigner:B", false, false, false),
        (bundle, "example.com/mysigner:b1", false, false, false),
        (SpecName::Unknown, "Any_Name", false, false, true),
    ];
    for (spec, text, prefix, generated, ok) in cases {
        assert_eq!(
            spec.check(text, prefix, generated).is_ok(),
            ok,
            "{text} {prefix} {generated}"
        );
    }
    let long_signer = format!("{}:", "a".repeat(60));
    let long = SpecName::SignerPrefixed {
        signer: &long_signer[..60],
    };
    assert!(long.check(&format!("{long_signer}b"), true, false).is_ok());
    assert!(long.check(&format!("{long_signer}b"), true, true).is_err());
}
