//! KL1102 `invalid-field-type`.

use std::borrow::Cow;
use std::collections::HashSet;

use kubelint_diagnostics::{Applicability, Severity};
use kubelint_k8s::Object;
use kubelint_schema::{ProblemKind, Scalar, Schema, Shape};
use kubelint_source::TextRange;
use kubelint_yaml::{Node, NodeKind, ResolvedScalar};

use super::invalid_label::label_maps;
use super::invalid_resource_quantity::quantity_values;
use super::non_string_env_value::env_values;
use super::{has_placeholder, quote_advice, quote_fix};
use crate::rules::object_subject;
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports a value whose type the schema of the field does not accept, such as a quoted
/// number for `replicas` or a single string for `args`. The API server fails to decode
/// the whole object.
///
/// A scalar that KL1007, KL1009 or KL1010 checks (a resource quantity, an env var
/// value, a label value) is left to that rule, whether or not it is enabled, and so is
/// a scalar with a template placeholder.
pub struct InvalidFieldType;

static META: RuleMeta = RuleMeta {
    code: "KL1102",
    name: "invalid-field-type",
    category: Category::Correctness,
    default_severity: Severity::Error,
    default_enabled: true,
    fix: Some(Applicability::Safe),
    summary: "A value of the wrong type for its field.",
    explanation: include_str!("invalid_field_type.md"),
};

impl Rule for InvalidFieldType {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        let object = cx.object();
        let schema = Schema::embedded(cx.kubernetes_version());
        let mut checked_elsewhere = None;
        for problem in cx.schema_problems() {
            let ProblemKind::WrongType { value, expected } = problem.kind else {
                continue;
            };
            if let Some(scalar) = value.as_scalar()
                && (has_placeholder(&scalar.value)
                    || checked_elsewhere
                        .get_or_insert_with(|| scalars_of_other_rules(object))
                        .contains(&value.range))
            {
                continue;
            }
            let message = format!(
                "`{}` of {} must be {}, not {}",
                problem.path,
                object_subject(object),
                expected_name(schema, expected),
                actual_name(value, expected)
            );
            let mut diagnostic = cx
                .diagnostic(value.range, message)
                .with_help(help(expected, value));
            if matches!(expected, Shape::Scalar(Scalar::String))
                && let Some(fix) = quote_fix(cx.file().text(), value)
            {
                diagnostic = diagnostic.with_fix(fix);
            }
            cx.report(diagnostic);
        }
    }
}

/// Where the scalars that KL1007, KL1009 and KL1010 check are. A range, not a node,
/// because an alias copies the node and keeps the anchor's range.
fn scalars_of_other_rules(object: Object<'_>) -> HashSet<TextRange> {
    let quantities = quantity_values(object)
        .into_iter()
        .map(|quantity| quantity.value);
    let env = env_values(object).into_iter().map(|(_, _, value)| value);
    let labels = label_maps(object)
        .into_iter()
        .flat_map(|(map, _)| map.entries().map(|entry| &entry.value));
    quantities
        .chain(env)
        .chain(labels)
        .map(|node| node.range)
        .collect()
}

/// `expected` comes from the validator, so it is never [`Shape::Ref`] or [`Shape::Any`].
fn expected_name(schema: &Schema, expected: &Shape) -> Cow<'static, str> {
    Cow::Borrowed(match expected {
        Shape::Scalar(Scalar::Boolean) => "a boolean",
        Shape::Scalar(Scalar::Integer) => "an integer",
        Shape::Scalar(Scalar::Int32) => "a 32-bit integer",
        Shape::Scalar(Scalar::Number) => "a number",
        Shape::Scalar(Scalar::String) => "a string",
        Shape::Scalar(Scalar::Bytes) => "a base64 string",
        Shape::Scalar(Scalar::DateTime) => "an RFC 3339 time string",
        Shape::Array(_) => "a list",
        Shape::Map(_) | Shape::Object(_) | Shape::Any | Shape::Ref(_) => "a mapping",
        Shape::OneOf(branches) => {
            let names: Vec<_> = branches
                .iter()
                .map(|branch| expected_name(schema, schema.resolve(branch)))
                .collect();
            return Cow::Owned(names.join(" or "));
        }
    })
}

