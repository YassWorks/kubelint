//! The names that depend on the object's `spec`: an `APIService` and a `ClusterTrustBundle`
//! with a signer.

use kubelint_k8s::{NameSyntax, Object};
use kubelint_yaml::{NodeKind, ResolvedScalar};

use super::formats::Invalid;
use super::{GENERATED_STEM_LENGTH, NameFormat, NameRule, RANDOM_LENGTH, has_placeholder};

/// What a name must be, read from the `spec` of its object.
#[derive(Debug, Clone, Copy)]
pub(super) enum SpecName<'a> {
    /// `ValidateAPIService` in `kube-aggregator/pkg/apis/apiregistration/validation`: a path
    /// segment equal to `<spec.version>.<spec.group>`.
    ApiService { version: &'a str, group: &'a str },
    /// `ValidateClusterTrustBundleName` in `pkg/apis/core/validation/names.go`: the signer
    /// with `:` for `/`, a `:`, and a DNS-1123 subdomain.
    SignerPrefixed { signer: &'a str },
    /// A `spec` that cannot be read yet (a placeholder, a value that is not a string), so
    /// the name is not checked.
    Unknown,
}

/// A `spec` field that is a plain string: `Ok(None)` when it is absent, null or empty,
/// `Err(())` when it is something kubelint cannot judge.
fn spec_text<'a>(object: Object<'a>, field: &str) -> Result<Option<&'a str>, ()> {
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

impl<'a> SpecName<'a> {
    /// The name rule of `object`, whose kind has `syntax`, or `None` when its names follow a
    /// plain format: a `ClusterTrustBundle` without a signer takes a DNS-1123 subdomain.
    pub(super) fn of(object: Object<'a>, syntax: NameSyntax) -> Option<Self> {
        Some(match syntax {
            NameSyntax::VersionGroup => {
                match (spec_text(object, "version"), spec_text(object, "group")) {
                    (Ok(Some(version)), Ok(group)) => Self::ApiService {
                        version,
                        group: group.unwrap_or_default(),
                    },
                    _ => Self::Unknown,
                }
            }
            NameSyntax::SignerPrefixed => match spec_text(object, "signerName") {
                Ok(Some(signer)) => Self::SignerPrefixed { signer },
                Ok(None) => return None,
                Err(()) => Self::Unknown,
            },
            _ => return None,
        })
    }

    /// Checks a name, or a `generateName` when `prefix` is set. `generated` also checks the
    /// name the server generates from the prefix, as it does when there is no `name`.
    pub(super) fn check(self, text: &str, prefix: bool, generated: bool) -> Result<(), Invalid> {
        self.check_text(text, prefix)?;
        if !generated {
            return Ok(());
        }
        let stem = text.get(..GENERATED_STEM_LENGTH).unwrap_or(text);
        let name = format!("{stem}{}", "a".repeat(RANDOM_LENGTH));
        self.check_text(&name, false).map_err(|invalid| match self {
            Self::ApiService { .. } => Invalid {
                reason: format!(
                    "the server adds {RANDOM_LENGTH} random characters to it, so the name \
                     never equals `{}`",
                    self.required()
                ),
                help: Some(format!(
                    "set `metadata.name: {}` instead of `generateName`",
                    self.required()
                )),
            },
            _ => Invalid {
                reason: format!(
                    "the name the server generates from its first {GENERATED_STEM_LENGTH} \
                     characters and {RANDOM_LENGTH} random ones {}",
                    invalid.reason
                ),
                help: Some(format!(
                    "shorten the prefix to at most {GENERATED_STEM_LENGTH} characters, or set \
                     `metadata.name`"
                )),
            },
        })
    }

    /// The name an `APIService` must have, or the start of a `ClusterTrustBundle` name.
    fn required(self) -> String {
        match self {
            Self::ApiService { version, group } => format!("{version}.{group}"),
            Self::SignerPrefixed { signer } => format!("{}:", signer.replace('/', ":")),
            Self::Unknown => String::new(),
        }
    }

    fn check_text(self, text: &str, prefix: bool) -> Result<(), Invalid> {
        let required = self.required();
        match self {
            Self::Unknown => Ok(()),
            Self::ApiService { .. } => {
                let help = Some(format!("name it `{required}`"));
                super::check(text, NameFormat::PathSegment).map_err(|invalid| Invalid {
                    help: help.clone(),
                    ..invalid
                })?;
                if text == required {
                    return Ok(());
                }
                Err(Invalid {
                    reason: format!(
                        "must be `spec.version` and `spec.group` joined by `.`, `{required}`"
                    ),
                    help,
                })
            }
            Self::SignerPrefixed { .. } => {
                let Some(rest) = text.strip_prefix(&required) else {
                    return Err(Invalid {
                        reason: format!("must start with `{required}`, from `spec.signerName`"),
                        help: Some(format!(
                            "start the name with `{required}`, followed by lowercase letters, \
                             digits, `-` and `.`"
                        )),
                    });
                };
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
                })
            }
        }
    }
}
