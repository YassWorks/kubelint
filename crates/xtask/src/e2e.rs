//! Splits rule fixtures into cases and judges each one against what a real API server
//! answered for it.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use kubelint_diagnostics::Applicability;
use kubelint_linter::{EnabledRule, Linter, Rule, rules};
use kubelint_schema::KubernetesVersion;
use kubelint_source::{SourceFile, TextSize};

/// The comment that takes a case out of the end to end check: `# e2e-skip: <reason>`
/// for every version, `# e2e-skip 1.35: <reason>` for one.
const SKIP_MARKER: &str = "# e2e-skip";

/// The API group of the custom resources in fixtures. The check defines each of its
/// kinds that a case uses before it sends the case ([`definitions`]).
pub const CUSTOM_GROUP: &str = "example.com";

/// A rule and the server answers that mean the rule's field is wrong: a case is reported
/// exactly when the server gives one of `needles`. A needle matches within one line of
/// the server's output, with every list index written `[]`, and `*` matches any text.
#[derive(Debug, Clone, Copy)]
pub struct Check {
    pub code: &'static str,
    pub request: Request,
    pub stage: Stage,
    pub needles: &'static [&'static str],
}

/// What `kubectl` says about a file it cannot read as YAML, or as JSON when it starts
/// with `{`.
const YAML_ERRORS: &[&str] = &["error converting YAML to JSON", "error parsing"];

impl Check {
    /// A rule whose findings are about YAML that `kubectl` reads.
    pub const fn parsed(code: &'static str) -> Self {
        Self {
            code,
            request: Request::Apply,
            stage: Stage::Parsed,
            needles: &[],
        }
    }

    /// A rule whose findings are advice on objects the server takes.
    pub const fn accepted(code: &'static str) -> Self {
        Self {
            code,
            request: Request::Apply,
            stage: Stage::Accepted,
            needles: &[],
        }
    }
}

/// The `kubectl` command that sends a case to the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    Apply,
    /// A dry run of `kubectl create`, for cases without a `name`, which `kubectl apply`
    /// refuses before it sends them.
    Create,
    /// A real `kubectl create`, so that a later case with the same identity finds the
    /// object stored. The rule's cases are deleted before and after its check.
    Store,
}

impl Request {
    pub fn args(self) -> &'static [&'static str] {
        match self {
            Self::Apply => &["apply", "--dry-run=server"],
            Self::Create => &["create", "--dry-run=server"],
            Self::Store => &["create"],
        }
    }

    /// The request for a fixed case, which is sent once more after the case itself and
    /// must not be stored.
    #[must_use]
    pub fn for_fixed(self) -> Self {
        match self {
            Self::Store => Self::Create,
            other => other,
        }
    }
}

/// Where the server judges a rule's field. The server decodes an object, validates it and
/// then runs admission, and a case it rejects before that stage proves nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// `kubectl` checks that `apiVersion` and `kind` are set and then looks the kind up,
    /// before it sends an object. A validation error shows that both steps passed.
    Client,
    /// Decoding reports one error, and a validation error shows that decoding passed.
    Decoding,
    /// Validation reports every invalid field, except that an invalid workload selector
    /// skips the checks of the pod template.
    Validation,
    /// Validation warnings come only with an object that passed validation.
    Warning,
    /// The server stores an object only after validation and admission passed, and only
    /// then answers that one with the same identity already exists.
    Storage,
    /// The server accepts the case whether the rule reports it or not: the rule's field
    /// is valid either way, and the finding is advice.
    Accepted,
    /// `kubectl` reads the YAML before anything else, so any other answer shows that the
    /// case parsed.
    Parsing,
    /// The case is YAML that `kubectl` reads whether the rule reports it or not.
    Parsed,
    /// Pod Security admission, in namespaces that enforce the level. The needles are check
    /// names of `k8s.io/pod-security-admission/policy`.
    PodSecurity(Level),
}

/// A Pod Security Standard that a namespace can enforce.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Baseline,
    Restricted,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Baseline => "baseline",
            Self::Restricted => "restricted",
        }
    }
}

