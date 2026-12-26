//! The names that depend on the object's `spec`: an `APIService` and a `ClusterTrustBundle`
//! with a signer.

use kubelint_k8s::Object;
use kubelint_yaml::{NodeKind, ResolvedScalar};

use super::formats::Invalid;
use super::{GENERATED_STEM_LENGTH, NameFormat, NameRule, has_placeholder};

/// What a name must be, read from the `spec` of its object.
#[derive(Debug, Clone, Copy)]
pub(super) enum SpecName<'a> {
    /// `ValidateAPIService` in `kube-aggregator/pkg/apis/apiregistration/validation`: a path
    /// segment equal to `<spec.version>.<spec.group>`.
    ApiService { version: &'a str, group: &'a str },
    /// `ValidateClusterTrustBundleName` in `pkg/apis/core/validation/names.go`: the signer
    /// with `:` for `/`, a `:`, and a DNS-1123 subdomain.
    SignerPrefixed { signer: &'a str },
}

/// A `spec` field that is a plain string: `Ok(None)` when it is absent, null or empty,
/// `Err(())` when it is something kubelint cannot judge (a placeholder, another type).
pub(super) fn spec_text<'a>(object: Object<'a>, field: &str) -> Result<Option<&'a str>, ()> {
    let Some(node) = object.node().get_path(&["spec", field]) else {
        return Ok(None);
    };
    if node.is_kubernetes_null() {
        return Ok(None);
    }
    let NodeKind::Scalar(scalar) = &node.kind else {
        return Err(());
    };
    let text = scalar.value.as_str();
    if scalar.resolve_kubernetes() != ResolvedScalar::String || has_placeholder(text) {
        return Err(());
    }
    Ok(Some(text).filter(|text| !text.is_empty()))
}

impl SpecName<'_> {
    /// The name an `APIService` must have, or the start of a `ClusterTrustBundle` name.
    fn required(self) -> String {
        match self {
            Self::ApiService { version, group } => format!("{version}.{group}"),
            Self::SignerPrefixed { signer } => format!("{}:", signer.replace('/', ":")),
        }
    }

    /// Checks a name, or a `generateName` when `prefix` is set. `generated` also checks the
    /// name the server generates from the prefix, as it does when there is no `name`.
    pub(super) fn check(self, text: &str, prefix: bool, generated: bool) -> Result<(), Invalid> {
        let required = self.required();
        match self {
            Self::ApiService { .. } => {
                let name_it = || Some(format!("name it `{required}`"));
                NameRule::of(NameFormat::PathSegment)
                    .check(text)
                    .map_err(|invalid| Invalid {
                        help: name_it(),
                        ..invalid
                    })?;
                if generated {
                    return Err(Invalid {
                        reason: "the server adds random characters to it, so the name never \
                                 matches `spec.version` and `spec.group`"
                            .to_owned(),
                        help: Some(format!(
                            "set `metadata.name: {required}` instead of `generateName`"
                        )),
                    });
                }
                if text == required {
                    return Ok(());
                }
                Err(Invalid {
                    reason: "must be `<spec.version>.<spec.group>`".to_owned(),
                    help: name_it(),
                })
            }
            Self::SignerPrefixed { .. } => {
                let Some(rest) = text.strip_prefix(&required) else {
                    return Err(Invalid {
                        reason: "must start with `spec.signerName`, with `:` for `/`, and a `:`"
                            .to_owned(),
                        help: Some(format!("start the name with `{required}`")),
                    });
                };
                if generated && required.len() >= GENERATED_STEM_LENGTH {
                    return Err(Invalid {
                        reason: format!(
                            "the server keeps only its first {GENERATED_STEM_LENGTH} \
                             characters, which cut the signer short"
                        ),
                        help: Some("set `metadata.name` instead of `generateName`".to_owned()),
                    });
                }
                let rule = NameRule {
                    prefix,
                    ..NameRule::of(NameFormat::Subdomain)
                };
                rule.check(rest).map_err(|invalid| Invalid {
                    reason: format!("the part after `{required}` {}", invalid.reason),
                    help: Some(format!(
                        "use lowercase letters, digits, `-` and `.` after `{required}`, each \
                         part between dots starting and ending with a letter or digit"
                    )),
                })?;
                let generated_rule = NameRule {
                    generated,
                    stem: GENERATED_STEM_LENGTH.saturating_sub(required.len()),
                    ..rule
                };
                generated_rule.check(rest).map_err(|_| Invalid {
                    reason: "the name the server generates from it has a part between dots \
                             that starts with `-`"
                        .to_owned(),
                    help: Some(
                        "end the prefix with a letter or digit, or set `metadata.name`".to_owned(),
                    ),
                })
            }
        }
    }
}
