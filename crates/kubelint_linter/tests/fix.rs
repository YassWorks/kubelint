use kubelint_diagnostics::{Applicability, Diagnostic, Edit, Fix, Severity};
use kubelint_linter::{
    Category, EnabledRule, FixError, Fixed, Linter, ObjectContext, Rule, RuleMeta,
};
use kubelint_source::SourceFile;
use kubelint_yaml::ScalarStyle;

/// Reports each `data` value that `rewrite` changes, with the rewrite as its fix.
struct DataRule {
    meta: &'static RuleMeta,
    applicability: Applicability,
    rewrite: fn(key: &str, raw: &str, style: ScalarStyle) -> Option<String>,
}

impl Rule for DataRule {
    fn meta(&self) -> &'static RuleMeta {
        self.meta
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let Some(data) = cx.object().node().get("data") else {
            return;
        };
        for entry in data.entries() {
            let (Some(key), Some(scalar)) = (entry.key_str(), entry.value.as_scalar()) else {
                continue;
            };
            let range = entry.value.range;
            let Some(replacement) = (self.rewrite)(key, &cx.file().text()[range], scalar.style)
            else {
                continue;
            };
            let fix = Fix {
                applicability: self.applicability,
                edits: vec![Edit { range, replacement }],
            };
            cx.report(cx.diagnostic(range, key).with_fix(fix));
        }
    }
}

macro_rules! data_rule {
    ($name:ident, $code:literal, $applicability:ident, $rewrite:expr) => {
        static $name: DataRule = DataRule {
            meta: &RuleMeta {
                code: $code,
                name: "data-rule",
                category: Category::Correctness,
                default_severity: Severity::Warning,
                default_enabled: true,
                fix: Some(Applicability::$applicability),
                summary: "test rule",
                explanation: "test rule",
            },
            applicability: Applicability::$applicability,
            rewrite: $rewrite,
        };
    };
}

data_rule!(QUOTE, "KL9001", Safe, |_, raw, style| {
    (style == ScalarStyle::Plain).then(|| format!("\"{raw}\""))
});
data_rule!(UPPER, "KL9002", Unsafe, |key, raw, _| {
    (key.starts_with("upper") && raw.chars().any(|c| c.is_ascii_lowercase()))
        .then(|| raw.to_ascii_uppercase())
});
data_rule!(QUOTE_NUMBER, "KL9003", Safe, |_, raw, style| {
    (style == ScalarStyle::Plain && raw.parse::<f64>().is_ok()).then(|| format!("\"{raw}\""))
});
data_rule!(FLIP, "KL9004", Safe, |key, raw, _| {
    (key == "flip").then(|| if raw == "a" { "b" } else { "a" }.to_owned())
});
data_rule!(BREAK, "KL9005", Safe, |key, _, _| {
    (key == "break").then(|| "[".to_owned())
});