pub const CHECKS: &[Check] = &[
    Check {
        code: "KL0001",
        request: Request::Apply,
        stage: Stage::Parsing,
        needles: YAML_ERRORS,
    },
    Check::parsed("KL0002"),
    Check::parsed("KL0003"),
    Check::parsed("KL0004"),
    Check {
        code: "KL1001",
        request: Request::Create,
        stage: Stage::Client,
        needles: &[
            "apiVersion not set",
            "in version \"\"",
            "in version \"  \"",
            "the server could not find the requested resource",
        ],
    },
    Check {
        code: "KL1002",
        request: Request::Create,
        stage: Stage::Client,
        needles: &[
            "kind not set",
            "Object 'Kind' is missing",
            "no matches for kind \"  \" in version",
        ],
    },
    Check {
        code: "KL1003",
        request: Request::Create,
        stage: Stage::Validation,
        needles: &["metadata.name: Required value: name or generateName is required"],
    },
    Check {
        code: "KL1004",
        request: Request::Store,
        stage: Stage::Storage,
        needles: &["(AlreadyExists): error when creating"],
    },
    Check {
        code: "KL1005",
        request: Request::Apply,
        stage: Stage::Validation,
        needles: &["`selector` does not match template `labels`"],
    },
    Check {
        code: "KL1006",
        request: Request::Apply,
        stage: Stage::Validation,
        needles: &[
            "containers[].name: Duplicate value",
            "Containers[].name: Duplicate value",
        ],
    },
    Check {
        code: "KL1007",
        request: Request::Apply,
        stage: Stage::Validation,
        needles: &[
            "quantities must match the regular expression",
            "must be greater than or equal to 0",
            "storage]: Invalid value: \"*\": must be greater than zero",
            "emptyDir.sizeLimit: Forbidden: SizeLimit field must be a valid resource quantity",
            "maxLimitRequestRatio[*]: Invalid value: \"*\": ratio * is less than 1",
        ],
    },
    Check {
        code: "KL1008",
        request: Request::Create,
        stage: Stage::Validation,
        needles: &[
            "metadata.name: Invalid value",
            "metadata.generateName: Invalid value",
            "namespaces \"*\" not found",
            "spec.template.labels: Invalid value: \"*\": must be no more than 63",
        ],
    },
    Check {
        code: "KL1009",
        request: Request::Apply,
        stage: Stage::Decoding,
        needles: &[
            "cannot unmarshal number into Go struct field EnvVar.*.env.value of type string",
            "cannot unmarshal bool into Go struct field EnvVar.*.env.value of type string",
        ],
    },
    Check {
        code: "KL1010",
        request: Request::Apply,
        stage: Stage::Validation,
        needles: &[
            "labels: Invalid value: \"",
            "matchLabels: Invalid value: \"",
            "selector: Invalid value: \"",
            "nodeSelector: Invalid value: \"",
            "matchExpressions[].key: Invalid value: \"",
            "matchExpressions[].values[]: Invalid value: \"",
            "topologyKey: Invalid value: \"*\": name part",
            "topologyKey: Invalid value: \"*\": prefix part",
            "topologyKey: Invalid value: \"*\": a valid label key",
            "matchLabelKeys[]: Invalid value: \"*\": name part",
            "matchLabelKeys[]: Invalid value: \"*\": prefix part",
            "matchLabelKeys[]: Invalid value: \"*\": a valid label key",
            "mismatchLabelKeys[]: Invalid value: \"*\": name part",
            "mismatchLabelKeys[]: Invalid value: \"*\": prefix part",
            "mismatchLabelKeys[]: Invalid value: \"*\": a valid label key",
        ],
    },
    Check {
        code: "KL1011",
        request: Request::Apply,
        stage: Stage::Warning,
        needles: &["hides previous definition of"],
    },
    Check {
        code: "KL1012",
        request: Request::Apply,
        stage: Stage::Validation,
        needles: &["spec.selector: Invalid value: {}: empty selector is invalid for"],
    },
    Check {
        code: "KL1013",
        request: Request::Apply,
        stage: Stage::Validation,
        needles: &[
            "resources.requests: Invalid value: \"*\": must be less than or equal to * limit of",
            "resources.requests: Invalid value: \"*\": must be equal to * limit of",
            "resources.limits: Required value: Limit must be set for non overcommitable resources",
            "resources.containers[*].limits: Invalid value: \"*\": must be less than or equal to pod limits of",
            "resources.limits[*]: Invalid value: \"*\": must be less than or equal to pod limits of",
            "resources.requests[*]: Invalid value: \"*\": must be greater than or equal to aggregate container requests of",
            "resources.limits[*]: Invalid value: \"*\": must be greater than or equal to aggregate container limits of",
            "Invalid value: \"*\": min value * is greater than",
            "Invalid value: \"*\": default request value * is greater than",
            "Invalid value: \"*\": default value * is greater than max value",
            "Invalid value: \"*\": ratio * is greater than max/min",
            "Invalid value: \"*\": default value * must equal to defaultRequest value",
        ],
    },
    Check {
        code: "KL1014",
        request: Request::Apply,
        stage: Stage::Validation,
        needles: &[
            "rollingUpdate.maxUnavailable: Invalid value: *: may not be 0 when `maxSurge` is 0",
            "rollingUpdate.maxUnavailable: Required value: cannot be 0 when maxSurge is 0",
            "rollingUpdate.maxUnavailable: Invalid value: *: cannot be 0",
        ],
    },
    Check {
        code: "KL1015",
        request: Request::Apply,
        stage: Stage::Validation,
        needles: &[
            "annotations: Invalid value: \"*\": name part must",
            "annotations: Invalid value: \"*\": prefix part",
            "annotations: Invalid value: \"*\": a valid label key must",
        ],
    },
    Check {
        code: "KL1016",
        request: Request::Create,
        stage: Stage::Client,
        needles: &[
            "apiVersion isn't string type",
            "kind isn't string type",
            "no kind \"configmap\" is registered for version \"v1\"",
            "no kind \"secret\" is registered for version \"v1\"",
            "no matches for kind \"DEPLOYMENT\" in version \"apps/v1\"",
            "no matches for kind \"serviceAccount\" in version \"v1\"",
        ],
    },
    Check {
        code: "KL1101",
        request: Request::Apply,
        stage: Stage::Decoding,
        needles: &["unknown field \"*\""],
    },
    Check {
        code: "KL1102",
        request: Request::Apply,
        stage: Stage::Decoding,
        needles: &[
            "json: cannot unmarshal",
            "invalid type for",
            "quantities must match the regular expression",
        ],
    },
    Check {
        code: "KL1103",
        request: Request::Apply,
        stage: Stage::Validation,
        needles: &[
            "spec.selector: Required value",
            "spec.containers: Required value",
            "spec.schedule: Required value",
            "spec.maxReplicas: Required value",
            "spec.maxReplicas: Invalid value: 0: must be greater than 0",
            "spec.scaleTargetRef.kind: Required value",
            "spec.scaleTargetRef.name: Required value",
            "spec.ports[].port: Invalid value: 0",
            "containers[].name: Required value",
            "Containers[].name: Required value",
            "ports[].containerPort: Required value",
            "Invalid value: {*}: `selector` does not match template `labels`",
            "spec.ports: Required value",
            "spec.accessModes: Required value",
            "spec: Invalid value: null: either `defaultBackend` or `rules` must be specified",
            "spec.controller: Required value",
            "spec.source: Required value",
            "spec.group: Required value",
            "spec.template: Required value",
            "spec.scaleTargetRef.apiVersion: Invalid value: \"\": apiVersion must specify API group",
            "template.spec.restartPolicy: Required value: valid values: \"OnFailure\", \"Never\"",
        ],
    },
    Check {
        code: "KL1104",
        request: Request::Apply,
        stage: Stage::Client,
        needles: &[
            "no matches for kind \"Ingress\" in version \"extensions/v1beta1\"",
            "no matches for kind \"Deployment\" in version \"apps/v1beta2\"",
            "no matches for kind \"PodSecurityPolicy\" in version \"policy/v1beta1\"",
            "no matches for kind \"IngressClass\" in version \"networking.k8s.io/v1beta1\"",
            "no matches for kind \"CronJob\" in version \"batch/v1beta1\"",
            "no matches for kind \"FlowSchema\" in version \"flowcontrol.apiserver.k8s.io/v1beta3\"",
            "no matches for kind \"Role\" in version \"rbac.authorization.k8s.io/v1beta1\"",
            "no matches for kind \"ServiceCIDR\" in version \"networking.k8s.io/v1beta1\"",
            "no matches for kind \"DeviceClass\" in version \"resource.k8s.io/v1beta1\"",
            "no matches for kind \"ResourceClaim\" in version \"resource.k8s.io/v1beta1\"",
            "no matches for kind \"Workload\" in version \"scheduling.k8s.io/v1alpha1\"",
            "no matches for kind \"StorageVersionMigration\" in version \"storagemigration.k8s.io/v1alpha1\"",
        ],
    },
    Check {
        code: "KL1105",
        request: Request::Apply,
        stage: Stage::Warning,
        needles: &[" is deprecated in v1."],
    },
    Check {
        code: "KL1106",
        request: Request::Apply,
        stage: Stage::Validation,
        needles: &[
            "Unsupported value: \"",
            "restartPolicy: Required value: valid values: \"OnFailure\", \"Never\"",
            "only \"Never\" is supported when podFailurePolicy is specified",
        ],
    },
    Check {
        code: "KL1107",
        request: Request::Apply,
        stage: Stage::Decoding,
        needles: &["illegal base64 data at input byte"],
    },
    Check {
        code: "KL2001",
        request: Request::Apply,
        stage: Stage::PodSecurity(Level::Baseline),
        needles: &["privileged"],
    },
    Check {
        code: "KL2002",
        request: Request::Apply,
        stage: Stage::PodSecurity(Level::Restricted),
        needles: &["allowPrivilegeEscalation != false"],
    },
    Check {
        code: "KL2003",
        request: Request::Apply,
        stage: Stage::PodSecurity(Level::Restricted),
        needles: &["runAsNonRoot != true", "runAsUser=0"],
    },
    Check {
        code: "KL2004",
        request: Request::Apply,
        stage: Stage::PodSecurity(Level::Baseline),
        needles: &["host namespaces"],
    },
    Check {
        code: "KL2005",
        request: Request::Apply,
        stage: Stage::PodSecurity(Level::Baseline),
        needles: &["hostPath volumes"],
    },
    Check {
        code: "KL2006",
        request: Request::Apply,
        stage: Stage::PodSecurity(Level::Baseline),
        needles: &["non-default capabilities"],
    },
    Check {
        code: "KL2007",
        request: Request::Apply,
        stage: Stage::PodSecurity(Level::Baseline),
        needles: &["hostPath volumes"],
    },
    Check::accepted("KL2008"),
    Check::accepted("KL2009"),
    Check {
        code: "KL2010",
        request: Request::Apply,
        stage: Stage::PodSecurity(Level::Baseline),
        needles: &["hostPort"],
    },
    Check {
        code: "KL2011",
        request: Request::Apply,
        stage: Stage::PodSecurity(Level::Baseline),
        needles: &["seccompProfile"],
    },
    Check {
        code: "KL2012",
        request: Request::Apply,
        stage: Stage::PodSecurity(Level::Baseline),
        needles: &["forbidden AppArmor profile", "forbidden AppArmor profiles"],
    },
    Check {
        code: "KL2013",
        request: Request::Apply,
        stage: Stage::PodSecurity(Level::Baseline),
        needles: &["forbidden sysctls"],
    },
    Check {
        code: "KL2014",
        request: Request::Apply,
        stage: Stage::PodSecurity(Level::Baseline),
        needles: &["seLinuxOptions"],
    },
    Check {
        code: "KL2015",
        request: Request::Apply,
        stage: Stage::PodSecurity(Level::Baseline),
        needles: &["hostProcess"],
    },
    Check {
        code: "KL2016",
        request: Request::Apply,
        stage: Stage::PodSecurity(Level::Baseline),
        needles: &["probe or lifecycle host"],
    },
    Check {
        code: "KL2017",
        request: Request::Apply,
        stage: Stage::PodSecurity(Level::Baseline),
        needles: &["procMount"],
    },
    Check {
        code: "KL2018",
        request: Request::Apply,
        stage: Stage::PodSecurity(Level::Restricted),
        needles: &["seccompProfile"],
    },
    Check {
        code: "KL2019",
        request: Request::Apply,
        stage: Stage::PodSecurity(Level::Restricted),
        needles: &["unrestricted capabilities"],
    },
    Check {
        code: "KL2020",
        request: Request::Apply,
        stage: Stage::PodSecurity(Level::Restricted),
        needles: &["restricted volume types"],
    },
    Check {
        code: "KL2021",
        request: Request::Apply,
        stage: Stage::PodSecurity(Level::Restricted),
        needles: &["procMount"],
    },
    Check {
        code: "KL2022",
        request: Request::Apply,
        stage: Stage::PodSecurity(Level::Restricted),
        needles: &["cgroupOptions"],
    },
    Check::accepted("KL3001"),
    Check::accepted("KL3002"),
    Check::accepted("KL3003"),
    Check::accepted("KL3004"),
    Check::accepted("KL3005"),
    Check::accepted("KL3006"),
    Check::accepted("KL3007"),
    Check::accepted("KL3008"),
];

