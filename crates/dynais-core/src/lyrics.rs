//! LRCLIB client. The cache is process-local and is erased on opt-out.
use crate::security;
use serde::Deserialize;
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use url::Url;

const BODY: usize = 256 * 1024;
pub const MAX_OUTPUT: usize = 256 * 1024;

#[derive(Deserialize, PartialEq)]
struct Track {
    title: String,
    artist: String,
    album: String,
    duration: u32,
}
impl Track {
    fn url(&self) -> Option<Url> {
        if self.title.trim().is_empty()
            || self.title == "Medya"
            || self.artist.trim().is_empty()
            || !(1..=86400).contains(&self.duration)
        {
            return None;
        }
        for s in [&self.title, &self.artist, &self.album] {
            if s.len() > 256
                || s.chars().any(char::is_control)
                || s.trim_start().starts_with(['/', '\\'])
                || ["~/", "./", "../"].iter().any(|prefix| s.trim_start().starts_with(prefix))
                || s.trim_start().to_ascii_lowercase().starts_with("file:")
            {
                return None;
            }
        }
        let search = self.album.trim().is_empty();
        let mut url = Url::parse(if search {
            "https://lrclib.net/api/search"
        } else {
            "https://lrclib.net/api/get"
        })
        .ok()?;
        url.query_pairs_mut()
            .append_pair("track_name", &self.title)
            .append_pair("artist_name", &self.artist);
        if !search {
            url.query_pairs_mut()
                .append_pair("album_name", &self.album)
                .append_pair("duration", &self.duration.to_string());
        }
        Some(url)
    }
    fn matches(&self, v: &Value) -> bool {
        let eq = |key: &str, txt: &str| {
            v[key]
                .as_str()
                .is_some_and(|s| s.trim().to_lowercase() == txt.trim().to_lowercase())
        };
        eq("trackName", &self.title)
            && eq("artistName", &self.artist)
            && (self.album.trim().is_empty() || eq("albumName", &self.album))
            && v["duration"]
                .as_f64()
                .is_some_and(|d| (d - f64::from(self.duration)).abs() <= 2.)
            && v["instrumental"] != true
    }
    fn decode(&self, bytes: &[u8]) -> Option<Vec<u8>> {
        let doc = serde_json::from_slice::<Value>(bytes).ok()?;
        let candidates = doc
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(std::slice::from_ref(&doc));
        let lrc = candidates
            .iter()
            .filter(|v| self.matches(v))
            .find_map(|v| v["syncedLyrics"].as_str())?;
        let lines = parse(lrc, self.duration);
        if !lines.iter().any(|(_, s)| !s.is_empty()) {
            return None;
        }
        serde_json::to_vec(&lines)
            .ok()
            .filter(|v| v.len() <= MAX_OUTPUT)
    }
}
fn timestamp(tag: &str) -> Option<i64> {
    let (mm, rest) = tag.split_once(':')?;
    let (ss, frac) = rest.split_once('.').unwrap_or((rest, ""));
    if mm.is_empty()
        || mm.len() > 4
        || ss.len() != 2
        || frac.len() > 3
        || !mm
            .bytes()
            .chain(ss.bytes())
            .chain(frac.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let sec = ss.parse::<i64>().ok()?;
    if sec >= 60 {
        return None;
    }
    let ms = if frac.is_empty() {
        0
    } else {
        frac.parse::<i64>().ok()? * 10i64.pow(3 - frac.len() as u32)
    };
    Some(mm.parse::<i64>().ok()? * 60000 + sec * 1000 + ms)
}

fn parse(lrc: &str, duration: u32) -> Vec<(i64, &str)> {
    let offset = lrc
        .lines()
        .find_map(|line| {
            line.trim()
                .strip_prefix("[offset:")?
                .strip_suffix(']')?
                .trim()
                .parse::<i64>()
                .ok()
        })
        .unwrap_or_default()
        .clamp(-60000, 60000);
    let mut out = Vec::new();
    let mut total = 0;
    for line in lrc.lines() {
        let mut rest = line.trim();
        let first = out.len();
        while let Some((tag, tail)) = rest.strip_prefix('[').and_then(|s| s.split_once(']')) {
            let Some(t) = timestamp(tag) else { break };
            if t - offset <= i64::from(duration) * 1000 {
                if out.len() >= 2048 {
                    return Vec::new();
                }
                out.push((t - offset, ""));
            }
            rest = tail;
        }
        let text = rest.trim();
        if first == out.len() {
            continue;
        }
        total += text.len() * (out.len() - first);
        if text.len() > 1024 || total > MAX_OUTPUT {
            return Vec::new();
        }
        for (_, s) in &mut out[first..] {
            *s = text;
        }
    }
    out.sort_by_key(|line| line.0);
    // At seek zero only the latest line already in effect is visible.
    for line in &mut out { line.0 = line.0.max(0); }
    out.dedup_by(|later, earlier| {
        if later.0 != earlier.0 { return false; }
        earlier.1 = later.1;
        true
    });
    out
}

struct Entry {
    track: Track,
    bytes: Vec<u8>,
    until: Instant,
}
#[derive(Default)]
struct Cache {
    generation: u64,
    entries: VecDeque<Entry>,
    retry: Option<Instant>,
}
#[derive(Default)]
pub struct Lyrics(Mutex<Cache>);
impl Lyrics {
    pub fn change(&self, ticket: u64, clear: bool) {
        let mut c = self.0.lock().unwrap_or_else(|e| e.into_inner());
        c.generation = ticket;
        if clear {
            c.entries.clear();
        }
    }
    fn current(&self, ticket: u64) -> bool {
        self.0.lock().is_ok_and(|c| c.generation == ticket)
    }
    /// Only invoked by the single background lookup worker.
    pub fn lookup(&'static self, input: &[u8], ticket: u64) -> Vec<u8> {
        self.fetch(input, ticket, |url| {
            let r = security::lyrics_response(url, move || self.current(ticket))?;
            if !self.current(ticket)
                || r.header("Content-Length")
                    .and_then(|s| s.parse::<usize>().ok())
                    .is_some_and(|n| n > BODY)
            {
                return Err(0);
            }
            security::read_limited(r.into_reader(), BODY).map_err(|_| 0)
        })
    }
    fn fetch(
        &self,
        input: &[u8],
        ticket: u64,
        download: impl FnOnce(&Url) -> Result<Vec<u8>, u64>,
    ) -> Vec<u8> {
        let Ok(track) = serde_json::from_slice::<Track>(input) else {
            return vec![];
        };
        let Some(url) = track.url() else {
            return vec![];
        };
        {
            let Ok(mut c) = self.0.lock() else {
                return vec![];
            };
            if ticket == 0 || c.generation != ticket {
                return vec![];
            }
            let now = Instant::now();
            c.entries.retain(|e| e.until > now);
            if let Some(e) = c.entries.iter().find(|e| e.track == track) {
                return e.bytes.clone();
            }
            if c.retry.is_some_and(|t| t > now) {
                return vec![];
            }
        }
        let response = download(&url);
        let failed = response.is_err();
        let backoff = response.as_ref().err().copied().unwrap_or_default();
        let bytes = response
            .ok()
            .and_then(|r| track.decode(&r))
            .unwrap_or_default();
        let Ok(mut c) = self.0.lock() else {
            return vec![];
        };
        if c.generation != ticket { return vec![]; }
        if backoff > 0 {
            c.retry = Some(Instant::now() + Duration::from_secs(backoff));
        }
        if failed {
            return vec![];
        }
        let until =
            Instant::now() + Duration::from_secs(if bytes.is_empty() { 600 } else { 7 * 86400 });
        c.entries.push_back(Entry {
            track,
            bytes: bytes.clone(),
            until,
        });
        while c.entries.len() > 100
            || c.entries
                .iter()
                .map(|e| {
                    e.bytes.len() + e.track.artist.len() + e.track.title.len() + e.track.album.len()
                })
                .sum::<usize>()
                > 4 * 1024 * 1024
        {
            c.entries.pop_front();
        }
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const INPUT: &[u8] = br#"{"title":"a & b","artist":"c","album":"","duration":122}"#;
    const DATA:&[u8]=br#"[{"trackName":"A & B","artistName":"c","duration":123,"syncedLyrics":"[00:01.23]<b>hi</b>"}]"#;
    #[test]
    fn lrc_is_bounded_sorted_and_plain() {
        assert_eq!(
            parse(
                "[offset:+45]\n[00:15.4][00:01.255]hello\n[00:01.90]\n[00:60.00]bad\n[ar:x]meta",
                16
            ),
            vec![(1210, "hello"), (1855, ""), (15355, "hello")]
        );
        assert!(parse(&"[00:01]x\n".repeat(2049), 10).is_empty());
        assert_eq!(timestamp("1:12.0004"), None);
        let mut t: Track = serde_json::from_slice(INPUT).unwrap();
        assert_eq!(t.decode(DATA).unwrap(), br#"[[1230,"<b>hi</b>"]]"#);
        t.duration = 128;
        assert!(t.decode(DATA).is_none());
        t.artist = "AC/DC".into();
        t.title = "24/7\\demo".into();
        assert!(t.url().unwrap().as_str().contains("AC%2FDC"));
        assert_eq!(parse("[offset: +45]\n[00:00.01]first\n[00:00.03]second", 1), vec![(0, "second")]);
        assert_eq!(parse("[offset: -45]\n[00:00.01]a\n[00:00.01]b", 1), vec![(55, "b")]);
        t.artist = "/home/secrets".into();
        assert!(t.url().is_none());
    }
    #[test]
    fn consent_cache_and_stale_results() {
        let c = Lyrics::default();
        assert!(c.fetch(INPUT, 0, |_| panic!()).is_empty());
        c.change(1, false);
        let a = c.fetch(INPUT, 1, |url| {
            assert_eq!(
                url.as_str(),
                "https://lrclib.net/api/search?track_name=a+%26+b&artist_name=c"
            );
            Ok(DATA.into())
        });
        assert!(!a.is_empty());
        assert_eq!(c.fetch(INPUT, 1, |_| panic!()), a);
        c.change(2, true);
        assert!(c
            .fetch(INPUT, 2, |_| {
                c.change(3, true);
                Ok(DATA.into())
            })
            .is_empty());
        assert!(c.fetch(INPUT, 3, |_| Err(60)).is_empty());
        assert!(c.fetch(INPUT, 3, |_| panic!()).is_empty());
        let c = Lyrics::default();
        c.change(1, false);
        assert!(c.fetch(INPUT, 1, |_| Err(0)).is_empty());
        assert!(!c.fetch(INPUT, 1, |_| Ok(DATA.into())).is_empty());
    }
}
