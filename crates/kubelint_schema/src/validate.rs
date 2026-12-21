use std::collections::HashSet;
use std::fmt;

use kubelint_k8s::{Object as K8sObject, is_base64};
use kubelint_yaml::{Entry, Node, NodeKind, ResolvedScalar};

use crate::{Scalar, Schema, Shape, enums};

/// A place in an object where the schema and the YAML disagree.
#[derive(Debug, Clone)]
pub struct Problem<'a> {
    pub kind: ProblemKind<'a>,
    /// The field the problem is about, from the object's root: the unknown key, the
    /// value of the wrong type, or the missing field.
    pub path: FieldPath<'a>,
}

#[derive(Debug, Clone)]
pub enum ProblemKind<'a> {
    /// A key that a closed object does not define. `known` holds the keys it does.
    /// `mapping`'s entries include those a merge key (`<<`) brings in.
    UnknownField {
        key: &'a Node,
        known: &'a crate::Object,
        mapping: &'a Node,
    },
    /// A value the field's shape does not accept. `expected` is never [`Shape::Ref`].
    WrongType {
        value: &'a Node,
        expected: &'a Shape,
    },
    /// A string outside the values the API server accepts for its field, from a
    /// hand-written table, as the OpenAPI documents list none.
    UnsupportedValue {
        value: &'a Node,
        allowed: &'static [&'static str],
    },
    /// A string in a `byte` field (Secret `data`, `caBundle`) that is not the base64 the
    /// server decodes it from.
    InvalidBase64 { value: &'a Node },
    /// A required field that is missing, null or empty in `object`: a mapping, or a null
    /// list item, which the API server decodes as an empty object. `definition` names
    /// the definition that requires it (`io.k8s.api.core.v1.Container`), or is `None`
    /// for an object written inline in another definition. `empty` is the value when it
    /// is an empty string or list of the field's type (`name: ""`). As for a missing
    /// field, the API server's validation decides whether it rejects that.
    MissingField {
        object: &'a Node,
        field: &'a str,
        definition: Option<&'a str>,
        empty: Option<&'a Node>,
    },
}

impl<'a> Problem<'a> {
    /// The node the problem points at: the unknown key, the value of the wrong type, or
    /// the mapping that lacks the field.
    pub fn node(&self) -> &'a Node {
        match self.kind {
            ProblemKind::UnknownField { key: node, .. }
            | ProblemKind::WrongType { value: node, .. }
            | ProblemKind::UnsupportedValue { value: node, .. }
            | ProblemKind::InvalidBase64 { value: node }
            | ProblemKind::MissingField { object: node, .. } => node,
        }
    }
}

/// A field path as the API server writes it: `spec.containers[0].resources.limits[cpu]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FieldPath<'a>(pub Vec<Segment<'a>>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Segment<'a> {
    Field(&'a str),
    Index(usize),
    /// A key of a map, such as a label or a resource name.
    Key(&'a str),
}

impl fmt::Display for FieldPath<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, segment) in self.0.iter().enumerate() {
            match segment {
                Segment::Field(name) if i == 0 => f.write_str(name)?,
                Segment::Field(name) => write!(f, ".{name}")?,
                Segment::Index(index) => write!(f, "[{index}]")?,
                Segment::Key(key) => write!(f, "[{key}]")?,
            }
        }
        Ok(())
    }
}

/// One node to check. `depth` is the length of the path above it.
struct Visit<'a> {
    node: &'a Node,
    shape: &'a Shape,
    segment: Option<Segment<'a>>,
    depth: usize,
}

