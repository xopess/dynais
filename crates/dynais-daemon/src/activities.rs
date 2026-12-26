use dynais_core::{
    activity::{change, key_path, token, CardData},
    boundary::StateLock,
};
use serde::Serialize;
use std::{
    collections::VecDeque,
    fs,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    sync::Mutex,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Rate(VecDeque<Instant>);
impl Rate {
    pub fn allow(&mut self, now: Instant, max: usize) -> bool {
        while self
            .0
            .front()
            .is_some_and(|at| now.saturating_duration_since(*at) >= Duration::from_secs(1))
        {
            self.0.pop_front();
        }
        if self.0.len() >= max {
            return false;
        }
        self.0.push_back(now);
        true
    }
}

#[derive(Serialize)]
struct Row {
    id: String,
    #[serde(flatten)]
    data: CardData,
    finished: bool,
    #[serde(skip)]
    key: String,
    #[serde(skip)]
    ttl: u32,
    #[serde(skip)]
    expires: Instant,
    #[serde(skip)]
    rate: Rate,
}
impl Drop for Row {
    fn drop(&mut self) {
        if let Some(path) = key_path(&self.id) {
            let _ = fs::remove_file(path);
        }
    }
}

#[derive(Default)]
struct Book {
    rows: Vec<Row>,
    rate: Rate,
}

impl Book {
    fn expire(&mut self, now: Instant) {
        self.rows.retain(|r| r.expires > now);
    }
    fn apply(&mut self, args: &[&str], now: Instant) -> Option<String> {
        self.expire(now);
        if !self.rate.allow(now, 20) {
            return None;
        }
        match args {
            ["list"] => {
                serde_json::to_string(&self.rows.iter().map(|r| &r.id).collect::<Vec<_>>()).ok()
            }
            ["create", opts @ ..] if self.rows.len() < 16 => {
                let mut data = CardData::default();
                let mut ttl = 300;
                change(opts, &mut data, &mut ttl)?;
                let id = token()?;
                let key = token()?;
                let mut f = fs::OpenOptions::new()
                    .mode(0o600)
                    .write(true)
                    .create_new(true)
                    .open(key_path(&id)?)
                    .ok()?;
                let row = Row {
                    id: id.clone(),
                    data,
                    key,
                    ttl,
                    expires: now + Duration::from_secs(ttl.into()),
                    finished: false,
                    rate: Rate::default(),
                };
                f.write_all(row.key.as_bytes()).ok()?;
                self.rows.insert(0, row);
                Some(id)
            }
            [verb, id, key, opts @ ..] => {
                let i = self
                    .rows
                    .iter()
                    .position(|r| r.id == *id && r.key == *key && !r.finished)?;
                let row = &mut self.rows[i];
                if !row.rate.allow(now, 4) {
                    return None;
                }
                match *verb {
                    "remove" if opts.is_empty() => {
                        self.rows.remove(i);
                    }
                    "update" | "finish" if !opts.is_empty() || *verb == "finish" => {
                        let mut data = row.data.clone();
                        let mut ttl = row.ttl;
                        change(opts, &mut data, &mut ttl)?;
                        row.finished = *verb == "finish";
                        row.data = data;
                        row.ttl = if row.finished { 5 } else { ttl };
                        row.expires = now + Duration::from_secs(row.ttl.into());
                        if row.finished {
                            let _ = fs::remove_file(key_path(id)?);
                        }
                    }
                    _ => return None,
                }
                Some("OK".into())
            }
            _ => None,
        }
    }
}

static BOOK: std::sync::LazyLock<Mutex<Book>> = std::sync::LazyLock::new(Default::default);

pub fn handle(args: &[&str]) -> Option<String> {
    let reply = BOOK.state_guard().apply(args, Instant::now())?;
    if args != ["list"] {
        crate::cards::wake();
    }
    Some(reply)
}

pub fn snapshot(now: Instant) -> (Vec<u8>, Option<Instant>) {
    let mut book = BOOK.state_guard();
    book.expire(now);
    (
        serde_json::to_vec(&book.rows).unwrap_or_default(),
        book.rows.iter().map(|r| r.expires).min(),
    )
}
pub fn clear() {
    BOOK.state_guard().rows.clear();
}

#[no_mangle]
unsafe extern "C" fn rust_dismiss_activity(id: *const u8, len: usize) {
    dynais_core::boundary::callback(|| {
        if !id.is_null() && len == 32 {
            if let Ok(id) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(id, len) }) {
                BOOK.state_guard().rows.retain(|r| r.id != id);
                crate::cards::wake();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_lifecycle() {
        let mut book = Book::default();
        let now = Instant::now();
        let id = book
            .apply(&["create", "--title", "Job", "--ttl", "2"], now)
            .unwrap();
        let key = book.rows[0].key.clone();
        assert!(book.apply(&["remove", &id, "wrong"], now).is_none());
        let next = now + Duration::from_secs(1);
        book.apply(&["update", &id, &key, "--progress", "42"], next)
            .unwrap();
        book.expire(now + Duration::from_secs(2));
        assert_eq!(book.rows[0].data.progress, Some(42.0));
        let json = serde_json::to_vec(&book.rows).unwrap();
        assert!(!String::from_utf8(json).unwrap().contains(&key));
        book.apply(&["finish", &id, &key], next).unwrap();
        assert!(book.apply(&["remove", &id, &key], next).is_none());
        assert!(!key_path(&id).unwrap().exists());
        book.expire(next + Duration::from_secs(5));
        assert!(book.rows.is_empty());
    }
    #[test]
    fn bounded_activity_rates() {
        let mut book = Book::default();
        let t = Instant::now();
        for _ in 0..16 {
            book.apply(&["create", "--title", "x"], t).unwrap();
        }
        assert!(book.apply(&["create", "--title", "x"], t).is_none());
        let id = book.rows[0].id.clone();
        let k = book.rows[0].key.clone();
        let next = t + Duration::from_secs(1);
        for _ in 0..4 {
            book.apply(&["update", &id, &k, "--badge", "x"], next)
                .unwrap();
        }
        assert!(book
            .apply(&["update", &id, &k, "--badge", "x"], next)
            .is_none());
        for _ in 0..15 {
            book.apply(&["list"], next).unwrap();
        }
        assert!(book.apply(&["list"], next).is_none());
    }
}
