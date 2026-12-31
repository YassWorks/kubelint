use kubelint_diagnostics::{Applicability, Edit, Fix, Severity};
use kubelint_linter::{Category, ObjectContext, Rule, RuleMeta};
use kubelint_schema::{KubernetesVersion, VERSIONS};
use kubelint_yaml::ScalarStyle;
use xtask::e2e::{self, CHECKS, Case, Outcome};

const FIXTURE: &str = include_str!("../resources/test/e2e/KL2001.yaml");
const SEPARATOR_FIXTURE: &str = include_str!("../resources/test/e2e/KL0001.yaml");
const FIXES_FIXTURE: &str = include_str!("../resources/test/e2e/fixes.yaml");
const CUSTOM_FIXTURE: &str = include_str!("../resources/test/e2e/custom.yaml");
const CUSTOM_CASE_FIXTURE: &str = include_str!("../resources/test/e2e/custom-case.yaml");

fn version(text: &str) -> KubernetesVersion {
    KubernetesVersion::parse(text).expect("a supported version")
}

fn cases(text: &str) -> Vec<Case> {
    let rule = e2e::rule("KL2001").expect("KL2001 exists");
    e2e::cases(rule, FIXTURE.as_bytes(), version(text)).expect("valid markers")
}

#[test]
fn splits_a_fixture_into_cases_with_their_verdict() {
    let cases = cases("1.38");
    let summary: Vec<_> = cases
        .iter()
        .map(|case| {
            (
                case.line,
                case.reported,
                case.skip.as_deref(),
                case.namespaces
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            (1, true, None, vec!["team-a"]),
            (11, false, Some("a custom resource"), vec![]),
            (18, false, None, vec![]),
            (28, false, None, vec!["team-b"]),
        ]
    );
    assert!(
        cases[1]
            .text
            .starts_with("# Not reported, skipped on every version.\n")
    );
    assert!(cases[0].text.ends_with("privileged: true}}\n"));
}

#[test]
fn a_finding_on_a_separator_belongs_to_the_case_above() {
    let rule = e2e::rule("KL0001").expect("KL0001 exists");
    let cases = e2e::cases(
        rule,
        SEPARATOR_FIXTURE.as_bytes(),
        KubernetesVersion::LATEST,
    )
    .expect("valid markers");
    let reported: Vec<_> = cases.iter().map(|case| case.reported).collect();
    assert_eq!(reported, [true, false]);
}

#[test]
fn a_version_marker_skips_only_that_version() {
    assert_eq!(cases("1.35")[2].skip.as_deref(), Some("differs on 1.35"));
    assert_eq!(cases("1.36")[2].skip, None);
}

#[test]
fn defines_each_custom_kind_that_a_checked_case_uses() {
    let rule = e2e::rule("KL2001").expect("KL2001 exists");
    for version in ["1.35", "1.38"] {
        let cases = e2e::cases(rule, CUSTOM_FIXTURE.as_bytes(), self::version(version))
            .expect("valid markers");
        let definitions = serde_json::Value::Array(e2e::definitions(&cases).expect("distinct"));
        insta::assert_snapshot!(
            format!("custom_kinds_{version}"),
            serde_json::to_string_pretty(&definitions).expect("JSON values serialize")
        );
    }
}

#[test]
fn rejects_custom_kinds_that_differ_only_in_case() {
    let rule = e2e::rule("KL2001").expect("KL2001 exists");
    let cases = e2e::cases(
        rule,
        CUSTOM_CASE_FIXTURE.as_bytes(),
        KubernetesVersion::LATEST,
    )
    .expect("valid markers");
    assert_eq!(
        e2e::definitions(&cases).err().as_deref(),
        Some("the example.com kinds `Widget` and `widget` differ only in case")
    );
}

#[test]
fn rejects_markers_without_a_reason_or_with_an_unknown_version() {
    let rule = e2e::rule("KL2001").expect("KL2001 exists");
    let latest = KubernetesVersion::LATEST;
    for (text, error) in [
        (
            "# e2e-skip 1.73: old\na: 1\n",
            "line 1: kubelint has no schema for 1.73",
        ),
        (
            "a: 1\n# e2e-skip no colon\n",
            "line 2: write `# e2e-skip: <reason>`",
        ),
        (
            "# e2e-skip:\na: 1\n",
            "line 1: write `# e2e-skip: <reason>`",
        ),
    ] {
        assert_eq!(
            e2e::cases(rule, text.as_bytes(), latest).err().as_deref(),
            Some(error)
        );
    }
}

const BEFORE: Option<&str> =
    Some("the server rejected the case before it checked the rule's field");
const NON_ROOT: &str = r#"Warning: would violate PodSecurity "restricted:latest": runAsNonRoot != true (pod or container "a" must set securityContext.runAsNonRoot=true)"#;
const SECCOMP: &str = r#"Warning: would violate PodSecurity "restricted:latest": seccompProfile (pod or container "a" must set securityContext.seccompProfile.type)"#;
const FORBIDDEN: &str = r#"pods "a" is forbidden: violates PodSecurity "restricted:latest": seccompProfile (x), runAsUser=0 (container "a" must not set runAsUser=0)"#;
const NAMELESS: &str = r#"The Pod "a" is invalid: spec.containers[0].name: Required value"#;
const QUANTITY: &str = r#"Pod in version "v1" cannot be handled as a Pod: quantities must match the regular expression '^x$'"#;
const NEGATIVE_STORAGE: &str = r#"PersistentVolumeClaim "data" is invalid: spec.resources[storage]: Invalid value: "-10Gi": must be greater than zero"#;
const ZERO_STORAGE: &str = r#"PersistentVolumeClaim "data" is invalid: spec.resources[storage]: Invalid value: "0": must be greater than zero"#;
const ARRAY: &str = r#"Pod in version "v1" cannot be handled as a Pod: json: cannot unmarshal array into Go struct field Container.spec.containers.name of type string"#;
const ENV_NAME: &str = r#"Pod in version "v1" cannot be handled as a Pod: json: cannot unmarshal bool into Go struct field EnvVar.spec.containers.env.name of type string"#;
const ENV_VALUE: &str = r#"Pod in version "v1" cannot be handled as a Pod: json: cannot unmarshal number into Go struct field EnvVar.spec.containers.env.value of type string"#;
const DUPLICATE: &str =
    r#"The Pod "a" is invalid: spec.initContainers[12].name: Duplicate value: "a""#;
const DUPLICATE_VOLUME: &str =
    r#"The Pod "a" is invalid: spec.volumes[1].name: Duplicate value: "a""#;
const DUPLICATE_PORT: &str =
    r#"The Pod "a" is invalid: spec.containers[0].ports[1].name: Duplicate value: "http""#;
const MISMATCH: &str = r#"The Deployment "a" is invalid: spec.template.metadata.labels: Invalid value: {"app":"a"}: `selector` does not match template `labels`"#;
const BAD_SELECTOR: &str = r#"The Deployment "a" is invalid: spec.selector: Invalid value: {"matchExpressions":[{"key":"k","operator":"In"}]}: invalid label selector"#;
const HIDES: &str = r#"Warning: spec.containers[0].env[1]: hides previous definition of "A", which may be dropped when using apply"#;
const CREATED: &str = "pod/a created (server dry run)";
const NO_API_VERSION: &str = r#"error: error validating "a.yaml": error validating data: [apiVersion not set, kind not set]; if you choose to ignore these errors, turn validation off with --validate=false"#;
const NO_KIND: &str = r#"error: error validating "a.yaml": error validating data: kind not set; if you choose to ignore these errors, turn validation off with --validate=false"#;
const NO_RESOURCE: &str = r#"Error from server (NotFound): error when creating "a.yaml": the server could not find the requested resource"#;
const NO_MAPPING: &str = r#"error: resource mapping not found for name: "" namespace: "" from "a.yaml": no matches for kind "  " in version "v1""#;
const EMPTY_VERSION: &str = r#"error: resource mapping not found for name: "" namespace: "" from "a.yaml": no matches for kind "Deployment" in version """#;
const UNKNOWN_KIND: &str = r#"error: resource mapping not found for name: "" namespace: "" from "a.yaml": no matches for kind "Foo" in version "v1""#;
const EMPTY_KIND: &str = r#"error: unable to decode "a.yaml": Object 'Kind' is missing in '{"apiVersion":"v1","kind":""}'"#;
const NO_NAME: &str = r#"The ConfigMap "" is invalid: metadata.name: Required value: name or generateName is required"#;
const BAD_NAME: &str = r#"The ConfigMap "A_b" is invalid: metadata.name: Invalid value: "A_b": a lowercase RFC 1123 subdomain must consist of lower case alphanumeric characters"#;
const NO_NAMESPACE: &str =
    r#"Error from server (NotFound): error when creating "a.yaml": namespaces "Team_A" not found"#;
const JOB_NAME: &str = r#"The Job "a" is invalid: spec.template.labels: Invalid value: "aaaa": must be no more than 63 characters"#;
const EXISTS: &str = r#"Error from server (AlreadyExists): error when creating "a.yaml": configmaps "settings" already exists"#;
const STORED: &str = "configmap/settings created";
const BAD_YAML: &str = r"error: error parsing a.yaml: error converting YAML to JSON: yaml: line 5: did not find expected ',' or ']'";
const BAD_LABEL: &str = r#"The Pod "a" is invalid: metadata.labels: Invalid value: "a b": name part must consist of alphanumeric characters"#;

/// Rule, reported, accepted, server output, expected mismatch.
const ANSWERS: &[(&str, bool, bool, &str, Option<&str>)] = &[
    ("KL2003", true, false, FORBIDDEN, None),
    ("KL2003", true, true, NON_ROOT, None),
    ("KL2003", false, true, SECCOMP, None),
    ("KL2003", false, true, CREATED, None),
    (
        "KL2003",
        true,
        true,
        SECCOMP,
        Some("reported, but the server does not say runAsNonRoot != true or runAsUser=0"),
    ),
    (
        "KL2003",
        true,
        true,
        CREATED,
        Some("reported, but the server does not say runAsNonRoot != true or runAsUser=0"),
    ),
    (
        "KL2003",
        false,
        true,
        NON_ROOT,
        Some("not reported, but the server says runAsNonRoot != true or runAsUser=0"),
    ),
    ("KL2003", false, false, NAMELESS, BEFORE),
    ("KL1007", true, false, QUANTITY, None),
    ("KL1007", false, false, NAMELESS, None),
    ("KL1007", false, false, ARRAY, BEFORE),
    (
        "KL1007",
        false,
        false,
        QUANTITY,
        Some(
            "not reported, but the server says quantities must match the regular expression or must be greater than or equal to 0 or storage]: Invalid value: \"*\": must be greater than zero or emptyDir.sizeLimit: Forbidden: SizeLimit field must be a valid resource quantity or maxLimitRequestRatio[*]: Invalid value: \"*\": ratio * is less than 1",
        ),
    ),
    ("KL1007", true, false, NEGATIVE_STORAGE, None),
    ("KL1007", true, false, ZERO_STORAGE, None),
    ("KL1006", false, false, NAMELESS, None),
    ("KL1006", true, false, DUPLICATE, None),
    ("KL1006", false, false, DUPLICATE_VOLUME, None),
    ("KL1006", false, false, DUPLICATE_PORT, None),
    (
        "KL1006",
        true,
        false,
        DUPLICATE_PORT,
        Some(
            "reported, but the server does not say containers[].name: Duplicate value or Containers[].name: Duplicate value",
        ),
    ),
    ("KL1005", true, false, MISMATCH, None),
    ("KL1005", false, false, NAMELESS, None),
    (
        "KL1005",
        false,
        false,
        MISMATCH,
        Some("not reported, but the server says `selector` does not match template `labels`"),
    ),
    ("KL1005", false, false, BAD_SELECTOR, BEFORE),
    ("KL1009", true, false, ENV_VALUE, None),
    ("KL1009", true, false, ENV_NAME, BEFORE),
    ("KL1009", false, false, ENV_NAME, BEFORE),
    ("KL1006", false, false, ARRAY, BEFORE),
    ("KL1001", true, false, NO_API_VERSION, None),
    ("KL1001", true, false, NO_RESOURCE, None),
    ("KL1001", false, false, NO_KIND, None),
    ("KL1001", false, false, NO_NAME, None),
    (
        "KL1001",
        false,
        false,
        NO_API_VERSION,
        Some(
            "not reported, but the server says apiVersion not set or in version \"\" or in version \"  \" or the server could not find the requested resource",
        ),
    ),
    ("KL1001", false, false, NO_MAPPING, None),
    ("KL1001", true, false, EMPTY_VERSION, None),
    ("KL1002", false, false, UNKNOWN_KIND, None),
    ("KL1002", true, false, EMPTY_KIND, None),
    ("KL1002", true, false, NO_API_VERSION, None),
    ("KL1002", true, false, NO_MAPPING, None),
    ("KL1002", false, true, CREATED, None),
    (
        "KL1002",
        true,
        false,
        NO_NAME,
        Some(
            "reported, but the server does not say kind not set or Object 'Kind' is missing or no matches for kind \"  \" in version",
        ),
    ),
    ("KL1003", true, false, NO_NAME, None),
    ("KL1003", false, false, BAD_NAME, None),
    (
        "KL1003",
        true,
        false,
        BAD_NAME,
        Some(
            "reported, but the server does not say metadata.name: Required value: name or generateName is required",
        ),
    ),
    ("KL1008", true, false, BAD_NAME, None),
    ("KL1008", true, false, NO_NAMESPACE, None),
    ("KL1008", true, false, JOB_NAME, None),
    ("KL1008", false, false, NO_NAME, None),
    ("KL1010", true, false, BAD_LABEL, None),
    ("KL1010", false, false, MISMATCH, None),
    ("KL1010", true, false, BAD_SELECTOR, BEFORE),
    ("KL1004", true, false, EXISTS, None),
    ("KL1004", false, true, STORED, None),
    ("KL1004", false, false, NO_NAME, BEFORE),
    ("KL1004", true, false, NO_NAME, BEFORE),
    (
        "KL1004",
        true,
        true,
        STORED,
        Some("reported, but the server does not say (AlreadyExists): error when creating"),
    ),
    (
        "KL1004",
        false,
        false,
        EXISTS,
        Some("not reported, but the server says (AlreadyExists): error when creating"),
    ),
    ("KL0001", true, false, BAD_YAML, None),
    ("KL0001", false, false, NO_NAME, None),
    ("KL0001", false, false, NO_API_VERSION, None),
    ("KL0001", false, true, CREATED, None),
    (
        "KL0001",
        true,
        false,
        NO_NAME,
        Some(
            "reported, but the server does not say error converting YAML to JSON or error parsing",
        ),
    ),
    (
        "KL0001",
        false,
        false,
        BAD_YAML,
        Some("not reported, but the server says error converting YAML to JSON or error parsing"),
    ),
    ("KL0002", true, true, CREATED, None),
    ("KL0002", false, false, NO_NAME, None),
    ("KL0003", true, false, NO_API_VERSION, None),
    (
        "KL0002",
        true,
        false,
        BAD_YAML,
        Some("kubectl could not read the case as YAML"),
    ),
    ("KL3001", true, true, CREATED, None),
    ("KL3001", false, true, CREATED, None),
    ("KL3001", false, true, NON_ROOT, None),
    (
        "KL3001",
        true,
        false,
        NAMELESS,
        Some("the server rejected the case, which the rule does not claim"),
    ),
    (
        "KL3001",
        false,
        false,
        QUANTITY,
        Some("the server rejected the case, which the rule does not claim"),
    ),
    ("KL1011", true, true, HIDES, None),
    ("KL1011", false, true, CREATED, None),
    ("KL1011", false, false, NAMELESS, BEFORE),
];

#[test]
fn judges_server_answers() {
    for &(code, reported, accepted, output, expected) in ANSWERS {
        let check = CHECKS
            .iter()
            .find(|check| check.code == code)
            .expect("the rule is checked");
        let case = Case {
            line: 1,
            text: String::new(),
            bytes: Vec::new(),
            reported,
            skip: None,
            namespaces: Vec::new(),
            custom_kinds: Vec::new(),
            fixed: None,
        };
        let outcome = Outcome {
            accepted,
            output: output.to_owned(),
        };
        assert_eq!(
            e2e::mismatch(check, &case, &outcome).as_deref(),
            expected,
            "{code} reported={reported} on {output}"
        );
    }
}

#[test]
fn every_checked_rule_exists() {
    for check in CHECKS {
        assert!(e2e::rule(check.code).is_some(), "{}", check.code);
    }
}

#[test]
fn ci_checks_every_supported_version() {
    let workflow = include_str!("../../../.github/workflows/ci.yml");
    let expected = format!(
        "kubernetes: [{}]",
        VERSIONS
            .iter()
            .map(|version| format!("\"{version}\""))
            .collect::<Vec<_>>()
            .join(", ")
    );
    assert!(workflow.contains(&expected), "ci.yml must list {expected}");
}

/// Quotes every plain `data` value, except that it swaps a `flip` value between `a` and
/// `b`, which never converges, and still reports a quoted `stay` value, with no fix.
struct QuoteData;

static QUOTE_DATA: RuleMeta = RuleMeta {
    code: "KL9001",
    name: "quote-data",
    category: Category::Correctness,
    default_severity: Severity::Warning,
    default_enabled: true,
    fix: Some(Applicability::Unsafe),
    summary: "test rule",
    explanation: "test rule",
};

impl Rule for QuoteData {
    fn meta(&self) -> &'static RuleMeta {
        &QUOTE_DATA
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let Some(data) = cx.object().node().get("data") else {
            return;
        };
        for entry in data.entries() {
            let (range, Some(scalar)) = (entry.value.range, entry.value.as_scalar()) else {
                continue;
            };
            let plain = scalar.style == ScalarStyle::Plain;
            let replacement = match (entry.key_str(), scalar.value.as_str()) {
                (Some("flip"), "a") => "b".to_owned(),
                (Some("flip"), _) => "a".to_owned(),
                (Some("stay"), _) if !plain => {
                    cx.report(cx.diagnostic(range, "stays"));
                    continue;
                }
                _ if plain => format!("\"{}\"", scalar.value),
                _ => continue,
            };
            let fix = Fix {
                applicability: Applicability::Unsafe,
                edits: vec![Edit { range, replacement }],
            };
            cx.report(cx.diagnostic(range, "quote").with_fix(fix));
        }
    }
}