/// One YAML document of a fixture, with the comment that precedes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    /// The 1-based line where the case starts in its fixture.
    pub line: usize,
    pub text: String,
    /// The case as the fixture writes it, which differs from `text` where the fixture
    /// has bytes that do not decode.
    pub bytes: Vec<u8>,
    /// Whether the rule reports anything in this case when it lints the whole fixture.
    pub reported: bool,
    pub skip: Option<String>,
    /// The `metadata.namespace` of the case and of its `kind: List` items, which must
    /// exist before it is sent.
    pub namespaces: Vec<String>,
    /// The version and kind of each object of the case and of its `kind: List` items whose
    /// `apiVersion` is in [`CUSTOM_GROUP`].
    pub custom_kinds: Vec<(String, String)>,
    /// For a reported case without a skip marker that the rule's fixes (safe and unsafe)
    /// change when it is linted alone: the fixed text, or why the fixes failed.
    pub fixed: Option<Result<String, String>>,
}

/// What the check's `kubectl` dry run did with a case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub accepted: bool,
    /// Standard output and standard error.
    pub output: String,
}

pub fn rule(code: &str) -> Option<&'static dyn Rule> {
    rules::ALL
        .iter()
        .copied()
        .find(|rule| rule.meta().code == code)
}

/// The fixture of `rule`, relative to the repository root.
pub fn fixture_path(rule: &dyn Rule) -> String {
    let meta = rule.meta();
    format!(
        "crates/kubelint_linter/resources/test/fixtures/{}/{}.yaml",
        meta.category.as_str(),
        meta.code
    )
}

