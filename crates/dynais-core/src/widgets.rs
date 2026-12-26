//! A widget is a closed data projection. Paths, presentation and permissions
//! are checked before the target can be resolved.
mod network;
mod store;
use crate::{
    activity::{icon, plain, CardData},
    security,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::sync::{atomic::AtomicBool, Arc};
pub use store::{Installed, Store};
use url::Url;

pub const MANIFEST_LIMIT: usize = 32768;
pub const MAX_WIDGETS: usize = 16;
const RESPONSE_LIMIT: usize = 128 * 1024;
const INVALID: &str = "Invalid widget manifest";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    schema: u8,
    pub id: String,
    pub version: String,
    pub name: String,
    pub source: Source,
    pub view: View,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Source {
    Https {
        url: String,
        refresh_seconds: u32,
        #[serde(default = "no_auth")]
        auth: String,
    },
    Ipc {
        feed: String,
    },
}
fn no_auth() -> String {
    "none".into()
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    template: String,
    pub icon: String,
    pub color: String,
    title: String,
    #[serde(default)]
    subtitle: String,
    #[serde(default)]
    badge: String,
    #[serde(default)]
    progress: String,
}

/// Accept a GitHub slug or a pasted repository URL, never arbitrary API hosts.
pub fn repository(input: &str) -> Result<&str, &'static str> {
    let path = input.trim().trim_end_matches('/');
    let slug = path.strip_prefix("https://github.com/")
        .or_else(|| path.strip_prefix("github.com/"))
        .unwrap_or(path);
    let slug = slug.strip_suffix(".git").unwrap_or(slug);
    security::is_valid_repo_slug(slug).then_some(slug).ok_or("repository")
}

pub fn widget_id(id: &str) -> bool {
    id.len() <= 48
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        && !matches!(
            id,
            "system"
                | "dynais"
                | "update"
                | "updater"
                | "sudo"
                | "password"
                | "security"
                | "permission"
                | "notification"
                | "mpris"
                | "clock"
                | "timer"
                | "media"
        )
}

fn endpoint(raw: &str) -> Result<Url, &'static str> {
    let bad = "Expected a canonical public HTTPS domain on port 443";
    if raw.len() > 1024
        || !raw.is_ascii()
        || raw.contains(['\\', ' ', '#', '%', '*', '?'])
        || !plain(raw, 1024)
    {
        return Err(bad);
    }
    let url = Url::parse(raw).map_err(|_| bad)?;
    let name = url.domain().ok_or(bad)?;
    if url.scheme() != "https"
        || url.port().is_some()
        || url.as_str() != raw
        || !url.username().is_empty()
        || url.password().is_some()
        || name.len() > 253
        || !name.contains('.')
        || name.split('.').any(|part| {
            part.is_empty()
                || part.len() > 63
                || part.starts_with('-')
                || part.ends_with('-')
                || !part.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
        || [
            ".local",
            ".internal",
            ".localhost",
            ".localdomain",
            ".home.arpa",
            ".onion",
        ]
        .iter()
        .any(|suffix| name.ends_with(suffix))
    {
        return Err(bad);
    }
    Ok(url)
}

fn is_sha(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

enum Step {
    Key(String),
    Index(usize),
}
struct Path(Vec<Step>);
impl Path {
    fn parse(path: &str) -> Option<Self> {
        if path.len() > 128 {
            return None;
        }
        let mut rest = path.strip_prefix('$')?;
        let mut steps = Vec::new();
        while !rest.is_empty() && steps.len() < 8 {
            if let Some(prefix) = rest.strip_prefix('.') {
                let len = prefix
                    .bytes()
                    .take_while(|b| b.is_ascii_alphanumeric() || b"_-".contains(b))
                    .count();
                if len == 0 {
                    return None;
                }
                steps.push(Step::Key(prefix[..len].into()));
                rest = &prefix[len..];
            } else {
                let (index, after) = rest.strip_prefix('[')?.split_once(']')?;
                let i = index.parse::<usize>().ok()?;
                if i > 63 || i.to_string() != index {
                    return None;
                }
                steps.push(Step::Index(i));
                rest = after;
            }
        }
        (rest.is_empty() && !steps.is_empty()).then_some(Self(steps))
    }
    fn read<'a>(&self, mut value: &'a Value) -> Option<&'a Value> {
        for step in &self.0 {
            value = match step {
                Step::Key(k) => value.get(k),
                Step::Index(i) => value.get(i),
            }?;
        }
        Some(value)
    }
}