impl Schema {
    /// Checks `object` against the definition of its kind. An object whose kind this
    /// version does not define (a custom resource, a removed or newer API version) or
    /// that has no readable kind gives no problem. A null value is unset, except as an
    /// item of a list of objects, where it is an empty object. Of a key written twice in
    /// a mapping, only the last value is checked, as only that one reaches the server.
    ///
    /// ```
    /// use kubelint_schema::{KubernetesVersion, ProblemKind, Schema};
    ///
    /// let parse = kubelint_yaml::parse("apiVersion: v1\nkind: ConfigMap\ndata: {a: 1}\n");
    /// let object = kubelint_k8s::objects(&parse.documents[0])[0];
    /// let problems = Schema::embedded(KubernetesVersion::LATEST).validate(object);
    /// assert_eq!(problems[0].path.to_string(), "data[a]");
    /// assert!(matches!(problems[0].kind, ProblemKind::WrongType { .. }));
    /// ```
    pub fn validate<'a>(&'a self, object: K8sObject<'a>) -> Vec<Problem<'a>> {
        let Some(id) = object.gvk().and_then(|gvk| self.lookup(gvk)) else {
            return Vec::new();
        };
        let mut problems = Vec::new();
        let mut path = Vec::new();
        let root = self.definition(id);
        let mut stack = vec![Visit {
            node: object.node(),
            shape: &root.shape,
            segment: None,
            depth: 0,
        }];
        while let Some(visit) = stack.pop() {
            path.truncate(visit.depth);
            path.extend(visit.segment);
            let node = visit.node;
            let definition = || match visit.segment {
                None => Some(root.name.as_str()),
                Some(_) => self.resolve_named(visit.shape).1,
            };
            if node.is_kubernetes_null() {
                // The API server decodes a null list item as an empty object.
                if let (Some(Segment::Index(_)), Shape::Object(fields)) =
                    (visit.segment, self.resolve(visit.shape))
                {
                    self.missing_fields(fields, definition, node, &path, &mut problems);
                }
                continue;
            }
            let Some(shape) = self.accepting(visit.shape, node) else {
                problems.push(Problem {
                    kind: ProblemKind::WrongType {
                        value: node,
                        expected: self.resolve(visit.shape),
                    },
                    path: FieldPath(path.clone()),
                });
                continue;
            };
            let depth = path.len();
            match (shape, &node.kind) {
                (Shape::Array(items), NodeKind::Sequence(nodes)) => {
                    stack.extend(nodes.iter().enumerate().map(|(index, item)| Visit {
                        node: item,
                        shape: items,
                        segment: Some(Segment::Index(index)),
                        depth,
                    }));
                }
                (Shape::Map(values), NodeKind::Mapping(entries)) => {
                    stack.extend(last_entries(entries).map(|(key, entry)| Visit {
                        node: &entry.value,
                        shape: values,
                        segment: Some(Segment::Key(key)),
                        depth,
                    }));
                }
                (Shape::Object(fields), NodeKind::Mapping(entries)) => {
                    for (key, entry) in last_entries(entries) {
                        match fields.properties.get(key) {
                            Some(field) => {
                                if let Some(allowed) = unsupported(definition, key, &entry.value) {
                                    problems.push(Problem {
                                        kind: ProblemKind::UnsupportedValue {
                                            value: &entry.value,
                                            allowed,
                                        },
                                        path: FieldPath(with(&path, Segment::Field(key))),
                                    });
                                }
                                stack.push(Visit {
                                    node: &entry.value,
                                    shape: field,
                                    segment: Some(Segment::Field(key)),
                                    depth,
                                });
                            }
                            None => problems.push(Problem {
                                kind: ProblemKind::UnknownField {
                                    key: &entry.key,
                                    known: fields,
                                    mapping: node,
                                },
                                path: FieldPath(with(&path, Segment::Field(key))),
                            }),
                        }
                    }
                    self.missing_fields(fields, definition, node, &path, &mut problems);
                }
                (Shape::Scalar(Scalar::Bytes), NodeKind::Scalar(scalar))
                    if !is_base64(&scalar.value) =>
                {
                    problems.push(invalid_base64(node, &path));
                }
                _ => {}
            }
        }
        problems.sort_by_key(|problem| problem.node().range.start());
        problems
    }

    /// The shape that `node` is checked against inside `shape`, or `None` when `shape`
    /// does not accept it. A `oneOf` takes its first branch that accepts the node.
    fn accepting<'a>(&'a self, shape: &'a Shape, node: &Node) -> Option<&'a Shape> {
        let shape = self.resolve(shape);
        let accepted = match (shape, &node.kind) {
            (Shape::Any, _)
            | (Shape::Array(_), NodeKind::Sequence(_))
            | (Shape::Map(_) | Shape::Object(_), NodeKind::Mapping(_)) => true,
            (Shape::Scalar(scalar), NodeKind::Scalar(value)) => {
                accepts(*scalar, value.resolve_kubernetes())
            }
            (Shape::OneOf(branches), _) => {
                return branches
                    .iter()
                    .find_map(|branch| self.accepting(branch, node));
            }
            _ => false,
        };
        accepted.then_some(shape)
    }
}