/// Splits `bytes`, the fixture of `rule`, at its `---` lines and lints it whole with only
/// `rule` enabled, so rules that compare objects see all of them. Fails on a skip marker
/// without a reason or with a version kubelint has no schema for.
pub fn cases(
    rule: &'static dyn Rule,
    bytes: &[u8],
    version: KubernetesVersion,
) -> Result<Vec<Case>, String> {
    let file = SourceFile::decode(fixture_path(rule), bytes.to_vec());
    let text = file.text();
    let linter = Linter::new(vec![EnabledRule::new(rule)]).with_kubernetes_version(version);
    let findings: Vec<TextSize> = linter
        .lint(std::slice::from_ref(&file))
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.primary.range.start())
        .collect();
    let mut cases = Vec::new();
    let (mut start, mut line, mut offset) = (0, 1, 0);
    for (index, piece) in text.split_inclusive('\n').enumerate() {
        if piece.trim_end() == "---" {
            let reach = offset + piece.len();
            cases.push(case(&linter, text, start..offset, reach, line, &findings)?);
            start = reach;
            line = index + 2;
        }
        offset += piece.len();
    }
    cases.push(case(
        &linter,
        text,
        start..text.len(),
        text.len(),
        line,
        &findings,
    )?);
    let written = written_cases(bytes);
    if written.len() != cases.len() {
        return Err("the `---` lines of the decoded fixture differ from its bytes".to_owned());
    }
    for (case, bytes) in cases.iter_mut().zip(written) {
        case.bytes = bytes.to_vec();
    }
    Ok(cases)
}