fn linter(rules: &[&'static DataRule]) -> Linter {
    Linter::new(rules.iter().map(|&rule| EnabledRule::new(rule)).collect())
}

fn data() -> SourceFile {
    SourceFile::new("data.yaml", include_str!("../resources/test/fix/data.yaml"))
}

/// `code key` per finding.
fn findings(diagnostics: &[Diagnostic]) -> Vec<String> {
    diagnostics
        .iter()
        .map(|d| format!("{} {}", d.code, d.message))
        .collect()
}

fn fix(rules: &[&'static DataRule], file: &SourceFile, applicability: Applicability) -> Fixed {
    linter(rules)
        .fix(file, applicability)
        .expect("the test rules converge")
}

#[test]
fn a_fix_that_makes_another_unnecessary_applies_alone() {
    let fixed = fix(&[&QUOTE, &QUOTE_NUMBER], &data(), Applicability::Safe);
    insta::assert_snapshot!("safe_fixes", fixed.text);
    assert_eq!(
        findings(&fixed.fixed),
        ["KL9001 plain", "KL9001 number", "KL9001 upper-plain"]
    );
    assert!(fixed.remaining.is_empty(), "{:?}", fixed.remaining);
}

#[test]
fn an_overlapping_fix_waits_for_the_next_pass() {
    let fixed = fix(&[&QUOTE, &UPPER], &data(), Applicability::Unsafe);
    insta::assert_snapshot!("unsafe_fixes", fixed.text);
    assert_eq!(
        findings(&fixed.fixed),
        [
            "KL9001 plain",
            "KL9001 number",
            "KL9002 upper",
            "KL9001 upper-plain",
            "KL9002 upper-plain",
        ]
    );
    assert!(fixed.remaining.is_empty(), "{:?}", fixed.remaining);
}

#[test]
fn unsafe_fixes_need_unsafe_applicability() {
    let fixed = fix(&[&UPPER], &data(), Applicability::Safe);
    assert_eq!(fixed.text, data().text());
    assert!(fixed.fixed.is_empty());
    assert_eq!(
        findings(&fixed.remaining),
        ["KL9002 upper", "KL9002 upper-plain"]
    );
}

#[test]
fn remaining_findings_point_into_the_fixed_text() {
    let fixed = fix(&[&QUOTE, &UPPER], &data(), Applicability::Safe);
    let remaining: Vec<&str> = fixed
        .remaining
        .iter()
        .map(|d| &fixed.text[d.primary.range])
        .collect();
    assert_eq!(remaining, ["\"abc\"", "\"abc\""]);
}

#[test]
fn fixes_that_never_converge_are_an_error() {
    let file = SourceFile::new("flip.yaml", include_str!("../resources/test/fix/flip.yaml"));
    let error = linter(&[&FLIP, &QUOTE_NUMBER])
        .fix(&file, Applicability::Safe)
        .expect_err("a flip never converges");
    assert_eq!(
        error,
        FixError::NoConvergence {
            codes: vec!["KL9004"]
        }
    );
    assert_eq!(
        error.to_string(),
        "the fixes of KL9004 did not converge after 10 passes, \
         which is a bug in kubelint: please report it"
    );
}

#[test]
fn a_fix_that_breaks_the_yaml_is_an_error() {
    let file = SourceFile::new(
        "break.yaml",
        include_str!("../resources/test/fix/break.yaml"),
    );
    let error = linter(&[&BREAK, &QUOTE])
        .fix(&file, Applicability::Safe)
        .expect_err("`[` is not YAML");
    assert_eq!(
        error,
        FixError::BrokeYaml {
            codes: vec!["KL9005"]
        }
    );
    assert_eq!(
        error.to_string(),
        "the fixes of KL9005 broke the YAML, which is a bug in kubelint: please report it"
    );
}

#[test]
fn kl1009_quotes_values_and_keeps_line_endings_and_comments() {
    let rule = *kubelint_linter::rules::ALL
        .iter()
        .find(|rule| rule.meta().code == "KL1009")
        .expect("KL1009 is built in");
    let file = SourceFile::new(
        "env.crlf.yaml",
        include_str!("../resources/test/fix/KL1009.crlf.yaml"),
    );
    let fixed = Linter::new(vec![EnabledRule::new(rule)])
        .fix(&file, Applicability::Safe)
        .expect("quoting converges");
    assert_eq!(
        fixed.text,
        include_str!("../resources/test/fix/KL1009.fixed.crlf.yaml")
    );
    assert_eq!(fixed.fixed.len(), 3);
    assert!(fixed.remaining.is_empty(), "{:?}", fixed.remaining);
}

#[test]
fn kl2002_inserts_lines_with_the_file_line_ending() {
    let rule = *kubelint_linter::rules::ALL
        .iter()
        .find(|rule| rule.meta().code == "KL2002")
        .expect("KL2002 is built in");
    let file = SourceFile::new(
        "pod.crlf.yaml",
        include_str!("../resources/test/fix/KL2002.crlf.yaml"),
    );
    let linter = Linter::new(vec![EnabledRule::new(rule)]);
    let safe = linter
        .fix(&file, Applicability::Safe)
        .expect("nothing to fix");
    assert_eq!(safe.text, file.text());
    let fixed = linter
        .fix(&file, Applicability::Unsafe)
        .expect("the fixes converge");
    assert_eq!(
        fixed.text,
        include_str!("../resources/test/fix/KL2002.fixed.crlf.yaml")
    );
    assert_eq!(fixed.fixed.len(), 3);
    assert!(fixed.remaining.is_empty(), "{:?}", fixed.remaining);
}
