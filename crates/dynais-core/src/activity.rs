//! Versioned local activity commands. Secrets are never command-line arguments.
use serde::Serialize;
use std::{
    fs,
    io::Read,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::PathBuf,
};

pub fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|c| c.is_ascii_hexdigit())
}

pub fn plain(text: &str, max: usize) -> bool {
    text.len()<=max*4 && text.chars().count()<=max && !text.chars().any(|c|c.is_control() ||
        matches!(c,'\u{061c}'|'\u{200e}'|'\u{200f}'|'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}

pub fn icon(name: &str) -> bool {
    matches!(
        name,
        "server" | "clock" | "transfer" | "music" | "widgets" | "bt-computer" | "wifi"
    )
}

#[derive(Default, Serialize, Clone)]
pub struct CardData {
    pub title: String,
    pub subtitle: String,
    pub badge: String,
    pub progress: Option<f64>,
    pub icon: String,
    pub color: String,
}

pub fn change(args: &[&str], card: &mut CardData, ttl: &mut u32) -> Option<()> {
    let (pairs, extra) = args.as_chunks::<2>();
    if !extra.is_empty() || pairs.len() > 7 {
        return None;
    }
    for (i, &[key, v]) in pairs.iter().enumerate() {
        if pairs[..i].iter().any(|p| p[0] == key) {
            return None;
        }
        match key {
            "--title" if !v.trim().is_empty() && plain(v, 80) => card.title = v.into(),
            "--subtitle" if plain(v, 160) => card.subtitle = v.into(),
            "--badge" if plain(v, 24) => card.badge = v.into(),
            "--color" if v.len() == 7 && crate::security::is_valid_hex_color(v) => {
                card.color = v.into()
            }
            "--icon" if icon(v) => card.icon = v.into(),
            "--progress" if v == "none" => card.progress = None,
            "--progress" => {
                let n = v.parse::<f64>().ok()?;
                if !(0.0..=100.0).contains(&n) {
                    return None;
                }
                card.progress = Some(n);
            }
            "--ttl" => {
                *ttl = v.parse().ok()?;
                if !(1..=3600).contains(ttl) {
                    return None;
                }
            }
            _ => return None,
        }
    }
    (!card.title.is_empty()).then_some(())
}

pub fn token() -> Option<String> {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut bytes = [0; 16];
    SystemRandom::new().fill(&mut bytes).ok()?;
    Some(format!("{:032x}", u128::from_ne_bytes(bytes)))
}

pub fn key_path(id: &str) -> Option<PathBuf> {
    valid_id(id).then(|| crate::config::runtime_dir().join(format!("dynais-activity-{id}.key")))
}

pub fn command(args: &[&str]) -> Option<String> {
    match args {
        ["create", ..] | ["list"] => Some(format!("ACTIVITY\t1\t{}", args.join("\t"))),
        [verb @ ("update" | "finish" | "remove"), id, rest @ ..] => {
            let mut file = fs::OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(key_path(id)?)
                .ok()?;
            let m = file.metadata().ok()?;
            if !m.is_file()
                || m.uid() != unsafe { libc::geteuid() }
                || m.nlink() != 1
                || m.mode() & 0o777 != 0o600
                || m.len() != 32
            {
                return None;
            }
            let mut key = String::new();
            file.read_to_string(&mut key).ok()?;
            if !valid_id(&key) {
                return None;
            }
            let mut line = format!("ACTIVITY\t1\t{verb}\t{id}\t{key}");
            for arg in rest {
                line.push('\t');
                line.push_str(arg);
            }
            Some(line)
        }
        _ => None,
    }
}

#[test]
fn validate_changes() {
    for options in [
        &["--ttl", "3601"],
        &["--progress", "NaN"],
        &["--icon", "system"],
        &["--title", "a\u{202e}"],
        &["--color", "red"],
        &["--exec", "sh"],
    ] {
        let mut card = CardData {
            title: "valid".into(),
            ..Default::default()
        };
        assert!(change(options, &mut card, &mut 60).is_none());
    }
}
