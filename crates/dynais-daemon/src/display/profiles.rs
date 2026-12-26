//! Save geometry separately from video timings. A profile requires the same
//! active connectors and logical sizes. Never replay stored command lines.
use super::*;
use dynais_core::config::{config_dir, replace_config_file};
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub(super) struct Panel {
    pub name: String,
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
    pub primary: bool,
    pub vrr: Option<usize>,
}
type Layout = Vec<Panel>;
type Profiles = BTreeMap<String, Layout>;
fn load() -> Profiles {
    let file = config_dir().join("monitor_profiles.json");
    fs::metadata(&file)
        .ok()
        .filter(|m| m.is_file() && m.len() <= 131072)
        .and_then(|_| fs::read(file).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}
pub fn names() -> Vec<String> {
    load().into_keys().take(16).collect()
}
pub fn save(name: &str, remove: bool, outputs: &[Value]) -> Option<Vec<String>> {
    let mut profiles = load();
    if remove {
        profiles.remove(name)?;
    } else {
        if name.trim().is_empty()
            || name.len() > 128
            || name.chars().any(char::is_control)
            || (!profiles.contains_key(name) && profiles.len() >= 16)
        {
            return None;
        }
        let layout = current(outputs)?;
        if !valid(&layout) {
            return None;
        }
        profiles.insert(name.into(), layout);
    }
    let dir = config_dir();
    fs::create_dir_all(&dir).ok()?;
    replace_config_file(
        &dir.join("monitor_profiles.json"),
        &serde_json::to_vec(&profiles).ok()?,
    )
    .ok()?;
    Some(profiles.into_keys().collect())
}
pub fn restore(outputs: &[Value], name: &str) -> Option<(DisplayChange, DisplayChange)> {
    plan(outputs, load().get(name)?)
}
pub(super) fn current(outputs: &[Value]) -> Option<Layout> {
    outputs
        .iter()
        .map(|o| {
            if o["enabled"] != true || o["mirrorId"] != 0 {
                return None;
            }
            Some(Panel {
                name: o["name"].as_str()?.into(),
                x: o["position"]["x"].as_i64()?,
                y: o["position"]["y"].as_i64()?,
                w: o["logicalWidth"].as_i64()?,
                h: o["logicalHeight"].as_i64()?,
                primary: o["primary"].as_bool()?,
                vrr: o["vrr"].as_u64().map(|n| n as usize),
            })
        })
        .collect()
}
fn valid(layout: &[Panel]) -> bool {
    if layout.is_empty()
        || layout.len() > 16
        || layout.iter().filter(|p| p.primary).count() != 1
        || layout.iter().any(|p| {
            !(0..=131072).contains(&p.x)
                || !(0..=131072).contains(&p.y)
                || !(1..=65536).contains(&p.w)
                || !(1..=65536).contains(&p.h)
                || p.vrr.is_some_and(|v| v > 2)
        })
    {
        return false;
    }
    let mut reachable = vec![false; layout.len()];
    reachable[0] = true;
    for _ in 0..layout.len() {
        for (i, a) in layout.iter().enumerate() {
            for (j, b) in layout.iter().enumerate().skip(i + 1) {
                let dx = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
                let dy = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
                if a.name == b.name || (dx > 0 && dy > 0) {
                    return false;
                }
                if (dx == 0 && dy > 0) || (dy == 0 && dx > 0) {
                    reachable[i] |= reachable[j];
                    reachable[j] = reachable[i];
                }
            }
        }
    }
    reachable.into_iter().all(|x| x)
}
pub(super) fn moved(outputs: &[Value], name: &str, pos: &str) -> Option<Layout> {
    let (x, y) = pos.split_once(',')?;
    let mut rows = current(outputs)?;
    if !valid(&rows) {
        return None;
    }
    let p = rows.iter_mut().find(|r| r.name == name)?;
    p.x = x.parse::<i32>().ok()?.into();
    p.y = y.parse::<i32>().ok()?.into();
    let left = rows.iter().map(|r| r.x).min()?;
    let top = rows.iter().map(|r| r.y).min()?;
    for p in &mut rows {
        p.x -= left;
        p.y -= top;
    }
    valid(&rows).then_some(rows)
}
pub(super) fn vrr(name: &str, policy: usize) -> Option<String> {
    Some(format!(
        "output.{name}.vrrpolicy.{}",
        ["never", "always", "automatic"].get(policy)?
    ))
}
pub(super) fn plan(outputs: &[Value], target: &Layout) -> Option<(DisplayChange, DisplayChange)> {
    let old = current(outputs)?;
    if !valid(&old) || !valid(target) || old.len() != target.len() {
        return None;
    }
    let mut apply = Vec::new();
    let mut undo = Vec::new();
    for p in &old {
        let new = target
            .iter()
            .find(|t| t.name == p.name && t.w == p.w && t.h == p.h)?;
        if (p.x, p.y) != (new.x, new.y) {
            for (r, args) in [(p, &mut undo), (new, &mut apply)] {
                args.push(format!("output.{}.position.{},{}", p.name, r.x, r.y));
            }
        }
        if p.vrr != new.vrr {
            apply.push(vrr(&p.name, new.vrr?)?);
            undo.push(vrr(&p.name, p.vrr?)?);
        }
        if p.primary != new.primary {
            let list = if new.primary { &mut apply } else { &mut undo };
            list.push(format!("output.{}.priority.1", p.name));
        }
    }
    if apply.is_empty() {
        return None;
    }
    match outputs.first()?["backend"].as_str()? {
        "mutter" => mutter::layout_plan(&old, target),
        "kscreen" => Some((DisplayChange::KScreen(apply), DisplayChange::KScreen(undo))),
        _ => None,
    }
}