/// Which decoded YAML values the API server accepts for a scalar type. `kubectl` sends
/// an integral float such as `1.0` or `1e2` as a JSON integer, which an integer field
/// takes when it fits.
fn accepts(scalar: Scalar, value: ResolvedScalar) -> bool {
    match (scalar, value) {
        (Scalar::Boolean, ResolvedScalar::Bool(_))
        | (Scalar::String | Scalar::Bytes | Scalar::DateTime, ResolvedScalar::String)
        | (Scalar::Integer, ResolvedScalar::Int(_))
        | (Scalar::Number, ResolvedScalar::Int(_) | ResolvedScalar::Uint(_)) => true,
        (Scalar::Number, ResolvedScalar::Float(float)) => float.is_finite(),
        (Scalar::Integer, ResolvedScalar::Float(float)) => {
            float.fract() == 0.0 && float.abs() < 2f64.powi(63)
        }
        (Scalar::Int32, ResolvedScalar::Int(int)) => i32::try_from(int).is_ok(),
        (Scalar::Int32, ResolvedScalar::Float(float)) => {
            float.fract() == 0.0 && (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&float)
        }
        _ => false,
    }
}

/// The entries of a mapping with a string key, each key once with its last value, in
/// reverse order.
fn last_entries(entries: &[Entry]) -> impl Iterator<Item = (&str, &Entry)> {
    let mut seen = HashSet::new();
    entries
        .iter()
        .rev()
        .filter_map(|entry| Some((entry.key_str()?, entry)))
        .filter(move |(key, _)| seen.insert(*key))
}

/// The values the API server accepts for `field` of the object that `definition` names,
/// when `value` is a string outside them. A value of another type is a wrong type. An
/// empty string counts only for a field without a default, as the server fills in the
/// others like a null before it validates.
fn unsupported<'a>(
    definition: impl FnOnce() -> Option<&'a str>,
    field: &str,
    value: &Node,
) -> Option<&'static [&'static str]> {
    if !enums::has_allowed_values(field) {
        return None;
    }
    let (allowed, empty) = enums::allowed_values(definition()?, field)?;
    let scalar = value.as_scalar()?;
    let is_string = scalar.resolve_kubernetes() == ResolvedScalar::String;
    let text = scalar.value.as_str();
    (is_string && (empty == enums::Empty::Rejected || !text.is_empty()) && !allowed.contains(&text))
        .then_some(allowed)
}

impl Schema {
    /// `definition` names the definition of `fields`, and runs only when one is missing
    /// or empty. An empty value of the wrong type is a wrong type, not an empty field.
    fn missing_fields<'a>(
        &self,
        fields: &'a crate::Object,
        definition: impl FnOnce() -> Option<&'a str>,
        object: &'a Node,
        path: &[Segment<'a>],
        problems: &mut Vec<Problem<'a>>,
    ) {
        let mut missing = (fields.required.iter())
            .filter_map(|field| match object.get(field) {
                Some(value) if value.is_kubernetes_empty() => {
                    let shape = fields.properties.get(field)?;
                    let accepted = self.accepting(shape, value).is_some();
                    accepted.then_some((field, Some(value)))
                }
                value => (value.is_none_or(Node::is_kubernetes_null)).then_some((field, None)),
            })
            .peekable();
        if missing.peek().is_none() {
            return;
        }
        let definition = definition();
        problems.extend(missing.map(|(field, empty)| Problem {
            kind: ProblemKind::MissingField {
                object,
                field,
                definition,
                empty,
            },
            path: FieldPath(with(path, Segment::Field(field))),
        }));
    }
}

fn invalid_base64<'a>(value: &'a Node, path: &[Segment<'a>]) -> Problem<'a> {
    Problem {
        kind: ProblemKind::InvalidBase64 { value },
        path: FieldPath(path.to_vec()),
    }
}

fn with<'a>(path: &[Segment<'a>], last: Segment<'a>) -> Vec<Segment<'a>> {
    let mut path = path.to_vec();
    path.push(last);
    path
}