/// `bytes` split at its `---` lines, which a fixture writes in ASCII.
fn written_cases(bytes: &[u8]) -> Vec<&[u8]> {
    let mut cases = Vec::new();
    let (mut start, mut offset) = (0, 0);
    for piece in bytes.split_inclusive(|&byte| byte == b'\n') {
        if piece.trim_ascii_end() == b"---" {
            cases.push(&bytes[start..offset]);
            start = offset + piece.len();
        }
        offset += piece.len();
    }
    cases.push(&bytes[start..]);
    cases
}

/// `reach` ends the `---` line after the case, where a parser reports an error that the
/// case left open.
fn case(
    linter: &Linter,
    text: &str,
    range: Range<usize>,
    reach: usize,
    line: usize,
    findings: &[TextSize],
) -> Result<Case, String> {
    let version = linter.kubernetes_version();
    let body = &text[range.clone()];
    let reported = findings
        .iter()
        .any(|&offset| (range.start..reach).contains(&usize::from(offset)));
    let mut skip = None;
    for (index, marker) in body.lines().enumerate() {
        let Some(rest) = marker.strip_prefix(SKIP_MARKER) else {
            continue;
        };
        let place = line + index;
        let (versions, reason) = rest
            .split_once(':')
            .filter(|(_, reason)| !reason.trim().is_empty())
            .ok_or_else(|| format!("line {place}: write `{SKIP_MARKER}: <reason>`"))?;
        let applies = match versions.trim() {
            "" => true,
            named => {
                KubernetesVersion::parse(named)
                    .ok_or_else(|| format!("line {place}: kubelint has no schema for {named}"))?
                    == version
            }
        };
        if applies {
            skip = Some(reason.trim().to_owned());
        }
    }
    let tree = kubelint_yaml::parse(body);
    let objects: Vec<&kubelint_yaml::Node> = tree
        .documents
        .iter()
        .filter_map(|document| document.root.as_ref())
        .flat_map(|root| {
            std::iter::once(root).chain(
                root.get("items")
                    .and_then(kubelint_yaml::Node::as_sequence)
                    .unwrap_or_default(),
            )
        })
        .collect();
    Ok(Case {
        line,
        text: body.to_owned(),
        bytes: Vec::new(),
        reported,
        fixed: (reported && skip.is_none())
            .then(|| fixed(linter, body))
            .flatten(),
        skip,
        namespaces: objects
            .iter()
            .filter_map(|object| object.get_path(&["metadata", "namespace"])?.as_str())
            .map(str::to_owned)
            .collect(),
        custom_kinds: objects
            .iter()
            .filter_map(|object| {
                let version = object
                    .get("apiVersion")?
                    .as_str()?
                    .strip_prefix(CUSTOM_GROUP)?
                    .strip_prefix('/')?;
                Some((version.to_owned(), object.get("kind")?.as_str()?.to_owned()))
            })
            .collect(),
    })
}

