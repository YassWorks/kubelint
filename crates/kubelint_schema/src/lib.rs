//! Kubernetes API schemas.
//!
//! The schema of one Kubernetes version, read from the compact JSON form that
//! `cargo xtask import-schemas` writes, a lookup from an object's group, version and
//! kind to its definition, and the validator that checks an object against it.
//!
//! Allowed internal dependencies: `kubelint_source`, `kubelint_yaml`, `kubelint_k8s`.
//! See `docs/architecture.md`.

mod embedded;
mod enums;
mod lifecycle;
mod model;
mod validate;

pub use embedded::{KubernetesVersion, VERSIONS};
pub use lifecycle::{Deprecation, Removal, deprecation, removal};
pub use model::{
    Definition, DefinitionId, FORMAT_VERSION, Object, Scalar, Schema, SchemaError, Shape,
};
pub use validate::{FieldPath, Problem, ProblemKind, Segment};
