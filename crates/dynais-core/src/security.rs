use std::net::{IpAddr, ToSocketAddrs};
use std::path::Path;

pub const ALLOWED_GITHUB_HOSTS: &[&str] = &[
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "codeload.github.com",
    "raw.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

pub fn sanitize_cache_filename(raw: &str, max_len: usize) -> String {
    let base = Path::new(if raw.is_empty() { "icon" } else { raw })
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("icon");
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches(|c| c == '.' || c == '_');
    if trimmed.is_empty() {
        "icon".to_string()
    } else {
        trimmed.chars().take(max_len).collect()
    }
}

pub fn sanitize_toml_str(val: &str, max_len: usize) -> String {
    val.chars()
        .filter(|&c| c != '\r' && c != '\n' && c != '"' && c != '\\')
        .collect::<String>()
        .trim()
        .chars()
        .take(max_len)
        .collect()
}

pub fn is_valid_hex_color(val: &str) -> bool {
    let s = val.trim();
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

pub fn is_valid_repo_slug(slug: &str) -> bool {
    let parts: Vec<&str> = slug.split('/').collect();
    if parts.len() != 2 {
        return false;
    }
    parts.iter().all(|p| {
        !p.is_empty()
            && p.len() <= 64
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')
    })
}

pub fn parse_url_scheme_and_host(url: &str) -> Option<(&str, &str, u16)> {
    let (scheme, rest) = url.split_once("://")?;
    let authority = rest.split('/').next()?;
    let host_port = authority.rsplit('@').next()?;
    if host_port.starts_with('[') {
        let end = host_port.find(']')?;
        let host = &host_port[1..end];
        let port = if host_port.len() > end + 2 && host_port.as_bytes()[end + 1] == b':' {
            host_port[end + 2..].parse().ok()?
        } else if scheme == "https" {
            443
        } else {
            80
        };
        Some((scheme, host, port))
    } else if let Some((h, p)) = host_port.rsplit_once(':') {
        let port = p.parse().ok()?;
        Some((scheme, h, port))
    } else {
        let port = if scheme == "https" { 443 } else { 80 };
        Some((scheme, host_port, port))
    }
}

fn is_disallowed_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_multicast()
                || v4.is_broadcast()
                || v4.is_unspecified()
                || v4.octets()[0] == 0
                || (v4.octets()[0] == 100 && (v4.octets()[1] & 0b1100_0000) == 0b0100_0000)
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                || (v6.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

pub fn is_safe_public_http_url(url: &str) -> bool {
    let Some((scheme, host_raw, port)) = parse_url_scheme_and_host(url) else {
        return false;
    };
    if scheme != "http" && scheme != "https" {
        return false;
    }
    let host = host_raw.trim().to_ascii_lowercase();
    if host.is_empty()
        || host == "localhost"
        || host == "localhost.localdomain"
        || host.ends_with(".local")
    {
        return false;
    }
    let Ok(addrs) = (host.as_str(), port).to_socket_addrs() else {
        return false;
    };
    let mut count = 0usize;
    for sa in addrs {
        count += 1;
        if is_disallowed_ip(sa.ip()) {
            return false;
        }
    }
    count > 0
}

pub fn is_trusted_github_https_url(url: &str) -> bool {
    let Some((scheme, host_raw, _)) = parse_url_scheme_and_host(url) else {
        return false;
    };
    if scheme != "https" {
        return false;
    }
    let host = host_raw.to_ascii_lowercase();
    ALLOWED_GITHUB_HOSTS.contains(&host.as_str()) || host.ends_with(".githubusercontent.com")
}
