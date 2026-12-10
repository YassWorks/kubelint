use kubelint_diagnostics::{Applicability, Edit, Fix, Severity};
use kubelint_linter::{Category, EnabledRule, Linter, ObjectContext, Rule, RuleMeta, RunContext};
use kubelint_schema::KubernetesVersion;
use kubelint_source::{SourceFile, TextRange};

/// Reports every object at its `kind` value.
struct KindReporter;

static KIND_REPORTER: RuleMeta = RuleMeta {
    code: "KL9001",
    name: "kind-reporter",
    category: Category::Correctness,
    default_severity: Severity::Warning,
    default_enabled: true,
    fix: None,
    summary: "test rule",
    explanation: "test rule",
};

impl Rule for KindReporter {
    fn meta(&self) -> &'static RuleMeta {
        &KIND_REPORTER
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let object = cx.object();
        let Some(kind) = object.kind() else { return };
        let message = format!("kind {}", kind.as_str().unwrap_or("?"));
        cx.report(cx.diagnostic(kind.range, message));
    }
}

/// Reports once per run, at the start of the last object.
struct CountReporter;

static COUNT_REPORTER: RuleMeta = RuleMeta {
    code: "KL9000",
    name: "count-reporter",
    category: Category::Syntax,
    default_severity: Severity::Info,
    default_enabled: false,
    fix: None,
    summary: "test rule",
    explanation: "test rule",
};

impl Rule for CountReporter {
    fn meta(&self) -> &'static RuleMeta {
        &COUNT_REPORTER
    }

    fn check_all(&self, cx: &mut RunContext<'_>) {
        let Some(last) = cx.objects().last() else {
            return;
        };
        assert!(cx.file(last.file).is_some());
        let message = format!("{} objects", cx.objects().len());
        cx.report(cx.diagnostic(last.file, last.object.range(), message));
    }
}

/// Offers a fix for every `data` value, and one that appends an entry to `data`. Across
/// objects, it offers one for every `port` value.
struct DataFixer;

static DATA_FIXER: RuleMeta = RuleMeta {
    code: "KL9002",
    name: "data-fixer",
    category: Category::Correctness,
    default_severity: Severity::Warning,
    default_enabled: true,
    fix: Some(Applicability::Safe),
    summary: "test rule",
    explanation: "test rule",
};

impl Rule for DataFixer {
    fn meta(&self) -> &'static RuleMeta {
        &DATA_FIXER
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let Some(data) = cx.object().node().get("data") else {
            return;
        };
        let fix = |range: TextRange, replacement: &str| Fix {
            applicability: Applicability::Safe,
            edits: vec![Edit {
                range,
                replacement: replacement.to_owned(),
            }],
        };
        for entry in data.entries() {
            let key = entry.key_str().unwrap_or("?");
            let value = entry.value.range;
            cx.report(cx.diagnostic(value, key).with_fix(fix(value, "\"x\"")));
        }
        let end = TextRange::empty(data.range.end());
        cx.report(cx.diagnostic(end, "end").with_fix(fix(end, "\n  added: y")));
    }

    fn check_all(&self, cx: &mut RunContext<'_>) {
        for object in cx.objects() {
            let Some(port) = object.object.node().get_path(&["data", "port"]) else {
                continue;
            };
            let fix = Fix {
                applicability: Applicability::Safe,
                edits: vec![Edit {
                    range: port.range,
                    replacement: "1".to_owned(),
                }],
            };
            cx.report(cx.diagnostic(object.file, port.range, "all").with_fix(fix));
        }
    }
}

fn files() -> Vec<SourceFile> {
    vec![
        SourceFile::new("a.yaml", include_str!("../resources/test/engine/a.yaml")),
        SourceFile::new("b.yaml", "kind: ConfigMap\n"),
    ]
}

/// `file:start code severity message` per diagnostic.
fn summary(linter: &Linter, files: &[SourceFile]) -> Vec<String> {
    linter
        .lint(files)
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{}:{} {} {} {}",
                d.primary.file.0,
                u32::from(d.primary.range.start()),
                d.code,
                d.severity.as_str(),
                d.message
            )
        })
        .collect()
}

#[test]
fn runs_object_and_run_rules_and_sorts_findings() {
    let linter = Linter::new(vec![
        EnabledRule::new(&KindReporter),
        EnabledRule::new(&CountReporter),
    ]);
    let files = files();
    assert_eq!(linter.lint(&files).objects_checked, 4);
    assert_eq!(
        summary(&linter, &files),
        [
            "0:11 KL9001 warning kind Pod",
            "0:84 KL9001 warning kind Service",
            "0:100 KL9001 warning kind Secret",
            "1:0 KL9000 info 4 objects",
            "1:6 KL9001 warning kind ConfigMap",
        ]
    );
}

#[test]
fn severity_override_is_applied() {
    let linter = Linter::new(vec![EnabledRule {
        rule: &KindReporter,
        severity: Severity::Error,
    }]);
    let files = [SourceFile::new("c.yaml", "kind: Pod\n")];
    assert_eq!(summary(&linter, &files), ["0:6 KL9001 error kind Pod"]);
}

#[test]
fn no_files_and_no_rules() {
    let result = Linter::new(Vec::new()).lint(&files());
    assert!(result.diagnostics.is_empty());
    assert_eq!(result.objects_checked, 4);
    let result = Linter::new(vec![EnabledRule::new(&CountReporter)]).lint(&[]);
    assert!(result.diagnostics.is_empty());
}