/// A `CustomResourceDefinition` for each kind of [`CUSTOM_GROUP`] that a case without a
/// skip marker uses, serving every version the cases give it. Each kind is namespaced and
/// keeps every field, so the server checks only what it checks on any custom
/// resource: the `metadata`. Fails on two kinds that differ only in case, which would
/// share one definition name.
pub fn definitions<'a>(
    cases: impl IntoIterator<Item = &'a Case>,
) -> Result<Vec<serde_json::Value>, String> {
    let mut kinds: BTreeMap<String, (&str, BTreeSet<&str>)> = BTreeMap::new();
    for (version, kind) in cases
        .into_iter()
        .filter(|case| case.skip.is_none())
        .flat_map(|case| &case.custom_kinds)
    {
        let (spelling, versions) = kinds
            .entry(kind.to_ascii_lowercase())
            .or_insert_with(|| (kind, BTreeSet::new()));
        if spelling != kind {
            return Err(format!(
                "the {CUSTOM_GROUP} kinds `{spelling}` and `{kind}` differ only in case"
            ));
        }
        versions.insert(version);
    }
    Ok(kinds
        .into_iter()
        .map(|(singular, (kind, versions))| {
            let plural = format!("{singular}s");
            let versions: Vec<_> = versions
                .into_iter()
                .enumerate()
                .map(|(index, name)| {
                    serde_json::json!({
                        "name": name,
                        "served": true,
                        "storage": index == 0,
                        "schema": {"openAPIV3Schema": {
                            "type": "object",
                            "x-kubernetes-preserve-unknown-fields": true,
                        }},
                    })
                })
                .collect();
            serde_json::json!({
                "apiVersion": "apiextensions.k8s.io/v1",
                "kind": "CustomResourceDefinition",
                "metadata": {"name": format!("{plural}.{CUSTOM_GROUP}")},
                "spec": {
                    "group": CUSTOM_GROUP,
                    "scope": "Namespaced",
                    "names": {
                        "kind": kind,
                        "listKind": format!("{kind}List"),
                        "plural": plural,
                        "singular": singular,
                    },
                    "versions": versions,
                },
            })
        })
        .collect())
}

