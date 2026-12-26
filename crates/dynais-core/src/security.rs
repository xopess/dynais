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
    ExchangeRates,
    Weather,
    WeatherSearch,
    Lyrics,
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
            Purpose::Weather=>u.fragment().is_none() && match name {
                "api.open-meteo.com" => u.path()=="/v1/forecast" && {
                    let mut params=u.query_pairs();
                    let coord=|pair:Option<(std::borrow::Cow<'_,str>,std::borrow::Cow<'_,str>)>,key:&str,max:f64|
                        pair.is_some_and(|(k,v)|k==key && v.parse::<f64>().is_ok_and(|x|x.abs()<=max));
                    if !(coord(params.next(),"latitude",90.) && coord(params.next(),"longitude",180.)) {
                        false
                    } else {
                        match params.next() {
                            Some((k,v)) if k=="current" && v=="temperature_2m,weather_code" => params.next().is_none(),
                            Some((k,v)) if k=="current" && v=="temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day" => {
                                let next = params.next();
                                let daily_pair = if next.as_ref().is_some_and(|(k,v)| k=="hourly" && v=="temperature_2m,weather_code,is_day") {
                                    params.next()
                                } else {
                                    next
                                };
                                daily_pair.is_some_and(|(k,v)|k=="daily" && v=="weather_code,temperature_2m_max,temperature_2m_min")
                                    && params.next().is_some_and(|(k,v)|k=="forecast_days" && v=="5")
                                    && params.next().is_some_and(|(k,v)|k=="timezone" && v=="auto")
                                    && params.next().is_none()
                            }
                            _ => false,
                        }
                    }
                },
                "api.met.no" => u.path()=="/weatherapi/locationforecast/2.0/compact" && {
                    let mut params=u.query_pairs();
                    let coord=|pair:Option<(std::borrow::Cow<'_,str>,std::borrow::Cow<'_,str>)>,key:&str,max:f64|
                        pair.is_some_and(|(k,v)|k==key && v.parse::<f64>().is_ok_and(|x|x.abs()<=max));
                    coord(params.next(),"lat",90.) && coord(params.next(),"lon",180.) && params.next().is_none()
                },
                "wttr.in" => {
                    let path = u.path().trim_start_matches('/');
                    let coords_ok = path.split_once(',').is_some_and(|(a, b)| {
                        a.parse::<f64>().is_ok_and(|x| x.is_finite() && x.abs() <= 90.0)
                            && b.parse::<f64>().is_ok_and(|x| x.is_finite() && x.abs() <= 180.0)
                    });
                    let mut params = u.query_pairs();
                    coords_ok && params.next().is_some_and(|(k, v)| k == "format" && v == "j1") && params.next().is_none()
                },
                _ => false,
            },
            Purpose::WeatherSearch=>u.fragment().is_none() && match name {
                "geocoding-api.open-meteo.com" => u.path()=="/v1/search" && {
                    let mut params=u.query_pairs();
                    params.next().is_some_and(|(k,v)|k=="name" && !v.trim().is_empty() && v.len()<=80)
                        && params.next().is_some_and(|(k,v)|k=="count" && matches!(v.as_ref(), "5" | "10"))
                        && params.next().is_some_and(|(k,v)|k=="language" && (2..=5).contains(&v.len()) && v.bytes().all(|b|b.is_ascii_alphanumeric() || b==b'_' || b==b'-'))
                        && params.next().is_some_and(|(k,v)|k=="format" && v=="json")
                        && params.next().is_none()
                },
                "nominatim.openstreetmap.org" => u.path()=="/search" && {
                    let mut params=u.query_pairs();
                    params.next().is_some_and(|(k,v)|k=="q" && !v.trim().is_empty() && v.len()<=80)
                        && params.next().is_some_and(|(k,v)|k=="format" && v=="jsonv2")
                        && params.next().is_some_and(|(k,v)|k=="limit" && v=="6")
                        && params.next().is_some_and(|(k,v)|k=="addressdetails" && v=="1")
                        && params.next().is_none()
                },
                _ => false,
            },
            Purpose::ExchangeRates=>name=="www.ecb.europa.eu" && u.path()=="/stats/eurofxref/eurofxref-daily.xml" && u.query().is_none() && u.fragment().is_none(),
            Purpose::Lyrics=>name=="lrclib.net" && matches!(u.path(), "/api/get" | "/api/search") && u.fragment().is_none(),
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
pub(crate) fn widget_addresses(addrs: Vec<SocketAddr>) -> io::Result<Vec<SocketAddr>> {
    if addrs.iter().any(|addr| {
        addr.port() != 443 || matches!(addr.ip(), IpAddr::V6(v) if v.to_ipv4_mapped().is_some())
    }) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    check_addresses(addrs)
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
/// No redirects, ambient credentials, proxies or cookies. Re-check the
/// generation after DNS so a cancelled lookup cannot progress to a connection.
pub(crate) fn lyrics_response(
    url: &Url,
    current: impl Fn() -> bool + Send + Sync + 'static,
) -> Result<ureq::Response, u64> {
    if !permitted(url, Purpose::Lyrics) || !current() {
        return Err(0);
    }
    let agent = ureq::AgentBuilder::new()
        .try_proxy_from_env(false)
        .redirects(0)
        .resolver(move |host: &str| {
            if !current() { return Err(io::ErrorKind::Interrupted.into()); }
            let addrs = resolve(host)?;
            if current() { Ok(addrs) } else { Err(io::ErrorKind::Interrupted.into()) }
        }).build();
    match agent.request_url("GET", url)
        .timeout(Duration::from_secs(5))
        .set("User-Agent", concat!("DynaIS/", env!("CARGO_PKG_VERSION"), " (https://github.com/xopess/dynais)"))
        .call() {
        Ok(r) if r.status() == 200 => Ok(r),
        Err(ureq::Error::Status(429, r)) => Err(r.header("Retry-After")
            .and_then(|s| s.parse::<u64>().ok()).unwrap_or(60).clamp(30, 3600)),
        _ => Err(0),
    }
}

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
        if p == Purpose::Lyrics || !permitted(&u, p) {
            return Err("Blocked download destination".into());
        }
        let left = deadline
            .checked_duration_since(Instant::now())
            .ok_or("Download timed out")?;
        let r = agent
            .request_url("GET", &u)
            .timeout(left)
            .set("User-Agent", concat!("DynaIS/", env!("CARGO_PKG_VERSION"), " (https://github.com/xopess/dynais)"))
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
                if matches!(p,Purpose::ExchangeRates | Purpose::Weather | Purpose::WeatherSearch) {return Err("Unexpected redirect".into());}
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
    fn weather_destination_and_coordinates_are_fixed() {
        let allowed=|s:&str|parse(s).is_some_and(|u|permitted(&u,Purpose::Weather));
        let src="https://api.open-meteo.com/v1/forecast?latitude=41.01&longitude=28.98&current=temperature_2m,weather_code";
        let rich="https://api.open-meteo.com/v1/forecast?latitude=41.01&longitude=28.98&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min&forecast_days=5&timezone=auto";
        assert!(allowed(src));
        assert!(allowed(rich));
        assert!(allowed("https://api.met.no/weatherapi/locationforecast/2.0/compact?lat=41.01&lon=28.98"));
        assert!(allowed("https://wttr.in/41.01,28.98?format=j1"));
        assert!(!allowed("https://api.met.no/weatherapi/locationforecast/2.0/compact?lat=999&lon=28.98"));
        assert!(!allowed("https://wttr.in/Istanbul?format=j1"));
        for other in [src.replace("https","http"),src.replace(".com/",".com.invalid/"),src.replace("41.01","NaN"),
            src.replace("28.98","220"),src.replace("forecast","other"),format!("{src}&other=x")]{
            assert!(!allowed(&other));
        }
        let geo = |s: &str| parse(s).is_some_and(|u| permitted(&u, Purpose::WeatherSearch));
        let search = "https://geocoding-api.open-meteo.com/v1/search?name=Istanbul&count=5&language=tr&format=json";
        assert!(geo(search));
        for other in [
            search.replace("https", "http"),
            search.replace("geocoding-api.open-meteo.com", "evil.example"),
            search.replace("count=5", "count=50"),
            format!("{search}&extra=1"),
        ] {
            assert!(!geo(&other));
        }
    }
    #[test]
    fn currency_source_is_fixed() {
        let allowed=|s:&str|parse(s).is_some_and(|u|permitted(&u,Purpose::ExchangeRates));
        let url="https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml";
        assert!(allowed(url));
        for other in [url.replace("https","http"),url.replace("eu/","eu.invalid/"),format!("{url}?query=1")]{
           assert!(!allowed(&other));
        }
    }
    #[test]
    fn lyrics_destinations() {
        let allowed = |s| parse(s).is_some_and(|url| permitted(&url, Purpose::Lyrics));
        assert!(allowed("https://lrclib.net/api/get?track_name=a"));
        assert!(allowed("https://lrclib.net/api/search"));
        for s in [
            "http://lrclib.net/api/get", "https://lrclib.net:444/api/get",
            "https://lrclib.net.example/api/get", "https://lrclib.net/elsewhere",
            "https://user@lrclib.net/api/get", "https://[::ffff:127.0.0.1]/api/get",
        ] {
            assert!(!allowed(s));
        }
    }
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
