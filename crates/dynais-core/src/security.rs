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
            && !matches!(*p, "." | "..")
            && p.len() <= 64
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')
    })
}

use std::io::{self, Read};
use std::net::SocketAddr;
use std::time::{Duration, Instant};
use url::{Host, Url};

#[derive(Clone, Copy, PartialEq)]
pub enum Purpose {
    Cover,
    Github,
    Font,
}

fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
            !(v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_documentation()
                || a == 0
                || a >= 224
                || (a == 100 && (64..128).contains(&b))
                || (a == 198 && (18..=19).contains(&b))
                || (a == 192 && ((b == 0 && c == 0) || (b == 88 && c == 99))))
        }
        IpAddr::V6(v) => {
            if let Some(v4) = v.to_ipv4_mapped() {
                return public(v4.into());
            }
            let [a, b, ..] = v.segments();
            (0x2000..0x4000).contains(&a)
                && a != 0x2002
                && !(a == 0x2001 && (b < 0x200 || b == 0xdb8))
                && a & 0xfff0 != 0x3ff0
        }
    }
}

fn permitted(u: &Url, p: Purpose) -> bool {
    if !u.username().is_empty() || u.password().is_some() || !matches!(u.scheme(), "http" | "https")
    {
        return false;
    }
    let Some(host) = u.host() else { return false };
    if p != Purpose::Cover {
        if u.scheme() != "https" || u.port_or_known_default() != Some(443) {
            return false;
        }
        return matches!(host,Host::Domain(name) if match p {
            Purpose::Github=>ALLOWED_GITHUB_HOSTS.contains(&name),
            Purpose::Font=>name=="raw.githubusercontent.com",
            _=>false
        });
    }
    match host {
        Host::Ipv4(ip) => public(ip.into()),
        Host::Ipv6(ip) => public(ip.into()),
        Host::Domain(s) => {
            let name = s.trim_end_matches('.');
            name.contains('.')
                && !name.ends_with(".local")
                && !name.ends_with(".localhost")
                && name != "localhost.localdomain"
        }
    }
}
fn check_addresses(a: Vec<SocketAddr>) -> io::Result<Vec<SocketAddr>> {
    if a.is_empty() || a.iter().any(|s| !public(s.ip())) {
        Err(io::ErrorKind::PermissionDenied.into())
    } else {
        Ok(a)
    }
}
fn resolve(netloc: &str) -> io::Result<Vec<SocketAddr>> {
    check_addresses(netloc.to_socket_addrs()?.collect())
}
fn parse(s: &str) -> Option<Url> {
    if s.chars().any(|c| c.is_control() || c == '\\') {
        return None;
    }
    Url::parse(s).ok()
}
pub fn is_trusted_github_https_url(s: &str) -> bool {
    parse(s).is_some_and(|u| permitted(&u, Purpose::Github))
}
pub fn is_safe_public_http_url(s: &str) -> bool {
    parse(s).is_some_and(|u| {
        permitted(&u, Purpose::Cover) && u.socket_addrs(|| None).and_then(check_addresses).is_ok()
    })
}

// Only the resolver used for connect() can authorize an address. Never preflight
// DNS then pass the hostname to a second, unconstrained resolver.
pub(crate) fn response(
    s: &str,
    p: Purpose,
    timeout: Duration,
    max: u64,
) -> Result<ureq::Response, String> {
    let mut u = parse(s).ok_or("Invalid URL")?;
    let deadline = Instant::now() + timeout;
    let agent = ureq::AgentBuilder::new()
        .try_proxy_from_env(false)
        .redirects(0)
        .resolver(resolve)
        .build();
    for _ in 0..=5 {
        if !permitted(&u, p) {
            return Err("Blocked download destination".into());
        }
        let left = deadline
            .checked_duration_since(Instant::now())
            .ok_or("Download timed out")?;
        let r = agent
            .request_url("GET", &u)
            .timeout(left)
            .set("User-Agent", concat!("DynaIS/", env!("CARGO_PKG_VERSION")))
            .call()
            .map_err(|_| "Download failed")?;
        match r.status() {
            200 => {
                if r.header("Content-Length")
                    .and_then(|v| v.parse::<u64>().ok())
                    .is_some_and(|n| n > max)
                {
                    return Err("Download too large".into());
                }
                return Ok(r);
            }
            301 | 302 | 303 | 307 | 308 => {
                let loc = r.header("Location").ok_or("Missing redirect")?;
                if loc.chars().any(|c| c.is_control() || c == '\\') {
                    return Err("Invalid redirect".into());
                }
                let next = u.join(loc).map_err(|_| "Invalid redirect")?;
                if u.scheme() == "https" && next.scheme() != "https" {
                    return Err("TLS downgrade".into());
                }
                u = next;
            }
            _ => return Err("Unexpected HTTP status".into()),
        }
    }
    Err("Too many redirects".into())
}
pub fn read_limited(r: impl Read, max: usize) -> Result<Vec<u8>, String> {
    let mut v = Vec::new();
    r.take((max as u64).checked_add(1).ok_or("Invalid limit")?)
        .read_to_end(&mut v)
        .map_err(|e| e.to_string())?;
    if v.len() > max {
        return Err("Size limit exceeded".into());
    }
    Ok(v)
}
pub fn fetch(s: &str, p: Purpose, timeout: Duration, max: usize) -> Result<Vec<u8>, String> {
    read_limited(response(s, p, timeout, max as u64)?.into_reader(), max)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn destinations() {
        for s in [
            "https://evil.com?@api.github.com",
            "https://evil.com#@github.com",
            "https://x@github.com",
            "https://github.com:8080",
            "https://other.githubusercontent.com",
        ] {
            assert!(!is_trusted_github_https_url(s));
        }
        for s in [
            "http://127.0.0.1:8080?@example.com",
            "http://[::ffff:127.0.0.1]:8080",
            "http://[::1]",
            "http://10.0.0.1",
        ] {
            assert!(!is_safe_public_http_url(s));
        }
        assert!(check_addresses(vec![
            "8.8.8.8:443".parse().unwrap(),
            "127.0.0.1:443".parse().unwrap()
        ])
        .is_err());
        assert!(!is_valid_repo_slug("../repo"));
    }
    #[test]
    fn limit() {
        assert!(read_limited(&b"123"[..], 3).is_ok());
        assert!(read_limited(&b"1234"[..], 3).is_err())
    }
}
