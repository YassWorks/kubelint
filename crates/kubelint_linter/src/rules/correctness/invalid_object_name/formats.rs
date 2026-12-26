//! The name formats of the built-in kinds whose names are not DNS names or path segments.

use std::net::IpAddr;

use kubelint_k8s::{MAX_SUBDOMAIN_LENGTH, is_dns1035_label, is_dns1123_subdomain};

/// `ValidateIPAddressName` in `pkg/apis/networking/validation`: an IP address without a
/// zone, written as Go's `netip.Addr.String` prints it.
pub(super) fn check_ip_address(name: &str) -> Result<(), String> {
    let Ok(ip) = name.parse::<IpAddr>() else {
        return Err(if has_leading_zero(name) {
            "must not have leading zeros".to_owned()
        } else {
            "must be an IPv4 or IPv6 address".to_owned()
        });
    };
    if let IpAddr::V6(v6) = ip
        && v6.to_ipv4_mapped().is_some()
    {
        return Err("must not be an IPv4-mapped IPv6 address".to_owned());
    }
    if ip.to_string() != name {
        return Err("must be written in canonical form".to_owned());
    }
    Ok(())
}

/// The address `name` stands for, written as the server wants it: the canonical form, or
/// the IPv4 address of an IPv4-mapped one.
pub(super) fn canonical_ip_address(name: &str) -> Option<String> {
    let ip = match name.parse::<IpAddr>().ok()? {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(IpAddr::V6(v6), IpAddr::V4),
        ip @ IpAddr::V4(_) => ip,
    };
    Some(ip.to_string())
}

/// An IPv4 address with a part that starts with `0` and has more digits: `010.0.0.1`.
pub(super) fn has_leading_zero(name: &str) -> bool {
    let parts: Vec<&str> = name.split('.').collect();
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
pub(super) fn check_group_resource(name: &str) -> Result<(), String> {
    let Some((group, resource)) = name.rsplit_once('.') else {
        return Err("must have the form `<group>.<resource>`".to_owned());
    };
    is_dns1123_subdomain(group)
        .map_err(|error| format!("the group before the last `.` {error}"))?;
    is_dns1035_label(resource).map_err(|error| format!("the resource after the last `.` {error}"))
}

/// `IsConfigMapKey` in `apimachinery/pkg/util/validation`, with the checks in its order.
pub(super) fn check_config_map_key(name: &str) -> Result<(), String> {
    if name.len() > MAX_SUBDOMAIN_LENGTH {
        return Err(format!(
            "must be no more than {MAX_SUBDOMAIN_LENGTH} characters"
        ));
    }
    if !name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err("must contain only letters, digits, `-`, `_` and `.`".to_owned());
    }
    match name {
        "." | ".." => Err(format!("may not be `{name}`")),
        _ if name.starts_with("..") => Err("may not start with `..`".to_owned()),
        _ => Ok(()),
    }
}