pub struct Review {
    raw: String,
    pub manifest: Manifest,
    pub domain: String,
    pub sha256: String,
    paths: [Option<Path>; 4],
}
impl Review {
    pub fn download(repo: &str, reference: &str) -> Result<(String, Self), &'static str> {
        let (commit, bytes) = network::github(repo, reference)?;
        Ok((commit, Self::parse(&bytes)?))
    }
    pub fn parse(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() > MANIFEST_LIMIT {
            return Err(INVALID);
        }
        let m: Manifest = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
        let v = &m.view;
        if m.schema != 1
            || !widget_id(&m.id)
            || m.name.trim().is_empty()
            || !plain(&m.name, 64)
            || m.version.len() > 48
            || semver::Version::parse(&m.version).is_err()
            || !matches!(v.template.as_str(), "progress" | "status")
            || (v.template == "progress") == v.progress.is_empty()
            || v.title.is_empty()
            || !icon(&v.icon)
            || v.color.len() != 7
            || !security::is_valid_hex_color(&v.color)
        {
            return Err(INVALID);
        }
        let domain = match &m.source {
            Source::Https {
                url,
                refresh_seconds,
                auth,
            } if (30..=86400).contains(refresh_seconds)
                && matches!(auth.as_str(), "none" | "bearer") =>
            {
                endpoint(url)?.domain().ok_or(INVALID)?.to_owned()
            }
            Source::Ipc { feed } if widget_id(feed) => format!("ipc:{feed}"),
            _ => return Err(INVALID),
        };
        let mut paths = [None, None, None, None];
        for (slot, p) in paths
            .iter_mut()
            .zip([&v.title, &v.subtitle, &v.badge, &v.progress])
        {
            if !p.is_empty() {
                *slot = Some(Path::parse(p).ok_or(INVALID)?);
            }
        }
        Ok(Self {
            raw: std::str::from_utf8(bytes).map_err(|_| INVALID)?.to_owned(),
            manifest: m,
            domain,
            sha256: digest(bytes),
            paths,
        })
    }

    pub fn target(&self) -> &str {
        match &self.manifest.source {
            Source::Https { url, .. } => url,
            Source::Ipc { .. } => &self.domain,
        }
    }
    pub fn interval(&self) -> u32 {
        match self.manifest.source {
            Source::Https {
                refresh_seconds, ..
            } => refresh_seconds,
            _ => 0,
        }
    }
    pub fn bearer(&self) -> bool {
        matches!(&self.manifest.source,Source::Https{auth,..} if auth=="bearer")
    }
    pub fn paths(&self) -> String {
        let v = &self.manifest.view;
        [&v.title, &v.subtitle, &v.badge, &v.progress]
            .into_iter()
            .filter(|p| !p.is_empty())
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(",")
    }
    pub fn grant(&self) -> Approval {
        Approval {
            version: self.manifest.version.clone(),
            domain: self.domain.clone(),
            fields: self.paths(),
            sha256: self.sha256.clone(),
            bearer: self.bearer(),
        }
    }
    pub fn project(&self, data: &[u8], secret: Option<&str>) -> Option<CardData> {
        let json = limited_json(data)?;
        let text = |idx: usize, max| {
            let Some(path) = &self.paths[idx] else {
                return Some(String::new());
            };
            let s = match path.read(&json)? {
                Value::String(s) => s.clone(),
                Value::Number(n) if idx == 2 => n.to_string(),
                _ => return None,
            };
            (plain(&s, max) && !secret.is_some_and(|token| s.contains(token))).then_some(s)
        };
        let title = text(0, 80)?;
        if title.trim().is_empty() {
            return None;
        }
        let progress = if let Some(p) = &self.paths[3] {
            let n = p.read(&json)?.as_f64()?;
            if !(0.0..=100.0).contains(&n)
                || secret.is_some_and(|token| n.to_string().contains(token))
            {
                return None;
            }
            Some(n)
        } else {
            None
        };
        Some(CardData {
            title,
            subtitle: text(1, 160)?,
            badge: text(2, 24)?,
            progress,
            color: self.manifest.view.color.clone(),
            icon: self.manifest.view.icon.clone(),
        })
    }
}

fn limited_json(data: &[u8]) -> Option<Value> {
    fn valid(v: &Value, depth: usize, budget: &mut usize) -> bool {
        if depth > 24 || *budget == 0 {
            return false;
        }
        *budget -= 1;
        match v {
            Value::Object(m) => m
                .iter()
                .all(|(k, x)| k.len() <= 512 && valid(x, depth + 1, budget)),
            Value::Array(a) => a.iter().all(|x| valid(x, depth + 1, budget)),
            Value::String(s) => s.len() <= 16384,
            _ => true,
        }
    }
    if data.len() > RESPONSE_LIMIT {
        return None;
    }
    let v = serde_json::from_slice(data).ok()?;
    valid(&v, 0, &mut 8192).then_some(v)
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Approval {
    pub version: String,
    pub sha256: String,
    pub domain: String,
    pub fields: String,
    pub bearer: bool,
}

pub fn fetch_worker(item: Installed, active: Arc<AtomicBool>) -> Result<CardData, u32> {
    if !item.enabled || item.needs_secret || item.review.interval() == 0 {
        return Err(0);
    }
    let url = endpoint(item.review.target()).map_err(|_| 0u32)?;
    let secret = item.secret.as_deref();
    let data = network::get(&url, secret, RESPONSE_LIMIT, active)?;
    item.review.project(&data, secret).ok_or(0)
}

#[cfg(test)]
mod tests;