/// `body` after `linter`'s fixes, `None` when it has none to apply. Every finding whose
/// fix was applied must be gone, so the fixed text may keep only the findings that had no
/// fix.
fn fixed(linter: &Linter, body: &str) -> Option<Result<String, String>> {
    let file = SourceFile::new("case.yaml", body);
    let fixed = match linter.fix(&file, Applicability::Unsafe) {
        Err(error) => return Some(Err(error.to_string())),
        Ok(fixed) if fixed.fixed.is_empty() => return None,
        Ok(fixed) => fixed,
    };
    let unfixable = linter
        .lint(std::slice::from_ref(&file))
        .diagnostics
        .iter()
        .filter(|d| d.fix.is_none())
        .count();
    Some(if fixed.remaining.len() > unfixable {
        Err("a finding is still there after its fix".to_owned())
    } else {
        Ok(fixed.text)
    })
}

/// Why the server disagrees with kubelint on `case`, or `None` when it agrees.
pub fn mismatch(check: &Check, case: &Case, outcome: &Outcome) -> Option<String> {
    judge(check, case.reported, outcome)
}

/// Why the server does not take a fixed case: it must judge it as the rule's stage says
/// and give none of the rule's needles.
pub fn fixed_mismatch(check: &Check, outcome: &Outcome) -> Option<String> {
    judge(check, false, outcome).map(|reason| format!("after the fix: {reason}"))
}

fn judge(check: &Check, reported: bool, outcome: &Outcome) -> Option<String> {
    if check.stage == Stage::Parsed {
        return YAML_ERRORS
            .iter()
            .any(|error| outcome.output.contains(error))
            .then(|| "kubectl could not read the case as YAML".to_owned());
    }
    if check.stage == Stage::Accepted {
        return (!outcome.accepted)
            .then(|| "the server rejected the case, which the rule does not claim".to_owned());
    }
    let output = without_indices(&outcome.output);
    let named = check.needles.iter().any(|needle| match check.stage {
        Stage::PodSecurity(_) => {
            output.contains(&format!(": {needle} (")) || output.contains(&format!("), {needle} ("))
        }
        _ => output.lines().any(|line| matches(line, needle)),
    });
    let validated = output.contains(" is invalid:");
    let judged = outcome.accepted
        || named
        || match check.stage {
            Stage::Client => {
                ["error validating data:", "resource mapping not found"]
                    .iter()
                    .any(|answer| output.contains(answer))
                    || validated
            }
            Stage::Decoding => validated,
            Stage::Validation => validated && !output.contains("invalid label selector"),
            Stage::PodSecurity(_) => output.contains("violates PodSecurity"),
            Stage::Parsing => true,
            Stage::Warning | Stage::Storage | Stage::Accepted | Stage::Parsed => false,
        };
    let needles = check.needles.join(" or ");
    match (judged, reported, named) {
        (false, ..) => {
            Some("the server rejected the case before it checked the rule's field".to_owned())
        }
        (true, true, false) => Some(format!("reported, but the server does not say {needles}")),
        (true, false, true) => Some(format!("not reported, but the server says {needles}")),
        _ => None,
    }
}

fn without_indices(output: &str) -> String {
    let mut out = String::with_capacity(output.len());
    let mut rest = output;
    while let Some(open) = rest.find('[') {
        let (before, after) = rest.split_at(open + 1);
        out.push_str(before);
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        rest = if digits > 0 && after[digits..].starts_with(']') {
            &after[digits..]
        } else {
            after
        };
    }
    out.push_str(rest);
    out
}

fn matches(line: &str, needle: &str) -> bool {
    let mut rest = line;
    needle.split('*').all(|part| match rest.find(part) {
        Some(at) => {
            rest = &rest[at + part.len()..];
            true
        }
        None => false,
    })
}
