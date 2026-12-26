//! The name formats of the built-in kinds whose names are not DNS names or path segments.

use std::net::IpAddr;

use kubelint_k8s::{MAX_SUBDOMAIN_LENGTH, is_dns1035_label, is_dns1123_subdomain};

/// A name format of a kind's own.
#[derive(Debug, Clone, Copy)]
pub(super) enum OwnFormat {
    /// An `IPAddress`: the address in canonical form.
    IpAddress,
    /// A `StorageVersion`: `<group>.<resource>`.
    GroupResource,
    /// A `LeaseCandidate`: a ConfigMap key.
    ConfigMapKey,
}

/// Why a name breaks its format, and how to fix it when the format knows.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Invalid {
    pub(super) reason: String,
    pub(super) help: Option<String>,
}

impl From<String> for Invalid {
    fn from(reason: String) -> Self {
        Self { reason, help: None }
    }
}

fn invalid(reason: impl Into<String>, help: impl Into<String>) -> Invalid {
    Invalid {
        reason: reason.into(),
        help: Some(help.into()),
    }
}

impl OwnFormat {
    /// The longest name allowed, in bytes.
    pub(super) fn max_len(self) -> usize {
        match self {
            Self::ConfigMapKey => MAX_SUBDOMAIN_LENGTH,
            Self::IpAddress | Self::GroupResource => usize::MAX,
        }
    }

    /// Whether the server makes a name from a `generateName` by adding random characters.
    /// An `IPAddress` takes its `generateName` as the name (`noopNameGenerator` in
    /// `pkg/registry/networking/ipaddress/strategy.go`).
    pub(super) fn generates_names(self) -> bool {
        !matches!(self, Self::IpAddress)
    }

    /// What a name may be, in plain words.
    pub(super) fn allowed(self) -> &'static str {
        match self {
            Self::IpAddress => "an IP address in canonical form",
            Self::GroupResource => "`<group>.<resource>`",
            Self::ConfigMapKey => "letters, digits, `-`, `_` and `.`",
        }
    }

    pub(super) fn check(self, name: &str) -> Result<(), Invalid> {
        match self {
            Self::IpAddress => check_ip_address(name),
            Self::GroupResource => check_group_resource(name),
            Self::ConfigMapKey => check_config_map_key(name),
        }
    }
}

/// `IsValidIP` in `apimachinery/pkg/util/validation/ip.go`: an IP address without a zone,
/// written as `net.IP.String` prints it.
fn check_ip_address(name: &str) -> Result<(), Invalid> {
    let Ok(ip) = name.parse::<IpAddr>() else {
        return Err(if has_leading_zero(name) {
            invalid(
                "must not have leading zeros",
                "remove the leading zeros from each part of the address",
            )
        } else {
            invalid(
                "must be an IPv4 or IPv6 address",
                "use the IP address the object stands for, such as `10.96.0.10` or `2001:db8::a`",
            )
        });
    };
    if let IpAddr::V6(v6) = ip
        && let Some(v4) = v6.to_ipv4_mapped()
    {
        return Err(invalid(
            "must not be an IPv4-mapped IPv6 address",
            format!("write the address as `{v4}`"),
        ));
    }
    let canonical = ip.to_string();
    if canonical != name {
        return Err(invalid(
            "must be written in canonical form",
            format!("write the address as `{canonical}`"),
        ));
    }
    Ok(())
}

/// Whether the IPv4 address at the end of `name` has a part that starts with `0` and has
/// more digits: `010.0.0.1`, `::ffff:010.0.0.1`.
fn has_leading_zero(name: &str) -> bool {
    let v4 = name.rsplit(':').next().unwrap_or(name);
    let parts: Vec<&str> = v4.split('.').collect();
    parts.len() == 4
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
        && parts
            .iter()
            .any(|part| part.len() > 1 && part.starts_with('0'))
}

/// `ValidateStorageVersionName` in `pkg/apis/apiserverinternal/validation`: a DNS-1123
/// subdomain for the group and a DNS-1035 label for the resource, split at the last `.`.
fn check_group_resource(name: &str) -> Result<(), Invalid> {
    let help = "use the API group, a `.` and the resource, such as `apps.deployments`";
    let Some((group, resource)) = name.rsplit_once('.') else {
        return Err(invalid("must have the form `<group>.<resource>`", help));
    };
    is_dns1123_subdomain(group)
        .map_err(|error| invalid(format!("the group before the last `.` {error}"), help))?;
    is_dns1035_label(resource).map_err(|error| {
        invalid(
            format!("the resource after the last `.` {error}"),
            "write the resource with at most 63 lowercase letters, digits and `-`, starting \
             with a letter",
        )
    })
}

/// `IsConfigMapKey` in `apimachinery/pkg/util/validation`, with the checks in its order.
fn check_config_map_key(name: &str) -> Result<(), Invalid> {
    if name.len() > MAX_SUBDOMAIN_LENGTH {
        return Err(invalid(
            format!("must be no more than {MAX_SUBDOMAIN_LENGTH} characters"),
            format!("shorten it to at most {MAX_SUBDOMAIN_LENGTH} characters"),
        ));
    }
    if !name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(invalid(
            "must contain only letters, digits, `-`, `_` and `.`",
            format!("use only {}", OwnFormat::ConfigMapKey.allowed()),
        ));
    }
    let start = "start it with a letter, a digit, `-`, `_` or a single `.`";
    match name {
        "." | ".." => Err(invalid(format!("may not be `{name}`"), start)),
        _ if name.starts_with("..") => Err(invalid("may not start with `..`", start)),
        _ => Ok(()),
    }
}