#[test]
fn a_reported_case_carries_its_fixed_text() {
    let cases = e2e::cases(
        &QuoteData,
        FIXES_FIXTURE.as_bytes(),
        KubernetesVersion::LATEST,
    )
    .expect("valid markers");
    let fixed: Vec<_> = cases.iter().map(|case| case.fixed.clone()).collect();
    assert_eq!(
        fixed,
        [
            Some(Ok(cases[0].text.replace("8080", "\"8080\""))),
            None,
            Some(Err(
                "the fixes of KL9001 did not converge after 10 passes, \
                 which is a bug in kubelint: please report it"
                    .to_owned()
            )),
            None,
            Some(Err("a finding is still there after its fix".to_owned())),
        ]
    );
}

#[test]
fn a_fixed_case_must_reach_the_rules_stage_without_its_needles() {
    let check = CHECKS
        .iter()
        .find(|check| check.code == "KL2003")
        .expect("the rule is checked");
    let answers = [
        (true, CREATED, None),
        (true, SECCOMP, None),
        (
            true,
            NON_ROOT,
            Some(
                "after the fix: not reported, but the server says runAsNonRoot != true or runAsUser=0",
            ),
        ),
        (
            false,
            NAMELESS,
            Some("after the fix: the server rejected the case before it checked the rule's field"),
        ),
    ];
    for (accepted, output, expected) in answers {
        let outcome = Outcome {
            accepted,
            output: output.to_owned(),
        };
        assert_eq!(
            e2e::fixed_mismatch(check, &outcome).as_deref(),
            expected,
            "{output}"
        );
    }
}
