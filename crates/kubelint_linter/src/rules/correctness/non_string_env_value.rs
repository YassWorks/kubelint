//! KL1009 `non-string-env-value`.

use kubelint_diagnostics::{Applicability, Edit, Fix, Severity};
use kubelint_k8s::{Container, Object, PodSpec};
use kubelint_yaml::{Node, NodeKind, ResolvedScalar};

use crate::rules::container_subject;
use crate::{Category, ObjectContext, Rule, RuleMeta};

/// Reports a container env var whose `value` YAML reads as a number or a boolean.
///
/// `EnvVar.value` is a string in the Kubernetes API, and the decoder does not convert:
/// `value: 8080` or `value: yes` makes the whole object fail to decode. Null (no value)
/// is an empty string and is fine; mappings and sequences are schema problems.
pub struct NonStringEnvValue;

static META: RuleMeta = RuleMeta {
    code: "KL1009",
    name: "non-string-env-value",
    category: Category::Correctness,
    default_severity: Severity::Error,
    default_enabled: true,
    fix: Some(Applicability::Safe),
    summary: "An env var value that YAML reads as a number or boolean.",
    explanation: include_str!("non_string_env_value.md"),
};

impl Rule for NonStringEnvValue {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn check_object(&self, cx: &mut ObjectContext<'_>) {
        for (container, var, value) in env_values(cx.object()) {
            let NodeKind::Scalar(scalar) = &value.kind else {
                continue;
            };
            let type_name = match scalar.resolve_kubernetes() {
                ResolvedScalar::Null | ResolvedScalar::String => continue,
                ResolvedScalar::Bool(_) => "a boolean",
                ResolvedScalar::Int(_) | ResolvedScalar::Uint(_) | ResolvedScalar::Float(_) => {
                    "a number"
                }
            };
            let var_name = match var.get("name").and_then(Node::as_str) {
                Some(name) => format!("env var `{name}`"),
                None => "an env var".to_owned(),
            };
            let message = format!(
                "{} sets {var_name} to a value that YAML reads as {type_name}, not a string",
                container_subject(container)
            );
            let help = format!("quote the value: `value: \"{}\"`", scalar.value);
            let mut diagnostic = cx.diagnostic(value.range, message).with_help(help);
            let text = cx.file().text();
            if text[value.range] == scalar.value && !has_tag(&text[..value.range.start().into()]) {
                diagnostic = diagnostic.with_fix(Fix {
                    applicability: Applicability::Safe,
                    edits: vec![Edit {
                        range: value.range,
                        replacement: format!("\"{}\"", scalar.value),
                    }],
                });
            }
            cx.report(diagnostic);
        }
    }
}

/// Whether the scalar that starts right after `before` has an explicit tag, such as
/// `!!int` or `!<tag:yaml.org,2002:int>`. The scalar's range leaves the tag and the
/// anchor out, and quoting a tagged value does not make it a string: kubectl rejects
/// `!!int "12"`. In flow style a tag can follow the `:` of its key with no space.
fn has_tag(before: &str) -> bool {
    let mut rest = before.trim_end();
    loop {
        if rest.ends_with('>') {
            return true;
        }
        let start = rest
            .char_indices()
            .rev()
            .find(|&(_, c)| c.is_whitespace() || matches!(c, ':' | ',' | '[' | '{'))
            .map_or(0, |(index, c)| index + c.len_utf8());
        let token = &rest[start..];
        if token.starts_with('!') {
            return true;
        }
        if !token.starts_with('&') {
            return false;
        }
        rest = rest[..start].trim_end();
    }
}

/// The `value` of every env var of every container, with the container and the var.
pub(super) fn env_values(object: Object<'_>) -> Vec<(Container<'_>, &Node, &Node)> {
    let containers = object.pod_spec().into_iter().flat_map(PodSpec::containers);
    containers
        .flat_map(|container| {
            let vars = container.env().into_iter().flat_map(Node::items);
            vars.filter_map(move |var| Some((container, var, var.get("value")?)))
        })
        .collect()
}
