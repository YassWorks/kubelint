use std::fmt::Write;

use kubelint_schema::{KubernetesVersion, ProblemKind, Scalar, Schema, Shape};
use kubelint_source::LineIndex;

const FIXTURE: &str = include_str!("../resources/test/fixtures/validate.yaml");
/// A CustomResourceDefinition up to its `openAPIV3Schema`, which nests without limit.
const DEEP: &str = include_str!("../resources/test/fixtures/deep.yaml");

/// One line per problem: position, path, kind and the text it points at.
fn render(text: &str) -> String {
    let schema = Schema::embedded(KubernetesVersion::LATEST);
    let index = LineIndex::new(text);
    let parse = kubelint_yaml::parse(text);
    assert!(parse.errors.is_empty(), "the fixture is valid YAML");
    let mut out = String::new();
    for object in parse.documents.iter().flat_map(kubelint_k8s::objects) {
        for problem in schema.validate(object) {
            let node = problem.node();
            let kind = match problem.kind {
                ProblemKind::UnknownField { known, .. } => {
                    format!("unknown field ({} known)", known.properties.len())
                }
                ProblemKind::WrongType { expected, .. } => {
                    format!("wrong type, expected {}", describe(expected))
                }
                ProblemKind::UnsupportedValue { allowed, .. } => {
                    format!("unsupported value, allowed {}", allowed.join(", "))
                }
                ProblemKind::InvalidBase64 { .. } => "invalid base64".to_owned(),
                ProblemKind::MissingField {
                    field,
                    definition,
                    empty,
                    ..
                } => format!(
                    "{} field `{field}` of {}",
                    if empty.is_some() { "empty" } else { "missing" },
                    definition.unwrap_or("an inline object")
                ),
            };
            let at = index.line_col(text, node.range.start());
            let first_line = text[node.range].lines().next().unwrap_or_default();
            let _ = writeln!(
                out,
                "{}:{} {}: {kind}: `{first_line}`",
                at.line, at.utf8_col, problem.path
            );
        }
    }
    out
}

fn describe(shape: &Shape) -> String {
    match shape {
        Shape::Scalar(Scalar::Boolean) => "boolean".to_owned(),
        Shape::Scalar(Scalar::Integer) => "integer".to_owned(),
        Shape::Scalar(Scalar::Int32) => "32-bit integer".to_owned(),
        Shape::Scalar(Scalar::Number) => "number".to_owned(),
        Shape::Scalar(Scalar::String) => "string".to_owned(),
        Shape::Scalar(Scalar::Bytes) => "base64 string".to_owned(),
        Shape::Scalar(Scalar::DateTime) => "date-time string".to_owned(),
        Shape::Array(_) => "list".to_owned(),
        Shape::Map(_) | Shape::Object(_) => "mapping".to_owned(),
        Shape::OneOf(branches) => branches
            .iter()
            .map(describe)
            .collect::<Vec<_>>()
            .join(" or "),
        Shape::Any | Shape::Ref(_) => panic!("never expected: {shape:?}"),
    }
}

#[test]
fn reports_problems_in_the_fixture() {
    insta::assert_snapshot!(render(FIXTURE));
}

#[test]
fn deep_nesting_does_not_use_the_call_stack() {
    let depth = 3_000;
    let mut text = String::from(DEEP);
    for level in 0..depth {
        let _ = writeln!(text, "{}not:", " ".repeat(7 + level));
    }
    let _ = writeln!(text, "{}type: 1", " ".repeat(7 + depth));
    let parse = kubelint_yaml::parse(&text);
    let object = kubelint_k8s::objects(&parse.documents[0])[0];
    let problems = Schema::embedded(KubernetesVersion::LATEST).validate(object);
    let paths: Vec<_> = problems.iter().map(|p| p.path.0.len()).collect();
    assert_eq!(paths, [5 + depth + 1]);
}