#[test]
fn syntax_errors_are_reported_without_any_rule_enabled() {
    let files = [
        SourceFile::new("ok.yaml", "kind: Pod\n"),
        SourceFile::new(
            "bad.yaml",
            include_str!("../resources/test/engine/bad.yaml"),
        ),
    ];
    let linter = Linter::new(Vec::new());
    assert_eq!(linter.lint(&files).objects_checked, 2);
    let summary = summary(&linter, &files);
    assert_eq!(summary.len(), 2, "{summary:?}");
    assert!(
        summary
            .iter()
            .all(|line| line.starts_with("1:") && line.contains(" KL0001 error invalid YAML: ")),
        "{summary:?}"
    );
}

/// Many files mixing objects, syntax errors, duplicate keys and suppression comments, so
/// every step of the engine has findings to order. `{i}` in a template is the file's
/// index, which keeps object names unique.
fn many_files() -> Vec<SourceFile> {
    let templates = [
        include_str!("../resources/test/engine/many/pod.yaml"),
        include_str!("../resources/test/engine/many/duplicate_key.yaml"),
        include_str!("../resources/test/engine/many/syntax_error.yaml"),
        include_str!("../resources/test/engine/many/suppressed.yaml"),
    ];
    (0..64)
        .map(|i| {
            let text = templates[i % templates.len()].replace("{i}", &i.to_string());
            SourceFile::new(format!("f{i}.yaml"), text)
        })
        .collect()
}

#[test]
fn parallel_output_matches_a_single_thread_and_is_stable() {
    let mut rules: Vec<EnabledRule> = kubelint_linter::rules::ALL
        .iter()
        .map(|&rule| EnabledRule::new(rule))
        .collect();
    rules.push(EnabledRule::new(&KindReporter));
    rules.push(EnabledRule::new(&CountReporter));
    let linter = Linter::new(rules);
    let files = many_files();

    let single = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .expect("a one-thread pool")
        .install(|| summary(&linter, &files));
    assert!(single.len() > files.len(), "{single:?}");
    for _ in 0..20 {
        let parallel = rayon::ThreadPoolBuilder::new()
            .num_threads(8)
            .build()
            .expect("an eight-thread pool")
            .install(|| summary(&linter, &files));
        assert_eq!(parallel, single);
    }
}

#[test]
fn default_rules_are_the_default_enabled_built_ins() {
    let linter = Linter::with_default_rules();
    let expected = kubelint_linter::rules::ALL
        .iter()
        .filter(|r| r.meta().default_enabled)
        .count();
    assert_eq!(linter.rules().len(), expected);
}

#[test]
fn checks_the_latest_kubernetes_version_unless_told_otherwise() {
    let linter = Linter::new(Vec::new());
    assert_eq!(linter.kubernetes_version(), KubernetesVersion::LATEST);
    let first = KubernetesVersion::parse(kubelint_schema::VERSIONS[0]).expect("listed");
    assert_eq!(
        linter.with_kubernetes_version(first).kubernetes_version(),
        first
    );
}

#[test]
fn schema_rules_together_report_what_each_reports_alone() {
    use kubelint_linter::rules::correctness::{
        InvalidEnumValue, InvalidFieldType, MissingRequiredField, UnknownField,
    };
    let schema_rules: [&'static dyn Rule; 4] = [
        &UnknownField,
        &InvalidFieldType,
        &MissingRequiredField,
        &InvalidEnumValue,
    ];
    let files = [SourceFile::new(
        "schema.yaml",
        include_str!("../resources/test/engine/schema.yaml"),
    )];
    for (version, count) in [("1.34", 5), ("1.37", 4)] {
        let version = KubernetesVersion::parse(version).expect("a supported version");
        let lint = |rules: Vec<EnabledRule>| {
            Linter::new(rules)
                .with_kubernetes_version(version)
                .lint(&files)
                .diagnostics
        };
        let together = lint(schema_rules.map(EnabledRule::new).to_vec());
        let mut alone: Vec<_> = schema_rules
            .iter()
            .flat_map(|&rule| lint(vec![EnabledRule::new(rule)]))
            .collect();
        alone.sort_by_key(|d| (d.primary.range.start(), d.code));
        assert_eq!(format!("{together:?}"), format!("{alone:?}"), "{version}");
        assert_eq!(together.len(), count, "{version}: {together:?}");
    }
}

#[test]
fn fixes_that_edit_an_aliased_anchor_are_removed() {
    let files = [SourceFile::new(
        "aliased.yaml",
        include_str!("../resources/test/engine/aliased.yaml"),
    )];
    let fixable: Vec<String> = Linter::new(vec![EnabledRule::new(&DataFixer)])
        .lint(&files)
        .diagnostics
        .iter()
        .map(|d| {
            let start = u32::from(d.primary.range.start());
            format!("{start} {} {}", d.message, d.fix.is_some())
        })
        .collect();
    assert_eq!(
        fixable,
        [
            "203 port false",
            "203 port false",
            "203 copy false",
            "203 all false",
            "203 all false",
            "221 plain false",
            "221 plain false",
            "225 end false",
            "347 own true",
            "352 end true",
            "452 port true",
            "452 all true",
            "464 own true",
            "469 end true",
        ]
    );
}