/// The validator skips null values, so `value` is never null.
fn actual_name(value: &Node, expected: &Shape) -> &'static str {
    let integer = has_scalar(expected, &[Scalar::Integer, Scalar::Int32]);
    match &value.kind {
        NodeKind::Mapping(_) => "a mapping",
        NodeKind::Sequence(_) => "a list",
        NodeKind::Null => "null",
        NodeKind::Scalar(scalar) => match scalar.resolve_kubernetes() {
            ResolvedScalar::Null => "null",
            ResolvedScalar::Bool(_) => "a boolean",
            number if integer && is_whole(number) => "a number outside its range",
            ResolvedScalar::Float(float) if integer && float.is_finite() => "a fraction",
            ResolvedScalar::Int(_) | ResolvedScalar::Uint(_) => "an integer",
            ResolvedScalar::Float(_) => "a number",
            ResolvedScalar::String => "a string",
        },
    }
}

/// Whether `expected`, or one of its branches, is one of `scalars`.
fn has_scalar(expected: &Shape, scalars: &[Scalar]) -> bool {
    match expected {
        Shape::Scalar(scalar) => scalars.contains(scalar),
        Shape::OneOf(branches) => branches.iter().any(|branch| has_scalar(branch, scalars)),
        _ => false,
    }
}

fn is_whole(value: ResolvedScalar) -> bool {
    match value {
        ResolvedScalar::Int(_) | ResolvedScalar::Uint(_) => true,
        ResolvedScalar::Float(float) => float.is_finite() && float.fract() == 0.0,
        _ => false,
    }
}

fn help(expected: &Shape, value: &Node) -> String {
    let Some(scalar) = value.as_scalar() else {
        return "write a value of that type".to_owned();
    };
    let text = scalar.value.trim();
    let resolved = scalar.resolve_kubernetes();
    let plain = !scalar.value.contains(['"', '\\']);
    let (remove_tag, unquote) = if scalar.tag.is_some() {
        (
            "remove the tag and ",
            "write the value without a tag or quotes",
        )
    } else {
        ("", "remove the quotes")
    };
    let generic = || format!("{remove_tag}write a value of that type");
    match (expected, resolved) {
        (Shape::Scalar(Scalar::Bytes), _) => {
            format!("{remove_tag}write the value in base64, in quotes")
        }
        (Shape::Scalar(Scalar::DateTime), _) => {
            format!("{remove_tag}write the time in quotes, such as `\"2024-01-31T12:00:00Z\"`")
        }
        (Shape::Scalar(Scalar::String), _) if plain => {
            format!("{}: `\"{}\"`", quote_advice(scalar), scalar.value)
        }
        (Shape::Array(items), ResolvedScalar::String)
            if plain
                && !scalar.value.is_empty()
                && matches!(**items, Shape::Scalar(Scalar::String)) =>
        {
            format!("write it as a list: `[\"{}\"]`", scalar.value)
        }
        (expected, number) if is_whole(number) && has_scalar(expected, &[Scalar::Int32]) => {
            format!("write a number from {} to {}", i32::MIN, i32::MAX)
        }
        (Shape::Scalar(Scalar::Integer | Scalar::Int32), ResolvedScalar::String) => {
            match text.parse::<i32>() {
                Ok(number) => format!("{unquote}: `{number}`"),
                Err(_) => generic(),
            }
        }
        (Shape::Scalar(Scalar::Number), ResolvedScalar::String)
            if text.parse::<f64>().is_ok_and(f64::is_finite) =>
        {
            format!("{unquote}: `{text}`")
        }
        (Shape::Scalar(Scalar::Boolean), ResolvedScalar::String)
            if matches!(text, "true" | "false") =>
        {
            format!("{unquote}: `{text}`")
        }
        _ => generic(),
    }
}
