//! Span-preserving YAML parsing.
//!
//! Turns YAML text into a tree of nodes where every key, value and collection carries the
//! byte range it came from. Built on `saphyr-parser` events.
//!
//! Allowed internal dependencies: `kubelint_source`. See `docs/architecture.md`.

mod builder;
mod comments;
mod limits;
mod merge;
mod nav;
mod placeholder;
mod quoted;
mod resolve;
mod tree;

pub use builder::{Parse, ParseError, ParseErrorKind, parse};
pub use comments::Comment;
pub use placeholder::has_placeholder;
pub use resolve::ResolvedScalar;
pub use tree::{Document, Entry, Node, NodeKind, Scalar, ScalarStyle, ScalarTag};
