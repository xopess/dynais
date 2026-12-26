//! Names shared by the search engine, local editor and backup validator.
use crate::config::safe_field;
use serde::{Deserialize, Serialize};

pub const LIMIT: usize = 24;
pub const BUILTINS: &[&str] = &[
    "timer",
    "pomo",
    "stopwatch",
    "countdown",
    "wifi",
    "bt",
    "dnd",
    "caffeine",
    "mute",
    "vol",
    "bri",
    "shelf",
    "clip",
    "settings",
    "update",
    "kill",
    "lock",
    "suspend",
    "logout",
    "reboot",
    "shutdown",
    "note",
    "shot",
    "picker",
    "qr",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlashCommand {
    pub name: String,
    pub description: String,
    pub icon: String,
    pub command: String,
    pub confirm: bool,
}

impl SlashCommand {
    pub fn valid(&self) -> bool {
        let name = self.name.as_str();
        (1..=32).contains(&name.len())
            && name.starts_with(|c: char| c.is_ascii_lowercase())
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
            && !BUILTINS.contains(&name)
            && safe_field(&self.description, 96)
            && safe_field(&self.icon, 4)
            && safe_field(&self.command, 512)
            && !self.command.trim().is_empty()
    }
}

pub fn validate(list: &[SlashCommand]) -> bool {
    list.len() <= LIMIT
        && list
            .iter()
            .enumerate()
            .all(|(i, item)| item.valid() && !list[..i].iter().any(|prev| prev.name == item.name))
}
