use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::env;
use std::ffi::{c_char, CString};
use std::fs;
use std::io::{self, Read};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use dynais_core::calendar::{
    build_cal_days, build_cal_month_title, build_cal_selected_date_text, build_today_date_str,
    format_cal_time_input, is_reminder_due, local_now_parts, load_cal_events, now_hm_string, save_cal_events,
    today_ymd_string, weekday_headers, CalendarEvent,
};
use dynais_core::config::{
    bin_dir, cache_dir, config_dir, load_cc_layout, load_config, load_shortcuts_raw,
    runtime_dir, save_cc_layout, save_config, save_shortcuts_raw, translations_to_json, CcLayout,
    DynaisConfig, Shortcut,
};
use dynais_core::desktop::{
    get_app_context_actions, shared_desktop_apps, which_bin, DesktopApp, CMD_ICON_FALLBACKS,
};
use dynais_core::fonts::ensure_clock_font_cached;
use dynais_core::i18n::shared_translations;
use dynais_core::math::{format_math_value, safe_eval_math};
use dynais_core::security::{is_safe_public_http_url, sanitize_cache_filename};

use crate::display::DisplayChange;
use crate::ffi::*;
use crate::proc_monitor::{
    read_sys_metrics, CursorProbe, CursorSample, TaskManagerSampler,
};

pub const TIMER_COLLAPSE: i32 = 1;
pub const TIMER_CC_LEAVE: i32 = 2;
pub const TIMER_PERIODIC: i32 = 3;
pub const TIMER_FS_CURSOR: i32 = 4;
const FS_CURSOR_POLL_MS: i32 = 80;
const FS_CURSOR_IDLE_POLL_MS: i32 = 400;
const FS_PEEK_DWELL: Duration = Duration::from_millis(160);
pub const TIMER_TM_DEBOUNCE: i32 = 5;
pub const TIMER_TM_WARMUP: i32 = 6;
pub const TIMER_TM_LIVE: i32 = 7;
pub const TIMER_IGNORE_VOL: i32 = 8;
pub const TIMER_IGNORE_BRI: i32 = 9;
pub const TIMER_IGNORE_POS: i32 = 10;
pub const TIMER_INIT: i32 = 11;
pub const TIMER_MPRIS_QUICK: i32 = 13;
pub const TIMER_OSD_HIDE: i32 = 14;
pub const TIMER_X11_OUTSIDE: i32 = 15;
const TIMER_REAP: i32 = 17;
pub const TIMER_DISPLAY_REVERT: i32 = 16;

static ICON_CACHE_MAP: OnceLock<Mutex<HashMap<(String, String, String), String>>> = OnceLock::new();
static COLOR_CACHE_MAP: OnceLock<Mutex<HashMap<(String, String), (String, String)>>> = OnceLock::new();

fn icon_cache_dir() -> PathBuf {
    cache_dir().join("icons")
}

fn art_cache_dir() -> PathBuf {
    cache_dir().join("art")
}

fn short_hash(s: &str) -> String {
    let mut h = Sha256::new();
    h.update(s.as_bytes());
    let d = h.finalize();
    let mut out = String::with_capacity(12);
    for b in &d[..6] {
        out.push_str(&format!("{:02x}", b));
    }
    out
}

pub fn resolve_icon_to_url(icon_name: &str, cmd: &str, name: &str) -> String {
    let map_mtx = ICON_CACHE_MAP.get_or_init(|| Mutex::new(HashMap::new()));
    let key = (icon_name.to_string(), cmd.to_string(), name.to_string());
    if let Ok(guard) = map_mtx.lock() {
        if let Some(cached) = guard.get(&key) {
            return cached.clone();
        }
    }

    let ic_dir = icon_cache_dir();
    let _ = fs::create_dir_all(&ic_dir);

    let mut candidates: Vec<String> = Vec::new();
    if !icon_name.is_empty() && icon_name.is_ascii() {
        candidates.push(icon_name.to_string());
    }
    let low_all = format!("{} {}", cmd, name).to_lowercase();
    for &(k, v) in CMD_ICON_FALLBACKS {
        if low_all.contains(k) && !candidates.iter().any(|x| x == v) {
            candidates.push(v.to_string());
        }
    }
    if let Some(first_tok) = cmd.split_whitespace().next() {
        if let Some(base) = Path::new(first_tok).file_name().and_then(|s| s.to_str()) {
            if !base.is_empty() && !candidates.iter().any(|x| x == base) {
                candidates.push(base.to_string());
            }
        }
    }
    candidates.push("application-x-executable".to_string());

    let mut resolved = String::new();
    for cand in &candidates {
        let p = Path::new(cand);
        if p.is_file() {
            resolved = format!("file://{}", p.display());
            break;
        }
        let hash = short_hash(cand);
        let safe_name = sanitize_cache_filename(cand, 40);
        let out_png = ic_dir.join(format!("{}_{}.png", safe_name, hash));
        if out_png.is_file() {
            resolved = format!("file://{}", out_png.display());
            break;
        }
        if let (Ok(c_cand), Ok(c_out)) = (
            CString::new(cand.as_str()),
            CString::new(out_png.to_string_lossy().as_bytes()),
        ) {
            let path = unsafe { qt_resolve_theme_icon(c_cand.as_ptr(), c_out.as_ptr()) };
            if !path.is_null() {
                // The native thread-local result is valid until this thread's next lookup.
                let path = unsafe { std::ffi::CStr::from_ptr(path) }.to_string_lossy();
                resolved = format!("file://{path}");
                break;
            }
        }
    }

    if let Ok(mut guard) = map_mtx.lock() {
        if guard.len() > 2048 {
            guard.clear();
        }
        guard.insert(key, resolved.clone());
    }
    resolved
}

pub fn extract_colors_cached(img_url: &str, fallback_hex: &str) -> (String, String) {
    let map_mtx = COLOR_CACHE_MAP.get_or_init(|| Mutex::new(HashMap::new()));
    let key = (img_url.to_string(), fallback_hex.to_string());
    if let Ok(guard) = map_mtx.lock() {
        if let Some(res) = guard.get(&key) {
            return res.clone();
        }
    }
    let local_path = img_url.strip_prefix("file://").unwrap_or(img_url);
    if local_path.is_empty() || !Path::new(local_path).is_file() {
        return (fallback_hex.to_string(), "#cba6f7".to_string());
    }
    let (Ok(c_path), Ok(c_fb)) = (CString::new(local_path), CString::new(fallback_hex)) else {
        return (fallback_hex.to_string(), "#cba6f7".to_string());
    };
    let mut b1 = [0 as c_char; 16];
    let mut b2 = [0 as c_char; 16];
    unsafe {
        qt_extract_colors_from_image(c_path.as_ptr(), c_fb.as_ptr(), b1.as_mut_ptr(), b2.as_mut_ptr());
    }
    let c1 = unsafe { std::ffi::CStr::from_ptr(b1.as_ptr()) }
        .to_string_lossy()
        .into_owned();
    let c2 = unsafe { std::ffi::CStr::from_ptr(b2.as_ptr()) }
        .to_string_lossy()
        .into_owned();
    let res = (
        if c1.is_empty() { fallback_hex.to_string() } else { c1 },
        if c2.is_empty() { "#cba6f7".to_string() } else { c2 },
    );
    if let Ok(mut guard) = map_mtx.lock() {
        if guard.len() > 128 {
            guard.clear();
        }
        guard.insert(key, res.clone());
    }
    res
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u32;
    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            break;
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32;
        buf = (buf << 6) | val;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

fn trim_process_heap() {
    unsafe {
        qt_trim_qml_gc();
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        libc::malloc_trim(0);
    }
}

// Drain output while the command runs: a Sway tree can exceed the socket buffer.
fn fullscreen_query_output(program: &Path, args: &[&str], timeout: Duration) -> io::Result<Vec<u8>> {
    let (mut reader, writer) = UnixStream::pair()?;
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::from(OwnedFd::from(writer)))
        .stderr(Stdio::null())
        .spawn()?;
    let deadline = Instant::now() + timeout;
    let remaining = || deadline.checked_duration_since(Instant::now())
        .filter(|d| !d.is_zero())
        .ok_or(io::ErrorKind::TimedOut);
    let result = (|| {
        let mut output = Vec::new();
        let mut buf = [0; 16384];
        loop {
            reader.set_read_timeout(Some(remaining()?))?;
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => output.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Err(io::ErrorKind::TimedOut.into()),
                Err(e) => return Err(e),
            }
        }
        // A helper may close stdout before it exits.
        while child.try_wait()?.is_none() {
            thread::sleep(remaining()?.min(Duration::from_millis(2)));
        }
        Ok(output)
    })();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

fn cmd_c<S: AsRef<std::ffi::OsStr>>(program: S) -> Command {
    let mut c = Command::new(program);
    c.env("LC_ALL", "C");
    c
}

pub fn get_system_volume() -> (i32, bool) {
    if let Some(wpctl) = which_bin("wpctl") {
        if let Ok(out) = cmd_c(wpctl)
            .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
            .stderr(Stdio::null())
            .output()
        {
            let txt = String::from_utf8_lossy(&out.stdout);
            let muted = txt.contains("[MUTED]");
            for tok in txt.split_whitespace() {
                if tok.bytes().next().map(|b| b.is_ascii_digit()).unwrap_or(false) {
                    if let Ok(f) = tok.parse::<f64>() {
                        return (((f * 100.0).round() as i32).clamp(0, 100), muted);
                    }
                }
            }
        }
    }
    if let Some(pactl) = which_bin("pactl") {
        if let (Ok(v_out), Ok(m_out)) = (
            cmd_c(&pactl)
                .args(["get-sink-volume", "@DEFAULT_SINK@"])
                .stderr(Stdio::null())
                .output(),
            cmd_c(&pactl)
                .args(["get-sink-mute", "@DEFAULT_SINK@"])
                .stderr(Stdio::null())
                .output(),
        ) {
            let v_txt = String::from_utf8_lossy(&v_out.stdout);
            let m_txt = String::from_utf8_lossy(&m_out.stdout);
            let muted = m_txt.to_lowercase().contains("yes");
            for tok in v_txt.split(|c: char| !c.is_ascii_digit() && c != '%') {
                if let Some(num) = tok.strip_suffix('%') {
                    if let Ok(pct) = num.parse::<i32>() {
                        return (pct.clamp(0, 100), muted);
                    }
                }
            }
        }
    }
    if let Some(amixer) = which_bin("amixer") {
        if let Ok(out) = cmd_c(amixer)
            .args(["get", "Master"])
            .stderr(Stdio::null())
            .output()
        {
            let txt = String::from_utf8_lossy(&out.stdout);
            let muted = txt.contains("[off]");
            if let Some(lb) = txt.find('[') {
                let rest = &txt[lb + 1..];
                if let Some(p_idx) = rest.find("%]") {
                    if let Ok(pct) = rest[..p_idx].parse::<i32>() {
                        return (pct.clamp(0, 100), muted);
                    }
                }
            }
        }
    }
    (75, false)
}

pub fn get_system_mic_volume() -> (i32, bool) {
    if let Some(wpctl) = which_bin("wpctl") {
        if let Ok(out) = cmd_c(wpctl)
            .args(["get-volume", "@DEFAULT_AUDIO_SOURCE@"])
            .stderr(Stdio::null())
            .output()
        {
            let txt = String::from_utf8_lossy(&out.stdout);
            let muted = txt.contains("[MUTED]");
            for tok in txt.split_whitespace() {
                if tok.bytes().next().map(|b| b.is_ascii_digit()).unwrap_or(false) {
                    if let Ok(f) = tok.parse::<f64>() {
                        return (((f * 100.0).round() as i32).clamp(0, 100), muted);
                    }
                }
            }
        }
    }
    if let Some(pactl) = which_bin("pactl") {
        if let (Ok(v_out), Ok(m_out)) = (
            cmd_c(&pactl)
                .args(["get-source-volume", "@DEFAULT_SOURCE@"])
                .stderr(Stdio::null())
                .output(),
            cmd_c(&pactl)
                .args(["get-source-mute", "@DEFAULT_SOURCE@"])
                .stderr(Stdio::null())
                .output(),
        ) {
            let v_txt = String::from_utf8_lossy(&v_out.stdout);
            let m_txt = String::from_utf8_lossy(&m_out.stdout);
            let muted = m_txt.to_lowercase().contains("yes");
            for tok in v_txt.split(|c: char| !c.is_ascii_digit() && c != '%') {
                if let Some(num) = tok.strip_suffix('%') {
                    if let Ok(pct) = num.parse::<i32>() {
                        return (pct.clamp(0, 100), muted);
                    }
                }
            }
        }
    }
    (75, false)
}

pub fn parse_pactl_devices_json(raw: &str, default_name: &str, is_input: bool) -> Vec<Value> {
    let Ok(arr) = serde_json::from_str::<Vec<Value>>(raw) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in arr {
        let Some(obj) = item.as_object() else { continue };
        let name = obj.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
        if name.is_empty() {
            continue;
        }
        if is_input && name.ends_with(".monitor") {
            continue;
        }
        let desc = obj
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or(name)
            .trim();
        let muted = obj.get("mute").and_then(|v| v.as_bool()).unwrap_or(false);
        let mut vol_pct = 100i32;
        if let Some(vol_map) = obj.get("volume").and_then(|v| v.as_object()) {
            for (_ch, cv) in vol_map {
                if let Some(vp) = cv.get("value_percent").and_then(|v| v.as_str()) {
                    if let Ok(p) = vp.trim_end_matches('%').trim().parse::<i32>() {
                        vol_pct = p.clamp(0, 150);
                        break;
                    }
                }
            }
        }
        let active = !default_name.is_empty() && name == default_name;
        out.push(json!({
            "name": name,
            "desc": desc,
            "active": active,
            "volPct": vol_pct,
            "muted": muted,
        }));
    }
    out.sort_by(|a, b| {
        let aa = a.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
        let ba = b.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
        ba.cmp(&aa).then_with(|| {
            let ad = a.get("desc").and_then(|v| v.as_str()).unwrap_or("");
            let bd = b.get("desc").and_then(|v| v.as_str()).unwrap_or("");
            ad.cmp(bd)
        })
    });
    out
}

pub fn parse_pactl_devices_text(raw: &str, default_name: &str, is_input: bool) -> Vec<Value> {
    let mut out = Vec::new();
    let mut cur_name = String::new();
    let mut cur_desc = String::new();
    let mut cur_muted = false;
    let mut cur_vol = 100i32;

    let flush = |out: &mut Vec<Value>, name: &mut String, desc: &mut String, muted: bool, vol: i32| {
        let nm = name.trim();
        if !nm.is_empty() && !(is_input && nm.ends_with(".monitor")) {
            let d = if desc.trim().is_empty() { nm } else { desc.trim() };
            out.push(json!({
                "name": nm,
                "desc": d,
                "active": !default_name.is_empty() && nm == default_name,
                "volPct": vol,
                "muted": muted,
            }));
        }
        name.clear();
        desc.clear();
    };

    for line in raw.lines() {
        let tr = line.trim();
        if tr.starts_with("Sink #") || tr.starts_with("Source #") {
            flush(&mut out, &mut cur_name, &mut cur_desc, cur_muted, cur_vol);
            cur_muted = false;
            cur_vol = 100;
        } else if let Some(rest) = tr.strip_prefix("Name:") {
            cur_name = rest.trim().to_string();
        } else if let Some(rest) = tr.strip_prefix("Description:") {
            cur_desc = rest.trim().to_string();
        } else if let Some(rest) = tr.strip_prefix("Mute:") {
            cur_muted = rest.trim().eq_ignore_ascii_case("yes");
        } else if tr.starts_with("Volume:") {
            for tok in tr.split(|c: char| !c.is_ascii_digit() && c != '%') {
                if let Some(num) = tok.strip_suffix('%') {
                    if let Ok(p) = num.parse::<i32>() {
                        cur_vol = p.clamp(0, 150);
                        break;
                    }
                }
            }
        }
    }
    flush(&mut out, &mut cur_name, &mut cur_desc, cur_muted, cur_vol);
    out.sort_by(|a, b| {
        let aa = a.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
        let ba = b.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
        ba.cmp(&aa)
    });
    out
}

pub fn collect_audio_devices() -> (Vec<Value>, Vec<Value>, i32, bool) {
    let (mic_pct, mic_muted) = get_system_mic_volume();
    let Some(pactl) = which_bin("pactl") else {
        return (Vec::new(), Vec::new(), mic_pct, mic_muted);
    };
    let def_sink = cmd_c(&pactl)
        .args(["get-default-sink"])
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let def_source = cmd_c(&pactl)
        .args(["get-default-source"])
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();

    let outputs = cmd_c(&pactl)
        .args(["-f", "json", "list", "sinks"])
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| parse_pactl_devices_json(&String::from_utf8_lossy(&o.stdout), &def_sink, false))
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| {
            cmd_c(&pactl)
                .args(["list", "sinks"])
                .stderr(Stdio::null())
                .output()
                .ok()
                .map(|o| parse_pactl_devices_text(&String::from_utf8_lossy(&o.stdout), &def_sink, false))
                .unwrap_or_default()
        });

    let inputs = cmd_c(&pactl)
        .args(["-f", "json", "list", "sources"])
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| parse_pactl_devices_json(&String::from_utf8_lossy(&o.stdout), &def_source, true))
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| {
            cmd_c(&pactl)
                .args(["list", "sources"])
                .stderr(Stdio::null())
                .output()
                .ok()
                .map(|o| parse_pactl_devices_text(&String::from_utf8_lossy(&o.stdout), &def_source, true))
                .unwrap_or_default()
        });

    (outputs, inputs, mic_pct, mic_muted)
}

pub fn read_sysfs_backlight() -> Option<(i32, i32)> {
    let rd = fs::read_dir("/sys/class/backlight").ok()?;
    for entry in rd.flatten() {
        let p = entry.path();
        let cur: i32 = fs::read_to_string(p.join("brightness")).ok()?.trim().parse().ok()?;
        let max_b: i32 = fs::read_to_string(p.join("max_brightness")).ok()?.trim().parse().ok()?;
        if max_b > 0 {
            let pct = (((cur as f64) / (max_b as f64)) * 100.0).round() as i32;
            return Some((pct.clamp(5, 100), max_b));
        }
    }
    None
}

pub fn is_unnamed_bt_device(name: &str, mac: &str) -> bool {
    let clean = name.trim();
    if clean.is_empty() || matches!(clean.to_ascii_lowercase().as_str(), "unknown" | "unnamed" | "n/a") {
        return true;
    }
    let clean_up = clean.to_ascii_uppercase();
    let mac_up = mac.to_ascii_uppercase();
    if clean_up == mac_up || clean_up == mac_up.replace(':', "-") {
        return true;
    }
    // XX:XX:XX:XX:XX:XX or XX-XX-XX-XX-XX-XX
    if clean.len() == 17 {
        let bytes = clean.as_bytes();
        let sep = bytes[2];
        if (sep == b':' || sep == b'-')
            && (0..6).all(|i| {
                let o = i * 3;
                bytes[o].is_ascii_hexdigit()
                    && bytes[o + 1].is_ascii_hexdigit()
                    && (i == 5 || bytes[o + 2] == sep)
            })
        {
            return true;
        }
    }
    false
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum ControlWrite { Volume, Brightness, Microphone, Toggle }

type WriteJob = (ControlWrite, Box<dyn FnOnce() + Send>);

#[derive(Default)]
struct ControlWrites {
    running: bool,
    jobs: std::collections::VecDeque<WriteJob>,
}

// A burst owns one worker. Keep discrete mute operations in order and replace
// adjacent slider writes with the last requested value.
fn queue_control_write(kind: ControlWrite, write: impl FnOnce() + Send + 'static) {
    static QUEUE: OnceLock<Mutex<ControlWrites>> = OnceLock::new();
    let queue = QUEUE.get_or_init(Mutex::default);
    let mut state = queue.lock().unwrap();
    if kind != ControlWrite::Toggle && state.jobs.back().is_some_and(|job| job.0 == kind) {
        state.jobs.pop_back();
    }
    state.jobs.push_back((kind, Box::new(write)));
    if state.running { return; }
    state.running = true;
    drop(state);
    thread::spawn(move || loop {
        let job = {
            let mut state = queue.lock().unwrap();
            match state.jobs.pop_front() {
                Some(job) => job,
                None => { state.running = false; return; }
            }
        };
        (job.1)();
        thread::sleep(Duration::from_millis(30));
    });
}

static BACKGROUND_CHILDREN: Mutex<Vec<Child>> = Mutex::new(Vec::new());

trait BackgroundCommand {
    fn spawn_background(&mut self) -> io::Result<()>;
}

impl BackgroundCommand for Command {
    fn spawn_background(&mut self) -> io::Result<()> {
        let child = self.spawn()?;
        let mut children = BACKGROUND_CHILDREN.lock().unwrap();
        children.push(child);
        if children.len() == 1 { arm_qt_timer(TIMER_REAP, 1000, false); }
        Ok(())
    }
}

fn reap_finished_children(children: &mut Vec<Child>) {
    children.retain_mut(|child| match child.try_wait() {
        Ok(None) => true,
        Ok(Some(_)) => false,
        Err(e) => e.raw_os_error() != Some(libc::ECHILD),
    });
}

fn spawn_isolated_argv(argv: &[String]) {
    if argv.is_empty() {
        return;
    }
    let spawn_one = |prog: &str, args: &[String]| -> bool {
        let mut c = Command::new(prog);
        c.args(args)
            .env_remove("QT_WAYLAND_SHELL_INTEGRATION")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        unsafe {
            use std::os::unix::process::CommandExt;
            c.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
        c.spawn_background().is_ok()
    };

    if let Some(sd_run) = which_bin("systemd-run") {
        let mut args = vec![
            "--user".to_string(),
            "--scope".to_string(),
            "--collect".to_string(),
            "--".to_string(),
        ];
        args.extend(argv.iter().cloned());
        if spawn_one(&sd_run.to_string_lossy(), &args) {
            return;
        }
    }
    let _ = spawn_one(&argv[0], &argv[1..]);
}

fn split_simple_words(cmd: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut chars = cmd.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            '\\' if !in_single => {
                if let Some(nxt) = chars.next() {
                    cur.push(nxt);
                }
            }
            c if c.is_whitespace() && !in_single && !in_double => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn is_interactive_cli_cmd(cmd: &str) -> bool {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return false;
    }
    // Extract first non-env-assignment command token
    let mut first = "";
    for tok in trimmed.split_whitespace() {
        if tok.contains('=') && !tok.starts_with('/') && !tok.starts_with('.') {
            continue;
        }
        first = tok.rsplit('/').next().unwrap_or(tok);
        break;
    }
    matches!(
        first,
        "sudo" | "doas" | "su" | "htop" | "btop" | "top" | "atop" | "nvtop" | "iotop"
        | "fastfetch" | "neofetch" | "screenfetch" | "pacman" | "yay" | "paru" | "apt"
        | "apt-get" | "dnf" | "zypper" | "xbps-install" | "apk" | "flatpak" | "snap"
        | "nvim" | "vim" | "vi" | "nano" | "micro" | "emacs" | "helix" | "hx"
        | "ssh" | "sftp" | "scp" | "rsync" | "ping" | "traceroute" | "mtr" | "dig" | "nslookup"
        | "curl" | "wget" | "ls" | "ll" | "la" | "eza" | "exa" | "tree" | "cat" | "bat" | "less"
        | "grep" | "rg" | "fd" | "find" | "df" | "du" | "ncdu" | "free" | "ip" | "ss" | "netstat"
        | "ps" | "journalctl" | "dmesg" | "lsblk" | "lscpu" | "lspci" | "lsusb" | "uname" | "uptime"
        | "sensors" | "nvidia-smi" | "watch" | "git" | "cargo" | "rustc" | "python" | "python3"
        | "node" | "npm" | "pnpm" | "yarn" | "docker" | "podman" | "kubectl" | "tmux" | "screen"
        | "man" | "info" | "ranger" | "yazi" | "lf" | "mc" | "echo" | "printf" | "env" | "whoami"
        | "id" | "date" | "cal" | "which" | "whereis" | "file" | "stat" | "head" | "tail" | "wc"
    )
}

fn launch_in_terminal(cmd: &str) {
    let shell_cmd = format!(
        "{}; printf '\\n[DynaIS] Komut tamamlandi. Kapatmak icin Enter... '; read _",
        cmd.trim()
    );
    let terms: &[(&str, &[&str])] = &[
        ("konsole", &["-e", "sh", "-lc"]),
        ("kitty", &["sh", "-lc"]),
        ("alacritty", &["-e", "sh", "-lc"]),
        ("foot", &["sh", "-lc"]),
        ("wezterm", &["start", "--", "sh", "-lc"]),
        ("ptyxis", &["--", "sh", "-lc"]),
        ("kgx", &["-e", "sh", "-lc"]),
        ("gnome-terminal", &["--", "sh", "-lc"]),
        ("xfce4-terminal", &["-x", "sh", "-lc"]),
        ("xterm", &["-e", "sh", "-lc"]),
    ];
    for &(bin, flags) in terms {
        if which_bin(bin).is_some() {
            let mut argv = vec![bin.to_string()];
            argv.extend(flags.iter().map(|s| s.to_string()));
            argv.push(shell_cmd);
            spawn_isolated_argv(&argv);
            return;
        }
    }
    // Fallback if no terminal emulator is found
    spawn_isolated_argv(&["sh".to_string(), "-lc".to_string(), cmd.trim().to_string()]);
}

fn launch_command_detached(cmd: &str) {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return;
    }
    let has_meta = ["|", "&&", "||", ";", ">", "<", "$", "`", "~", "*", "?", "(", ")", "&"]
        .iter()
        .any(|tok| trimmed.contains(tok));
    let first_has_eq = trimmed
        .split_whitespace()
        .next()
        .map(|t| t.contains('=') && !t.starts_with('/') && !t.starts_with('.'))
        .unwrap_or(false);
    if has_meta || first_has_eq {
        spawn_isolated_argv(&["sh".to_string(), "-lc".to_string(), trimmed.to_string()]);
    } else {
        let argv = split_simple_words(trimmed);
        if !argv.is_empty() {
            if !argv[0].starts_with('/') && !argv[0].starts_with('.') && which_bin(&argv[0]).is_none() {
                // Might be a shell builtin/function/user-PATH command
                spawn_isolated_argv(&["sh".to_string(), "-lc".to_string(), trimmed.to_string()]);
            } else {
                spawn_isolated_argv(&argv);
            }
        }
    }
}

fn strip_html_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut inside = false;
    for ch in s.chars() {
        if ch == '<' {
            inside = true;
        } else if ch == '>' {
            inside = false;
        } else if !inside {
            out.push(ch);
        }
    }
    out.trim().to_string()
}

#[derive(Clone, Debug, PartialEq)]
pub struct MprisPlayer {
    pub service: String,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub art_url: String,
    pub icon_url: String,
    pub track_id: String,
    pub len_sec: i32,
    pub pos_sec: i32,
    pub pos_fetched: bool,
    pub has_de: bool,
}

struct MediaArtRequest {
    generation: u64,
    art_url: String,
    fallback_icon: String,
    accent_hex: String,
}

pub fn query_wifi_status() -> (bool, String, i32) {
    let mut wifi_on = true;
    let mut ssid = String::new();
    let mut signal = 0i32;
    let mut nm_reported_networks = false;

    if let Some(nmcli) = which_bin("nmcli") {
        if let Ok(out) = cmd_c(&nmcli)
            .args(["radio", "wifi"])
            .stderr(Stdio::null())
            .output()
        {
            let s = String::from_utf8_lossy(&out.stdout);
            let tr = s.trim();
            if !tr.is_empty() {
                wifi_on = tr == "enabled";
            }
        }
        if wifi_on {
            if let Ok(out) = cmd_c(&nmcli)
                .args(["-t", "-f", "ACTIVE,SSID,SIGNAL", "dev", "wifi"])
                .stderr(Stdio::null())
                .output()
            {
                nm_reported_networks = out.status.success();
                for ln in String::from_utf8_lossy(&out.stdout).lines() {
                    let line = ln.trim();
                    if let Some(rest) = line.strip_prefix("yes:") {
                        if let Some((raw_ssid, sig_str)) = rest.rsplit_once(':') {
                            let clean_ssid = raw_ssid.replace("\\:", ":").trim().to_string();
                            if !clean_ssid.is_empty() {
                                ssid = clean_ssid;
                                signal = sig_str.trim().parse::<i32>().unwrap_or(70).clamp(0, 100);
                                break;
                            }
                        }
                    }
                }
            }
        }
    } else {
        // Fallback for non-NetworkManager distros (iwd, wpa_supplicant, ConnMan)
        if let Ok(rd) = fs::read_dir("/sys/class/rfkill") {
            for ent in rd.flatten() {
                let p = ent.path();
                if fs::read_to_string(p.join("type"))
                    .map(|t| t.trim() == "wlan")
                    .unwrap_or(false)
                {
                    if let Ok(soft) = fs::read_to_string(p.join("soft")) {
                        wifi_on = soft.trim() == "0";
                        break;
                    }
                }
            }
        }
    }

    if wifi_on && ssid.is_empty() && !nm_reported_networks {
        if let Some(iwgetid) = which_bin("iwgetid") {
            if let Ok(out) = cmd_c(iwgetid).arg("-r").stderr(Stdio::null()).output() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() {
                    ssid = s;
                }
            }
        } else if let Some(iw) = which_bin("iw") {
            if let Ok(out) = cmd_c(iw).arg("dev").stderr(Stdio::null()).output() {
                for ln in String::from_utf8_lossy(&out.stdout).lines() {
                    if let Some(rest) = ln.trim().strip_prefix("ssid ") {
                        let s = rest.trim().to_string();
                        if !s.is_empty() {
                            ssid = s;
                            break;
                        }
                    }
                }
            }
        }
        if !ssid.is_empty() && signal == 0 {
            if let Ok(wireless) = fs::read_to_string("/proc/net/wireless") {
                for ln in wireless.lines().skip(2) {
                    let toks: Vec<&str> = ln.split_whitespace().collect();
                    if toks.len() >= 3 {
                        let qual_str = toks[2].trim_end_matches('.');
                        if let Ok(q) = qual_str.parse::<f64>() {
                            signal = ((q * 100.0 / 70.0).round() as i32).clamp(1, 100);
                            break;
                        }
                    }
                }
            }
            if signal == 0 {
                signal = 75;
            }
        }
    }

    if !wifi_on {
        ssid.clear();
        signal = 0;
    }
    (wifi_on, ssid, signal)
}

pub fn query_upower_bt_battery(mac: &str) -> i32 {
    let Some(upower) = which_bin("upower") else {
        return -1;
    };
    let Ok(out) = cmd_c(upower).arg("-d").stderr(Stdio::null()).output() else {
        return -1;
    };
    let mac_low = mac.trim().to_lowercase();
    let mac_underscore = mac_low.replace(':', "_");
    let mac_dash = mac_low.replace(':', "-");

    let txt = String::from_utf8_lossy(&out.stdout);
    let mut fallback_bt_pct = -1i32;
    for block in txt.split("\nDevice:") {
        let b_low = block.to_lowercase();
        let mut pct_opt = None;
        for ln in block.lines() {
            if let Some(rest) = ln.trim().strip_prefix("percentage:") {
                if let Ok(p) = rest.trim().trim_end_matches('%').trim().parse::<f64>() {
                    let pi = (p.round() as i32).clamp(0, 100);
                    pct_opt = Some(pi);
                    break;
                }
            }
        }
        let Some(pct) = pct_opt else { continue };
        if !mac_low.is_empty()
            && (b_low.contains(&mac_low)
                || b_low.contains(&mac_underscore)
                || b_low.contains(&mac_dash))
        {
            return pct;
        }
        if fallback_bt_pct < 0
            && !b_low.contains("line_power")
            && !b_low.contains("battery_bat")
            && (b_low.contains("bluez")
                || b_low.contains("headset")
                || b_low.contains("headphones")
                || b_low.contains("mouse")
                || b_low.contains("keyboard")
                || b_low.contains("gamepad"))
        {
            fallback_bt_pct = pct;
        }
    }
    fallback_bt_pct
}

pub fn summarize_bt_connected(devs: &[Value]) -> (i32, String, i32) {
    let mut count = 0i32;
    let mut first_name = String::new();
    let mut first_mac = String::new();
    let mut battery = -1i32;
    for d in devs {
        if d.get("connected").and_then(|v| v.as_bool()).unwrap_or(false) {
            count += 1;
            if first_name.is_empty() {
                first_name = d
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                first_mac = d
                    .get("mac")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
            }
            if battery < 0 {
                let b = d.get("battery").and_then(|v| v.as_i64()).unwrap_or(-1) as i32;
                if (0..=100).contains(&b) {
                    battery = b;
                }
            }
        }
    }
    if count > 0 && battery < 0 {
        battery = query_upower_bt_battery(&first_mac);
    }
    (count, first_name, battery)
}

pub fn query_power_profile() -> String {
    match unsafe { qt_power_profile() } {
        1 => return "power-saver".into(),
        2 => return "balanced".into(),
        3 => return "performance".into(),
        _ => {}
    }
    if let Some(pctl) = which_bin("powerprofilesctl") {
        if let Ok(out) = cmd_c(pctl).arg("get").stderr(Stdio::null()).output() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_lowercase();
            if matches!(s.as_str(), "power-saver" | "balanced" | "performance") {
                return s;
            }
        }
    }
    if let Some(tuned) = which_bin("tuned-adm") {
        if let Ok(out) = cmd_c(tuned).arg("active").stderr(Stdio::null()).output() {
            let s = String::from_utf8_lossy(&out.stdout).to_lowercase();
            if s.contains("powersave") || s.contains("battery") {
                return "power-saver".to_string();
            }
            if s.contains("performance") || s.contains("latency") || s.contains("throughput") {
                return "performance".to_string();
            }
        }
    }
    if let Ok(acpi) = fs::read_to_string("/sys/firmware/acpi/platform_profile") {
        let tr = acpi.trim().to_lowercase();
        if tr.contains("low-power") || tr.contains("quiet") || tr == "power-saver" {
            return "power-saver".to_string();
        }
        if tr.contains("performance") {
            return "performance".to_string();
        }
    }
    if let Ok(epp) = fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference") {
        let tr = epp.trim().to_lowercase();
        if tr == "power" {
            return "power-saver".to_string();
        }
        if tr == "performance" {
            return "performance".to_string();
        }
    }
    "balanced".to_string()
}

pub fn apply_power_profile(profile: &str) {
    if let Some(pctl) = which_bin("powerprofilesctl") {
        if cmd_c(pctl)
            .args(["set", profile])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            return;
        }
    }
    if let Some(tuned) = which_bin("tuned-adm") {
        let tp = match profile {
            "power-saver" => "powersave",
            "performance" => "throughput-performance",
            _ => "balanced",
        };
        let _ = cmd_c(tuned)
            .args(["profile", tp])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

pub fn is_browser_window_class(win_class: &str) -> bool {
    let low = win_class.trim().to_lowercase();
    if low.is_empty() {
        return false;
    }
    const BROWSERS: &[&str] = &[
        "firefox",
        "librewolf",
        "waterfox",
        "floorp",
        "zen",
        "icecat",
        "palemoon",
        "mullvadbrowser",
        "tor browser",
        "chromium",
        "chrome",
        "brave",
        "vivaldi",
        "opera",
        "msedge",
        "microsoft-edge",
        "thorium",
        "helium",
        "epiphany",
        "gnome-web",
        "falkon",
        "konqueror",
        "qutebrowser",
        "midori",
        "nyxt",
        "ladybird",
        "yandex",
        "slimjet",
    ];
    BROWSERS.iter().any(|b| low.contains(b))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EditSnapshot {
    layout: CcLayout,
    shortcuts: Vec<Shortcut>,
    show_labels: bool,
    show_tile_labels: bool,
}

pub struct DynaisState {
    pub cfg: DynaisConfig,
    pub tr: Arc<BTreeMap<String, String>>,
    pub clock_font_url: String,
    pub clock_font_family: String,
    pub shortcuts_raw: Vec<Shortcut>,
    pub shortcuts_val: Vec<Value>,
    pub desktop_apps: Arc<[DesktopApp]>,
    pub search_query: String,
    pub search_results: Vec<Value>,

    pub mode: String,
    pub cc_sub_menu: String,
    pub wifi_networks: Vec<Value>,
    pub bt_devices_raw: Vec<Value>,
    pub wifi_scanning: bool,
    pub wifi_connecting: bool,
    pub wifi_error: &'static str,
    pub bt_scanning: bool,
    pub wifi_password_ssid: String,

    pub fullscreen_active: bool,
    pub fullscreen_is_browser: bool,
    fullscreen_window: String,
    gamescope_pid: Option<u32>,
    gamescope_cursor_grabbed: bool,
    gamescope_input_target: Option<(u32, u32)>,
    gamescope_pointer_captured: bool,
    cursor_zone_since: Option<Instant>,
    fullscreen_cursor_probe: Option<CursorProbe>,
    pub kwin_cursor_active: bool,
    gnome_cursor_active: bool,
    legacy_gnome_fullscreen: bool,
    fullscreen_bridge_epoch: u64,
    pub cursor_peek: bool,
    pub desktop_focused: bool,
    pub search_forced: bool,
    pub requested_cc_tab: String,
    pub fs_cursor_x: f64,
    pub fs_cursor_y: f64,
    pub fs_cursor_visible: bool,

    pub all_players: Vec<MprisPlayer>,
    pub primary_player_idx: usize,
    pub primary_task_key: String,
    progress_tasks: Vec<crate::progress::Task>,
    pub selected_service: String,
    pub active_service: String,
    pub task_queue: Vec<String>,
    pub secondary_tasks: Vec<Value>,
    pub expanded_show_clock: bool,
    pub expanded_back_tasks: Vec<Value>,
    pub secondary_icon_url: String,
    pub secondary_is_clock: bool,

    pub has_media: bool,
    pub is_playing: bool,
    pub track_title: String,
    pub track_artist: String,
    pub track_art: String,
    pub raw_art_url: String,
    media_art_generation: u64,
    pub player_icon_url: String,
    pub cover_color1: String,
    pub cover_color2: String,
    pub track_pos_sec: i32,
    pub track_len_sec: i32,
    pub track_id: String,
    pub ignoring_pos_poll: bool,

    pub slider_icon: String,
    pub slider_pct: i32,
    pub slider_text: String,
    pub osd_popup_active: bool,
    pub dnd_glow_color1: String,
    pub dnd_glow_color2: String,

    pub audio_outputs: Vec<Value>,
    pub audio_inputs: Vec<Value>,
    pub mic_pct: i32,
    pub mic_muted: bool,
    pub audio_scanning: bool,
    pub display_outputs: Vec<Value>,
    pub display_scanning: bool,
    pub display_revert_snap: Option<DisplayChange>,
    pub display_change_failed: bool,
    pub display_confirm_sec: i32,
    pub use_layer_shell: bool,

    pub notif_title: String,
    pub notif_body: String,
    pub notif_icon_url: String,
    pub notif_dbus_id: u32,
    pub notif_actions: Vec<Value>,
    pub notif_desktop_entry: String,
    pub notif_app_name: String,
    pub notif_has_default: bool,
    pub notif_rules: BTreeMap<String, Value>,
    pub notif_history: Vec<Value>,
    pub notif_seq: i64,

    pub sudo_prompt_title: String,
    pub sudo_prompt_subtitle: String,
    pub sudo_prompt_error: String,
    pub sudo_prompt_busy: bool,
    pub distro_update_running: bool,
    pub pending_distro_plan: Option<crate::distro_update::DistroUpdatePlan>,

    pub cal_year: i32,
    pub cal_month: u32,
    pub cal_selected_date: String,
    pub cal_events: Vec<CalendarEvent>,
    pub cal_seq: i64,
    pub cal_input_active: bool,

    pub cc_edit_active: bool,
    pub cc_edit_snapshot: Option<EditSnapshot>,
    pub cc_layout: CcLayout,

    pub vol_pct: i32,
    pub vol_muted: bool,
    pub bri_pct: i32,
    pub bri_max: i32,
    pub adapters: crate::network::Adapters,
    pub bt_present: bool,
    pub wifi_on: bool,
    pub wifi_ssid: String,
    pub wifi_signal_pct: i32,
    pub bt_on: bool,
    pub bt_connected_count: i32,
    pub bt_connected_name: String,
    pub bt_battery_pct: i32,
    pub dark_theme: bool,
    pub hotspot_on: bool,
    pub hotspot_ssid: String,
    pub hotspot_password: String,
    pub hotspot_error: &'static str,
    pub hotspot_busy: bool,
    pub hotspot_input_active: bool,
    pub nightlight_on: bool,
    pub airplane_on: bool,
    pub dnd_on: bool,
    pub dnd_until: Option<Instant>,
    pub dnd_remaining_min: i32,
    pub dnd_cookie: u32,
    pub caffeine_on: bool,
    pub caffeine_until: Option<Instant>,
    pub caffeine_remaining_min: i32,
    pub caffeine_cookie: u32,
    pub caffeine_proc: Option<std::process::Child>,
    pub power_profile: String,
    pub bat_pct: i32,
    pub bat_charging: bool,
    pub cpu_pct: i32,
    pub ram_pct: i32,
    pub prev_cpu: (u64, u64),
    pub cc_opened_ts: Instant,
    pub prev_outside_btn_mask: u32,
    outside_probe: Option<CursorProbe>,

    pub task_list: Vec<Value>,
    pub task_sort: String,
    pub tm_active: bool,
    pub tm_busy: bool,
    tm_session: u64,
    pub net_total_text: String,

    pub ignoring_vol_watch: bool,
    pub ignoring_bri_watch: bool,
    pub sys_refresh_busy: bool,
    pub poll_tick: u32,
    pub collapse_timer_running: bool,
}

pub struct DynaisEngine {
    pub state: Mutex<DynaisState>,
    pub tm_sampler: Mutex<TaskManagerSampler>,
    pub mpris_tx: Mutex<Option<std::sync::mpsc::SyncSender<bool>>>,
    pub current_desktop: String,
}

impl DynaisEngine {
    pub fn new() -> Arc<Self> {
        let _ = fs::create_dir_all(config_dir());
        let cfg = load_config();
        let tr = shared_translations(&cfg.language);
        let shortcuts_raw = load_shortcuts_raw();
        let cc_layout = load_cc_layout();
        let (vol_pct, vol_muted) = get_system_volume();
        let (bri_pct, bri_max) = read_sysfs_backlight().unwrap_or((75, 10000));

        let notif_rules = load_notif_rules();
        let notif_history = load_notif_history();
        let notif_seq = notif_history
            .iter()
            .filter_map(|v| v.get("id").and_then(|x| x.as_i64()))
            .max()
            .unwrap_or(0);

        let (cal_year, cal_month, _, _, _, _, _) = local_now_parts();
        let cal_selected_date = today_ymd_string();
        let cal_events = load_cal_events();
        let cal_seq = cal_events.iter().map(|e| e.id).max().unwrap_or(0);

        let init_mode = if cfg.idle_mode == "pill" {
            "idle".to_string()
        } else {
            "hidden".to_string()
        };
        let accent = cfg.accent_color.clone();

        let mut prev_cpu = (0u64, 0u64);
        let (bat_pct, bat_charging, cpu_pct, ram_pct) = read_sys_metrics(&mut prev_cpu);

        let mut st = DynaisState {
            cfg,
            tr,
            clock_font_url: String::new(),
            clock_font_family: String::new(),
            shortcuts_raw,
            shortcuts_val: Vec::new(),
            desktop_apps: Arc::from([]),
            search_query: String::new(),
            search_results: Vec::new(),
            mode: init_mode,
            cc_sub_menu: String::new(),
            wifi_networks: Vec::new(),
            bt_devices_raw: Vec::new(),
            wifi_scanning: false,
            wifi_connecting: false,
            wifi_error: "",
            bt_scanning: false,
            wifi_password_ssid: String::new(),
            fullscreen_active: false,
            fullscreen_is_browser: false,
            fullscreen_window: String::new(),
            gamescope_pid: None,
            gamescope_cursor_grabbed: false,
            gamescope_input_target: None,
            gamescope_pointer_captured: false,
            cursor_zone_since: None,
            fullscreen_cursor_probe: None,
            kwin_cursor_active: false,
            gnome_cursor_active: false,
            legacy_gnome_fullscreen: false,
            fullscreen_bridge_epoch: 0,
            cursor_peek: false,
            desktop_focused: false,
            search_forced: false,
            requested_cc_tab: String::new(),
            fs_cursor_x: 0.0,
            fs_cursor_y: 0.0,
            fs_cursor_visible: false,

            all_players: Vec::new(),
            primary_player_idx: 0,
            primary_task_key: "clock".to_string(),
            progress_tasks: Vec::new(),
            selected_service: String::new(),
            active_service: String::new(),
            task_queue: vec!["clock".to_string()],
            secondary_tasks: Vec::new(),
            expanded_show_clock: false,
            expanded_back_tasks: Vec::new(),
            secondary_icon_url: String::new(),
            secondary_is_clock: false,
            has_media: false,
            is_playing: false,
            track_title: String::new(),
            track_artist: String::new(),
            track_art: String::new(),
            raw_art_url: String::new(),
            media_art_generation: 0,
            player_icon_url: String::new(),
            cover_color1: accent.clone(),
            cover_color2: "#cba6f7".to_string(),
            track_pos_sec: 0,
            track_len_sec: 0,
            track_id: String::new(),
            ignoring_pos_poll: false,
            slider_icon: "volume".to_string(),
            slider_pct: vol_pct,
            slider_text: format!("{}%", vol_pct),
            osd_popup_active: false,
            dnd_glow_color1: accent,
            dnd_glow_color2: "#cba6f7".to_string(),
            audio_outputs: Vec::new(),
            audio_inputs: Vec::new(),
            mic_pct: 75,
            mic_muted: false,
            audio_scanning: false,
            display_outputs: Vec::new(),
            display_scanning: false,
            display_revert_snap: None,
            display_change_failed: false,
            display_confirm_sec: 0,
            use_layer_shell: true,
            notif_title: String::new(),
            notif_body: String::new(),
            notif_icon_url: String::new(),
            notif_dbus_id: 0,
            notif_actions: Vec::new(),
            notif_desktop_entry: String::new(),
            notif_app_name: String::new(),
            notif_has_default: false,
            notif_rules,
            notif_history,
            notif_seq,
            sudo_prompt_title: String::new(),
            sudo_prompt_subtitle: String::new(),
            sudo_prompt_error: String::new(),
            sudo_prompt_busy: false,
            distro_update_running: false,
            pending_distro_plan: None,
            cal_year,
            cal_month,
            cal_selected_date,
            cal_events,
            cal_seq,
            cal_input_active: false,
            cc_edit_active: false,
            cc_edit_snapshot: None,
            cc_layout,
            vol_pct,
            vol_muted,
            bri_pct,
            bri_max,
            adapters: Default::default(),
            bt_present: false,
            wifi_on: false,
            wifi_ssid: String::new(),
            wifi_signal_pct: 0,
            bt_on: false,
            bt_connected_count: 0,
            bt_connected_name: String::new(),
            bt_battery_pct: -1,
            dark_theme: true,
            hotspot_on: false,
            hotspot_ssid: "DynaIS-Hotspot".to_string(),
            hotspot_password: String::new(),
            hotspot_error: "",
            hotspot_busy: false,
            hotspot_input_active: false,
            nightlight_on: false,
            airplane_on: false,
            dnd_on: false,
            dnd_until: None,
            dnd_remaining_min: 0,
            dnd_cookie: 0,
            caffeine_on: false,
            caffeine_until: None,
            caffeine_remaining_min: 0,
            caffeine_cookie: 0,
            caffeine_proc: None,
            power_profile: "balanced".to_string(),
            bat_pct,
            bat_charging,
            cpu_pct,
            ram_pct,
            prev_cpu,
            cc_opened_ts: Instant::now(),
            prev_outside_btn_mask: 0,
            outside_probe: None,
            task_list: Vec::new(),
            task_sort: "cpu".to_string(),
            tm_active: false,
            tm_busy: false,
            tm_session: 0,
            net_total_text: "—".to_string(),
            ignoring_vol_watch: false,
            ignoring_bri_watch: false,
            sys_refresh_busy: false,
            poll_tick: 0,
            collapse_timer_running: false,
        };
        st.rebuild_shortcuts_val();

        Arc::new(Self {
            state: Mutex::new(st),
            tm_sampler: Mutex::new(TaskManagerSampler::default()),
            mpris_tx: Mutex::new(None),
            current_desktop: env::var("XDG_CURRENT_DESKTOP")
                .unwrap_or_default()
                .to_lowercase(),
        })
    }

    pub fn build_full_json(&self) -> String {
        let st = self.state.lock().unwrap();
        let patch = st.build_patch(SIG_ALL_INIT);
        serde_json::to_string(&patch).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn emit_groups(&self, mask: u32, task_switch_dir: i32) {
        let patch = {
            let st = self.state.lock().unwrap();
            st.build_patch(mask)
        };
        push_patch_to_qt(mask, task_switch_dir, &patch);
    }

    pub fn on_qt_ready(self: &Arc<Self>) {
        arm_qt_timer(TIMER_INIT, 80, true);

        // Setup KWin fullscreen, cursor-peek & optional KRunner suppression watcher if running on KDE Plasma
        let kwin_ok = self.reload_kwin_watcher();
        if kwin_ok {
            self.state.lock().unwrap().kwin_cursor_active = true;
        } else {
            self.start_fullscreen_polling();
        }
        self.sync_krunner_takeover();
    }

    pub fn sync_krunner_takeover(&self) {
        let de = self.current_desktop.clone();
        if !(de.contains("kde") || de.contains("plasma")) {
            return;
        }
        let takeover = {
            let st = self.state.lock().unwrap();
            st.cfg.desktop_type_search && st.cfg.suppress_de_search
        };
        if takeover {
            thread::spawn(|| {
                if let Some(sctl) = which_bin("systemctl") {
                    let _ = Command::new(sctl)
                        .args(["--user", "stop", "plasma-krunner.service"])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                }
                let _ = Command::new("pkill")
                    .args(["-x", "krunner"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                unsafe {
                    qt_set_krunner_service_takeover(true);
                }
            });
        } else {
            unsafe {
                qt_set_krunner_service_takeover(false);
            }
        }
    }

    pub fn reload_kwin_watcher(&self) -> bool {
        let suppress = {
            let st = self.state.lock().unwrap();
            st.cfg.desktop_type_search && st.cfg.suppress_de_search
        };
        let js_src = KWIN_WATCHER_JS.replace(
            "{{SUPPRESS_DE_SEARCH}}",
            if suppress { "true" } else { "false" },
        );
        let js_path = runtime_dir().join("dynais_fs_watcher.js");
        let _ = fs::write(&js_path, js_src);
        if let Ok(cs) = CString::new(js_path.to_string_lossy().as_bytes()) {
            unsafe { qt_setup_kwin_watcher(cs.as_ptr()) }
        } else {
            false
        }
    }

    pub fn suppress_builtin_de_search(&self) {
        let enabled = {
            let st = self.state.lock().unwrap();
            st.cfg.suppress_de_search
        };
        if !enabled {
            return;
        }
        let de = self.current_desktop.clone();
        if de.contains("kde") || de.contains("plasma") {
            unsafe {
                qt_hide_krunner();
            }
        } else if de.contains("gnome") || de.contains("unity") || de.contains("budgie") {
            if let Some(gdbus) = which_bin("gdbus") {
                let _ = Command::new(gdbus)
                    .args([
                        "call",
                        "--session",
                        "--dest",
                        "org.gnome.Shell",
                        "--object-path",
                        "/org/gnome/Shell",
                        "--method",
                        "org.freedesktop.DBus.Properties.Set",
                        "org.gnome.Shell",
                        "OverviewActive",
                        "<false>",
                    ])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn_background();
            }
        } else if de.contains("xfce") {
            let _ = Command::new("pkill")
                .args(["-x", "xfce4-appfinder"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn_background();
        }
    }

    pub fn handle_timer(self: &Arc<Self>, timer_id: i32) {
        match timer_id {
            TIMER_INIT => {
                {
                    let mut st = self.state.lock().unwrap();
                    for &(k, v) in CMD_ICON_FALLBACKS {
                        let _ = resolve_icon_to_url(v, k, k);
                    }
                    st.rebuild_shortcuts_val();
                }
                self.refresh_clock_font_async();
                self.sync_global_hotkeys();
                let eng_apps = Arc::clone(self);
                thread::spawn(move || {
                    let apps = shared_desktop_apps();
                    let mut st = eng_apps.state.lock().unwrap();
                    st.desktop_apps = apps;
                });
                self.emit_groups(SIG_SHORTCUTS | SIG_CONFIG, 0);
                trim_process_heap();
                self.refresh_system_controls();
                self.poll_mpris_async(true);
                trim_process_heap();
            }
            TIMER_COLLAPSE => {
                if self.state.lock().unwrap().collapse_timer_running {
                    self.on_collapse_timeout();
                }
            }
            TIMER_CC_LEAVE => {
                let should_close = {
                    let st = self.state.lock().unwrap();
                    st.wifi_password_ssid.is_empty()
                        && st.search_query.is_empty()
                        && !st.cal_input_active
                        && !st.hotspot_input_active
                        && !st.hotspot_busy
                        && !st.cc_edit_active
                        && !st.display_scanning && st.display_confirm_sec == 0
                };
                if should_close {
                    self.on_collapse_timeout();
                }
            }
            TIMER_REAP => {
                let mut children = BACKGROUND_CHILDREN.lock().unwrap();
                reap_finished_children(&mut children);
                if children.is_empty() { stop_qt_timer(TIMER_REAP); }
            }
            TIMER_PERIODIC => {
                let (mode, tick) = {
                    let mut st = self.state.lock().unwrap();
                    st.poll_tick = (st.poll_tick + 1) % 3600;
                    (st.mode.clone(), st.poll_tick)
                };
                if mode == "media_expanded" || mode == "control_center" {
                    self.poll_mpris_async(true);
                } else if tick % 2 == 0 {
                    self.poll_mpris_async(false);
                }
                if tick % 5 == 0 {
                    self.check_due_calendar_reminders();
                }
                self.check_timed_toggles();
                if mode == "control_center" {
                    let changed = {
                        let mut st = self.state.lock().unwrap();
                        let prev = (st.bat_pct, st.bat_charging, st.cpu_pct, st.ram_pct);
                        let (b, bc, c, r) = read_sys_metrics(&mut st.prev_cpu);
                        st.bat_pct = b;
                        st.bat_charging = bc;
                        st.cpu_pct = c;
                        st.ram_pct = r;
                        (b, bc, c, r) != prev
                    };
                    if changed {
                        self.emit_groups(SIG_SYSTEM, 0);
                    }
                    if tick % 8 == 0 {
                        self.refresh_system_controls();
                    }
                }
            }
            TIMER_X11_OUTSIDE => {
                self.poll_x11_outside_click();
            }
            TIMER_DISPLAY_REVERT => {
                let expired_snap = {
                    let mut st = self.state.lock().unwrap();
                    if st.display_confirm_sec > 1 {
                        st.display_confirm_sec -= 1;
                        None
                    } else {
                        st.display_confirm_sec = 0;
                        if st.display_revert_snap.is_some() { st.display_scanning = true; }
                        st.display_revert_snap.take()
                    }
                };
                if let Some(snap) = expired_snap {
                    stop_qt_timer(TIMER_DISPLAY_REVERT);
                    self.emit_groups(SIG_DISPLAY_LIST, 0);
                    self.revert_display_with_snapshot(snap);
                } else {
                    self.emit_groups(SIG_DISPLAY_LIST, 0);
                }
            }
            TIMER_MPRIS_QUICK => {
                self.poll_mpris_async(true);
            }
            TIMER_OSD_HIDE => {
                let changed = {
                    let mut st = self.state.lock().unwrap();
                    if st.osd_popup_active {
                        st.osd_popup_active = false;
                        true
                    } else {
                        false
                    }
                };
                if changed {
                    self.emit_groups(SIG_STATE, 0);
                }
            }
            TIMER_TM_DEBOUNCE | TIMER_TM_WARMUP | TIMER_TM_LIVE => {
                self.poll_task_manager_if_active();
            }
            TIMER_IGNORE_VOL => {
                self.state.lock().unwrap().ignoring_vol_watch = false;
            }
            TIMER_IGNORE_BRI => {
                self.state.lock().unwrap().ignoring_bri_watch = false;
            }
            TIMER_IGNORE_POS => {
                self.state.lock().unwrap().ignoring_pos_poll = false;
            }
            TIMER_FS_CURSOR => {
                self.poll_fs_cursor();
            }
            _ => {}
        }
    }

    pub fn handle_slot(self: &Arc<Self>, method: &str, args: &[Value]) {
        let s0 = || args.first().and_then(|v| v.as_str()).unwrap_or("").to_string();
        let s1 = || args.get(1).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let s2 = || args.get(2).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let s3 = || args.get(3).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let s4 = || args.get(4).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let s5 = || args.get(5).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let b0 = || args.first().and_then(|v| v.as_bool()).unwrap_or(false);
        let b1 = || args.get(1).and_then(|v| v.as_bool()).unwrap_or(false);
        let b2 = || args.get(2).and_then(|v| v.as_bool()).unwrap_or(false);
        let i0 = || args.first().and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let i1 = || args.get(1).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let i2 = || args.get(2).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let d0 = || args.first().and_then(|v| v.as_f64()).unwrap_or(0.0);
        let d3 = || args.get(3).and_then(|v| v.as_f64()).unwrap_or(60.0);

        match method {
            "releaseCenterCaches" => {
                {
                    let mut st = self.state.lock().unwrap();
                    if st.mode == "control_center" { return; }
                    st.outside_probe = None;
                    st.wifi_networks = Vec::new();
                    st.audio_outputs = Vec::new();
                    st.audio_inputs = Vec::new();
                    if st.display_confirm_sec == 0 { st.display_outputs = Vec::new(); }
                }
                self.emit_groups(SIG_WIFI_LIST | SIG_AUDIO_DEVICES | SIG_DISPLAY_LIST, 0);
                #[cfg(all(target_os = "linux", target_env = "gnu"))]
                unsafe { libc::malloc_trim(0); }
            }
            "setFullscreen" => self.set_fullscreen_info(b0(), ""),
            "setFullscreenInfo" => {
                // A running Shell may still have the previous bridge module loaded.
                // It reports fullscreen transitions but supplies no pointer coordinates.
                if self.current_desktop.contains("gnome") {
                    self.state.lock().unwrap().legacy_gnome_fullscreen = true;
                }
                self.set_fullscreen_info(b0(), &s1());
            }
            "setKWinFullscreenInfo" | "setGnomeFullscreenInfo" => {
                if method == "setGnomeFullscreenInfo" {
                    let mut st = self.state.lock().unwrap();
                    st.legacy_gnome_fullscreen = false;
                    if !st.gnome_cursor_active {
                        st.fullscreen_bridge_epoch = st.fullscreen_bridge_epoch.wrapping_add(1);
                        st.gnome_cursor_active = true;
                    }
                }
                self.update_fullscreen_window(
                    b0(),
                    &s1(),
                    &s2(),
                    args.get(3).and_then(Value::as_u64).and_then(|pid| u32::try_from(pid).ok()).unwrap_or(0),
                    args.get(4).and_then(Value::as_bool),
                );
            }
            "setGnomeBridgeDisabled" => {
                self.state.lock().unwrap().gnome_cursor_active = false;
                self.set_fullscreen_info(false, "");
            }
            "setCursorPeek" => self.set_cursor_peek(b0()),
            "setGamescopePointerCaptured" => {
                let mut st = self.state.lock().unwrap();
                st.gamescope_pointer_captured = b0() && st.gamescope_input_target.is_some();
            }
            "setDesktopFocused" => self.set_desktop_focused(b0()),
            "onDesktopSearchTyped" => self.on_desktop_search_typed(&s0()),
            "onGlobalHotkey" => self.on_global_hotkey(&s0()),
            "onKdeBrightnessChanged" => self.show_bri_osd(i0(), true),
            "onGnomeBrightnessChanged" => self.show_bri_osd(i0(), false),
            "setSearchQuery" => self.update_search_query(Some(&s0())),
            "clearSearch" => self.clear_search(),
            "executeSearchResult" => self.execute_search_result(&s0()),
            "swapActiveTask" => {
                let first_key = {
                    let st = self.state.lock().unwrap();
                    st.secondary_tasks
                        .first()
                        .and_then(|v| v.get("key"))
                        .and_then(|v| v.as_str())
                        .map(String::from)
                };
                if let Some(k) = first_key {
                    self.select_task(&k);
                }
            }
            "cycleTask" => self.cycle_task(i0()),
            "selectTask" => self.select_task(&s0()),
            "setHovered" => self.set_hovered(b0()),
            "openMediaExpanded" => {
                let changed = {
                    let mut st = self.state.lock().unwrap();
                    if st.has_media || !st.progress_tasks.is_empty() {
                        stop_qt_timer(TIMER_COLLAPSE);
                        st.collapse_timer_running = false;
                        st.mode = "media_expanded".to_string();
                        st.update_secondary_bubble_info();
                        true
                    } else {
                        false
                    }
                };
                if changed {
                    self.emit_groups(SIG_MEDIA | SIG_STATE, 0);
                }
            }
            "onPillClicked" => {
                stop_qt_timer(TIMER_COLLAPSE);
                stop_qt_timer(TIMER_CC_LEAVE);
                let is_cc = {
                    let mut st = self.state.lock().unwrap();
                    st.collapse_timer_running = false;
                    st.mode == "control_center"
                };
                if is_cc {
                    self.on_collapse_timeout();
                } else {
                    let need_x11_poll = {
                        let mut st = self.state.lock().unwrap();
                        st.cc_sub_menu.clear();
                        st.wifi_password_ssid.clear();
                        st.mode = "control_center".to_string();
                        st.update_secondary_bubble_info();
                        st.cc_opened_ts = Instant::now();
                        st.prev_outside_btn_mask = 0x700;
                        st.cfg.cc_close_on_outside_click
                            && !st.kwin_cursor_active
                            && !st.use_layer_shell
                    };
                    if need_x11_poll {
                        arm_qt_timer(TIMER_X11_OUTSIDE, 60, false);
                    }
                    self.emit_groups(SIG_STATE | SIG_MEDIA, 0);
                    self.refresh_system_controls();
                }
            }
            "closeControlCenter" => {
                stop_qt_timer(TIMER_CC_LEAVE);
                self.on_collapse_timeout();
            }
            "dismissNotification" => {
                stop_qt_timer(TIMER_COLLAPSE);
                let is_notif = {
                    let mut st = self.state.lock().unwrap();
                    st.collapse_timer_running = false;
                    st.mode == "notification"
                };
                if is_notif {
                    self.on_collapse_timeout();
                }
            }
            "setAppNotifRule" => self.set_app_notif_rule(&s0(), &s1(), &s2(), &s3()),
            "invokeCurrentNotificationAction" => self.invoke_current_notif_action(&s0()),
            "activateCurrentNotification" => self.activate_current_notif(),
            "invokeHistoryNotificationAction" => self.invoke_history_notif_action(i0() as i64, &s1()),
            "activateHistoryNotification" => self.activate_history_notif(i0() as i64),
            "removeNotification" => {
                let nid = i0() as i64;
                {
                    let mut st = self.state.lock().unwrap();
                    st.notif_history
                        .retain(|n| n.get("id").and_then(|x| x.as_i64()) != Some(nid));
                    save_notif_history(&st.notif_history);
                }
                self.emit_groups(SIG_NOTIF_HISTORY, 0);
            }
            "clearNotifications" => {
                {
                    let mut st = self.state.lock().unwrap();
                    st.notif_history.clear();
                    save_notif_history(&st.notif_history);
                }
                self.emit_groups(SIG_NOTIF_HISTORY, 0);
            }
            "submitSudoPassword" => self.submit_sudo_password(s0()),
            "cancelSudoPrompt" => self.cancel_sudo_prompt(),
            "calChangeMonth" => {
                let delta = i0();
                {
                    let mut st = self.state.lock().unwrap();
                    if delta == 0 {
                        let (y, m, _, _, _, _, _) = local_now_parts();
                        st.cal_year = y;
                        st.cal_month = m;
                        st.cal_selected_date = today_ymd_string();
                    } else {
                        let mut m = st.cal_month as i32 + delta;
                        let mut y = st.cal_year;
                        while m < 1 {
                            m += 12;
                            y -= 1;
                        }
                        while m > 12 {
                            m -= 12;
                            y += 1;
                        }
                        st.cal_year = y;
                        st.cal_month = m as u32;
                    }
                }
                self.emit_groups(SIG_CALENDAR, 0);
            }
            "calSelectDate" => {
                let ds = s0();
                if !ds.is_empty() {
                    {
                        let mut st = self.state.lock().unwrap();
                        let parts: Vec<&str> = ds.split('-').collect();
                        if parts.len() == 3 {
                            if let (Ok(y), Ok(m)) = (parts[0].parse::<i32>(), parts[1].parse::<u32>()) {
                                st.cal_year = y;
                                st.cal_month = m.clamp(1, 12);
                            }
                        }
                        st.cal_selected_date = ds;
                    }
                    self.emit_groups(SIG_CALENDAR, 0);
                }
            }
            "calAddEvent" => {
                let time_s = s0();
                let title = s1().trim().to_string();
                let remind_min = args.get(2).and_then(|v| v.as_i64()).unwrap_or(-1) as i32;
                if !title.is_empty() {
                    let clean_time = format_cal_time_input(&time_s);
                    let clean_remind = if clean_time.is_empty() { -1 } else { remind_min.clamp(-1, 1440) };
                    {
                        let mut st = self.state.lock().unwrap();
                        st.cal_seq += 1;
                        let ev = CalendarEvent {
                            id: st.cal_seq,
                            date: st.cal_selected_date.clone(),
                            time: clean_time,
                            title,
                            done: false,
                            remind_before_min: clean_remind,
                            reminded: false,
                        };
                        st.cal_events.push(ev);
                        save_cal_events(&st.cal_events);
                    }
                    self.emit_groups(SIG_CALENDAR, 0);
                }
            }
            "calToggleEventDone" => {
                let eid = i0() as i64;
                {
                    let mut st = self.state.lock().unwrap();
                    if let Some(ev) = st.cal_events.iter_mut().find(|e| e.id == eid) {
                        ev.done = !ev.done;
                        save_cal_events(&st.cal_events);
                    }
                }
                self.emit_groups(SIG_CALENDAR, 0);
            }
            "calRemoveEvent" => {
                let eid = i0() as i64;
                {
                    let mut st = self.state.lock().unwrap();
                    st.cal_events.retain(|e| e.id != eid);
                    save_cal_events(&st.cal_events);
                }
                self.emit_groups(SIG_CALENDAR, 0);
            }
            "setCalInputActive" => {
                self.state.lock().unwrap().cal_input_active = b0();
            }
            "setCcEditActive" => {
                let act = b0();
                if act {
                    stop_qt_timer(TIMER_CC_LEAVE);
                }
                self.state.lock().unwrap().cc_edit_active = act;
            }
            "beginCcEdit" => {
                stop_qt_timer(TIMER_CC_LEAVE);
                let mut st = self.state.lock().unwrap();
                if st.cc_edit_snapshot.is_none() {
                    st.cc_edit_snapshot = Some(EditSnapshot {
                        layout: st.cc_layout.clone(),
                        shortcuts: st.shortcuts_raw.clone(),
                        show_labels: st.cfg.show_shortcut_labels,
                        show_tile_labels: st.cfg.show_cc_tile_labels,
                    });
                }
                st.cc_edit_active = true;
            }
            "saveCcEdit" => {
                {
                    let mut st = self.state.lock().unwrap();
                    save_cc_layout(&st.cc_layout);
                    let _ = save_shortcuts_raw(&st.shortcuts_raw);
                    let _ = save_config(&st.cfg);
                    st.cc_edit_snapshot = None;
                    st.cc_edit_active = false;
                }
                self.emit_groups(SIG_CC_LAYOUT | SIG_SHORTCUTS | SIG_CONFIG | SIG_STATE, 0);
            }
            "cancelCcEdit" => {
                let restored = {
                    let mut st = self.state.lock().unwrap();
                    st.cc_edit_active = false;
                    if let Some(snap) = st.cc_edit_snapshot.take() {
                        st.cc_layout = snap.layout;
                        st.shortcuts_raw = snap.shortcuts;
                        st.cfg.show_shortcut_labels = snap.show_labels;
                        st.cfg.show_cc_tile_labels = snap.show_tile_labels;
                        st.rebuild_shortcuts_val();
                        true
                    } else {
                        false
                    }
                };
                if restored {
                    self.emit_groups(SIG_CC_LAYOUT | SIG_SHORTCUTS | SIG_CONFIG | SIG_STATE, 0);
                }
            }
            "moveCcTab" => {
                let (idx, delta) = (i0(), i1());
                let changed = {
                    let mut st = self.state.lock().unwrap();
                    let new_idx = idx + delta;
                    let len = st.cc_layout.tab_order.len() as i32;
                    if idx >= 0 && idx < len && new_idx >= 0 && new_idx < len {
                        st.cc_layout.tab_order.swap(idx as usize, new_idx as usize);
                        true
                    } else {
                        false
                    }
                };
                if changed {
                    self.emit_groups(SIG_CC_LAYOUT | SIG_STATE, 0);
                }
            }
            "setCcTileStyle" => {
                let (page, style) = (s0(), s1());
                if matches!(style.as_str(), "compact" | "normal" | "large") {
                    {
                        let mut st = self.state.lock().unwrap();
                        if page == "controls" {
                            st.cc_layout.controls_tile_style = style;
                        } else {
                            st.cc_layout.apps_tile_style = style;
                        }
                    }
                    self.emit_groups(SIG_CC_LAYOUT | SIG_STATE, 0);
                }
            }
            "setCcShortcutSize" => {
                let size = s0();
                if matches!(size.as_str(), "compact" | "normal" | "large") {
                    self.state.lock().unwrap().cc_layout.shortcut_size = size;
                    self.emit_groups(SIG_CC_LAYOUT | SIG_STATE, 0);
                }
            }
            "toggleShortcutLabels" => {
                {
                    let mut st = self.state.lock().unwrap();
                    st.cfg.show_shortcut_labels = !st.cfg.show_shortcut_labels;
                }
                self.emit_groups(SIG_CONFIG | SIG_STATE, 0);
            }
            "toggleCcTileLabels" => {
                {
                    let mut st = self.state.lock().unwrap();
                    st.cfg.show_cc_tile_labels = !st.cfg.show_cc_tile_labels;
                }
                self.emit_groups(SIG_CONFIG | SIG_STATE, 0);
            }
            "onOutsideWindowClicked" => {
                self.on_outside_window_clicked();
            }
            "toggleCcTileVisibility" => {
                let id = s0();
                {
                    let mut st = self.state.lock().unwrap();
                    let layout = &mut st.cc_layout;
                    if !layout.controls_tiles.contains(&id) && !layout.apps_tiles.contains(&id) { return; }
                    if let Some(idx) = layout.hidden_tiles.iter().position(|s| s == &id) {
                        layout.hidden_tiles.remove(idx);
                    } else { layout.hidden_tiles.push(id); }
                }
                self.emit_groups(SIG_CC_LAYOUT, 0);
            }
            "moveCcTile" => {
                let (page, idx, delta) = (s0(), i1(), i2());
                let changed = {
                    let mut st = self.state.lock().unwrap();
                    let arr = if page == "controls" {
                        &mut st.cc_layout.controls_tiles
                    } else {
                        &mut st.cc_layout.apps_tiles
                    };
                    let new_idx = idx + delta;
                    let len = arr.len() as i32;
                    if idx >= 0 && idx < len && new_idx >= 0 && new_idx < len {
                        arr.swap(idx as usize, new_idx as usize);
                        true
                    } else {
                        false
                    }
                };
                if changed {
                    self.emit_groups(SIG_CC_LAYOUT, 0);
                }
            }
            "moveCcSection" => {
                let (page, idx, delta) = (s0(), i1(), i2());
                let changed = {
                    let mut st = self.state.lock().unwrap();
                    let arr = if page == "controls" {
                        &mut st.cc_layout.controls_sections
                    } else {
                        &mut st.cc_layout.apps_sections
                    };
                    let new_idx = idx + delta;
                    let len = arr.len() as i32;
                    if idx >= 0 && idx < len && new_idx >= 0 && new_idx < len {
                        arr.swap(idx as usize, new_idx as usize);
                        true
                    } else {
                        false
                    }
                };
                if changed {
                    self.emit_groups(SIG_CC_LAYOUT, 0);
                }
            }
            "toggleCcSection" => {
                let (page, sec_id) = (s0(), s1());
                {
                    let mut st = self.state.lock().unwrap();
                    let arr = if page == "controls" {
                        &mut st.cc_layout.controls_hidden
                    } else {
                        &mut st.cc_layout.apps_hidden
                    };
                    if let Some(pos) = arr.iter().position(|x| x == &sec_id) {
                        arr.remove(pos);
                    } else {
                        arr.push(sec_id);
                    }
                }
                self.emit_groups(SIG_CC_LAYOUT | SIG_STATE, 0);
            }
            "toggleShortcutVisibility" => {
                {
                    let mut st = self.state.lock().unwrap();
                    let Some(shortcut) = st.shortcuts_raw.get_mut(i0() as usize) else { return };
                    shortcut.hidden = !shortcut.hidden;
                    st.rebuild_shortcuts_val();
                }
                self.emit_groups(SIG_SHORTCUTS, 0);
            }
            "moveAppShortcut" => {
                let (idx, delta) = (i0(), i1());
                let changed = {
                    let mut st = self.state.lock().unwrap();
                    let new_idx = idx + delta;
                    let len = st.shortcuts_raw.len() as i32;
                    if idx >= 0 && idx < len && new_idx >= 0 && new_idx < len {
                        st.shortcuts_raw.swap(idx as usize, new_idx as usize);
                        st.rebuild_shortcuts_val();
                        true
                    } else {
                        false
                    }
                };
                if changed {
                    self.emit_groups(SIG_SHORTCUTS, 0);
                }
            }
            "resetCcLayout" => {
                self.state.lock().unwrap().cc_layout = CcLayout::default();
                self.emit_groups(SIG_CC_LAYOUT | SIG_STATE, 0);
            }
            "openSubMenu" => {
                let menu = s0();
                stop_qt_timer(TIMER_CC_LEAVE);
                {
                    let mut st = self.state.lock().unwrap();
                    st.cc_sub_menu = menu.clone();
                    st.wifi_error = "";
                    st.wifi_password_ssid.clear();
                    st.hotspot_error = "";
                    st.hotspot_input_active = false;
                }
                self.emit_groups(SIG_STATE | SIG_WIFI_LIST | SIG_SYSTEM, 0);
                if menu == "wifi" {
                    self.scan_wifi(true);
                } else if menu == "bluetooth" {
                    self.scan_bluetooth(true);
                } else if menu == "audio" {
                    self.refresh_audio_devices();
                } else if menu == "display" {
                    self.refresh_displays();
                } else if menu == "hotspot" {
                    self.refresh_hotspot_config();
                } else if menu == "powerprofile" || menu == "airplane" {
                    self.refresh_system_controls();
                }
            }
            "closeSubMenu" => {
                {
                    let mut st = self.state.lock().unwrap();
                    st.cc_sub_menu.clear();
                    st.wifi_password_ssid.clear();
                    st.hotspot_input_active = false;
                    st.hotspot_error = "";
                }
                self.emit_groups(SIG_STATE | SIG_WIFI_LIST | SIG_SYSTEM, 0);
            }
            "toggleBtHideUnnamed" => {
                {
                    let mut st = self.state.lock().unwrap();
                    st.cfg.bt_hide_unnamed = !st.cfg.bt_hide_unnamed;
                    let _ = save_config(&st.cfg);
                }
                self.emit_groups(SIG_CONFIG | SIG_BT_LIST | SIG_STATE, 0);
            }
            "setWifiPasswordSsid" => {
                { let mut st = self.state.lock().unwrap(); st.wifi_password_ssid = s0(); st.wifi_error = ""; }
                self.emit_groups(SIG_WIFI_LIST | SIG_STATE, 0);
            }
            "scanWifi" => self.scan_wifi(b0()),
            "clickWifiNetwork" => self.click_wifi_network(&s0(), b1(), b2()),
            "connectWifi" => self.connect_wifi(&s0(), args.get(1).cloned()),
            "scanBluetooth" => self.scan_bluetooth(b0()),
            "toggleBtDevice" => self.toggle_bt_device(&s0(), b1()),
            "refreshAudioDevices" => self.refresh_audio_devices(),
            "setDefaultAudioOutput" => self.set_default_audio_output(&s0()),
            "setDefaultAudioInput" => self.set_default_audio_input(&s0()),
            "setMicVolume" => self.set_mic_volume(i0()),
            "toggleMicMute" => self.toggle_mic_mute(),
            "refreshDisplays" => self.refresh_displays(),
            "applyDisplayConfig" => {
                self.apply_display_config(&s0(), &s1(), &s2(), d3(), &s4(), &s5());
            }
            "setDisplayOption" => {
                let (name, option) = (s0(), s1());
                self.preview_display_change(move || {
                    let outputs = crate::display::collect_displays_json();
                    crate::display::output_change(&outputs, &name, &option)
                });
            }
            "confirmDisplayChange" => self.confirm_display_change(),
            "revertDisplayChange" => self.revert_display_change(),
            "toggleCaffeine" => self.toggle_caffeine(),
            "setCaffeineTimer" => self.set_caffeine_timer(i0()),
            "cyclePowerProfile" => self.cycle_power_profile(),
            "setPowerProfile" => self.set_power_profile(&s0()),
            "setDndTimer" => self.set_dnd_timer(i0()),
            "setDndGlowEffect" => self.set_dnd_glow_effect(&s0()),
            "previewDndGlow" => self.preview_dnd_glow(),
            "startHotspotWithConfig" => self.start_hotspot_with_config(&s0(), &s1()),
            "stopHotspot" => self.stop_hotspot(),
            "setHotspotInputActive" => {
                self.state.lock().unwrap().hotspot_input_active = b0();
            }
            "openGuiSettings" => {
                let settings_bin = bin_dir().join("dynais-settings");
                spawn_isolated_argv(&[settings_bin.to_string_lossy().into_owned()]);
                stop_qt_timer(TIMER_CC_LEAVE);
                self.on_collapse_timeout();
            }
            "launchShortcut" => {
                let cmd = s0();
                if !cmd.is_empty() {
                    launch_command_detached(&cmd);
                    stop_qt_timer(TIMER_CC_LEAVE);
                    self.on_collapse_timeout();
                }
            }
            "powerAction" => self.power_action(&s0()),
            "scrollVolume" => {
                let delta = i0();
                let step = if delta > 0 { 5 } else { -5 };
                let (new_vol, muted, in_cc) = {
                    let st = self.state.lock().unwrap();
                    (
                        (st.vol_pct + step).clamp(0, 100),
                        st.vol_muted,
                        st.mode == "control_center",
                    )
                };
                self.set_system_volume(new_vol);
                if !in_cc {
                    self.show_vol_osd(new_vol, muted, true);
                }
            }
            "setSystemVolume" => self.set_system_volume(i0()),
            "toggleMute" => self.toggle_mute(),
            "setSystemBrightness" => self.set_system_brightness(i0()),
            "setOsdSliderValue" => self.set_osd_slider_value(i0()),
            "toggleWired" => {
                let eng = Arc::clone(self);
                thread::spawn(move || { crate::network::toggle_wired(); eng.refresh_system_controls(); });
            }
            "toggleWifi" => self.toggle_wifi(),
            "toggleBluetooth" => self.toggle_bluetooth(),
            "toggleDarkTheme" => self.toggle_dark_theme(),
            "toggleHotspot" => self.toggle_hotspot(),
            "toggleNightLight" => self.toggle_nightlight(),
            "toggleAirplaneMode" => self.toggle_airplane(),
            "toggleDnd" => self.toggle_dnd(),
            "setTaskManagerActive" => self.set_task_manager_active(b0()),
            "setTaskSort" => {
                let k = s0();
                if matches!(k.as_str(), "cpu" | "mem" | "disk" | "net") {
                    let changed = {
                        let mut st = self.state.lock().unwrap();
                        if st.task_sort != k {
                            st.task_sort = k;
                            true
                        } else {
                            false
                        }
                    };
                    if changed {
                        self.emit_groups(SIG_TASK_LIST, 0);
                        self.poll_task_manager_async();
                    }
                }
            }
            "refreshTaskManager" => self.poll_task_manager_async(),
            "taskAction" => {
                let (pids_csv, act) = (s0(), s1());
                let sig = match act.as_str() {
                    "term" => Some(libc::SIGTERM),
                    "kill" => Some(libc::SIGKILL),
                    "pause" => Some(libc::SIGSTOP),
                    "resume" => Some(libc::SIGCONT),
                    _ => None,
                };
                if let Some(s) = sig {
                    for p in pids_csv.split(',') {
                        if let Ok(pid) = p.trim().parse::<i32>() {
                            if pid > 1 {
                                unsafe {
                                    libc::kill(pid, s);
                                }
                            }
                        }
                    }
                    arm_qt_timer(TIMER_TM_DEBOUNCE, 250, true);
                } else if act == "settings" {
                    let settings_bin = bin_dir().join("dynais-settings");
                    spawn_isolated_argv(&[settings_bin.to_string_lossy().into_owned()]);
                }
            }
            "mediaPlayPause" => self.send_mpris_method("PlayPause"),
            "mediaNext" => self.send_mpris_method("Next"),
            "mediaPrev" => self.send_mpris_method("Previous"),
            "seekMediaRatio" => self.seek_media_ratio(d0()),
            _ => {}
        }
    }

    pub fn reload_config_from_disk(self: &Arc<Self>) {
        let new_cfg = load_config();
        let new_sc = load_shortcuts_raw();
        let mut mask = SIG_CONFIG | SIG_SHORTCUTS | SIG_SYSTEM | SIG_BT_LIST | SIG_STATE;
        let kwin_needs_reload = {
            let mut st = self.state.lock().unwrap();
            let prev_sup = st.cfg.desktop_type_search && st.cfg.suppress_de_search;
            let next_sup = new_cfg.desktop_type_search && new_cfg.suppress_de_search;
            let was_fs_hidden = st.is_effectively_fs_hidden();
            if st.cfg.language != new_cfg.language {
                st.tr = shared_translations(&new_cfg.language);
                mask |= SIG_LANGUAGE | SIG_CALENDAR;
            }
            st.cfg = new_cfg;
            let fs_hidden = st.is_effectively_fs_hidden();
            if fs_hidden != was_fs_hidden {
                st.cursor_peek = false;
                if !st.compositor_cursor_active() {
                    st.cursor_zone_since = None;
                }
                st.update_fullscreen_cursor_timer();
            }
            st.shortcuts_raw = new_sc;
            st.rebuild_shortcuts_val();
            if st.mode == "idle" || st.mode == "hidden" {
                let target = st.resting_mode();
                if st.mode != target {
                    st.mode = target;
                    mask |= SIG_STATE;
                }
            }
            st.kwin_cursor_active && prev_sup != next_sup
        };
        if kwin_needs_reload {
            self.reload_kwin_watcher();
        }
        self.sync_krunner_takeover();
        self.refresh_clock_font_async();
        self.sync_global_hotkeys();
        self.emit_groups(mask, 0);
    }

fn qt_shortcut_to_gtk(sc: &str) -> Option<String> {
    let trimmed = sc.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut mods = String::new();
    let mut key = String::new();
    for part in trimmed.split('+').map(|p| p.trim()).filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods.push_str("<Ctrl>"),
            "alt" => mods.push_str("<Alt>"),
            "shift" => mods.push_str("<Shift>"),
            "meta" | "super" | "win" => mods.push_str("<Super>"),
            "space" => key = "space".to_string(),
            "return" | "enter" => key = "Return".to_string(),
            "esc" | "escape" => key = "Escape".to_string(),
            "tab" => key = "Tab".to_string(),
            "backspace" => key = "BackSpace".to_string(),
            "del" | "delete" => key = "Delete".to_string(),
            "up" | "down" | "left" | "right" => {
                let mut c = part.chars();
                if let Some(f) = c.next() {
                    key = format!("{}{}", f.to_ascii_uppercase(), c.as_str().to_ascii_lowercase());
                }
            }
            other if other.len() == 1 => {
                key = other.to_string();
            }
            _ => {
                key = part.to_string();
            }
        }
    }
    if key.is_empty() {
        None
    } else {
        Some(format!("{mods}{key}"))
    }
}

fn sync_gnome_custom_keybindings(items: &[(&str, String, String, &str)]) {
    let Some(gs) = which_bin("gsettings") else {
        return;
    };
    let ctl_bin = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("dynais-ctl")))
        .filter(|p| p.is_file())
        .or_else(|| which_bin("dynais-ctl"))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "dynais-ctl".to_string());

    let mut preserved: Vec<String> = Vec::new();
    if let Ok(out) = Command::new(&gs)
        .args(["get", "org.gnome.settings-daemon.plugins.media-keys", "custom-keybindings"])
        .output()
    {
        let raw = String::from_utf8_lossy(&out.stdout);
        for seg in raw.split('\'') {
            if seg.starts_with('/') && !seg.contains("/dynais-") {
                preserved.push(seg.to_string());
            }
        }
    }

    let base_prefix = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/dynais-";
    let mut active_paths: Vec<String> = preserved;
    for (id, label, shortcut, ctl_args) in items {
        let binding = match Self::qt_shortcut_to_gtk(shortcut) {
            Some(b) => b,
            None => continue,
        };
        let path = format!("{base_prefix}{id}/");
        let schema_path = format!("org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:{path}");
        let name = format!("DynaIS: {label}");
        let cmd = format!("{ctl_bin} {ctl_args}");
        let _ = Command::new(&gs)
            .args(["set", &schema_path, "name", &name])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = Command::new(&gs)
            .args(["set", &schema_path, "command", &cmd])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = Command::new(&gs)
            .args(["set", &schema_path, "binding", &binding])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        active_paths.push(path);
    }

    let list_val = if active_paths.is_empty() {
        "@as []".to_string()
    } else {
        let quoted: Vec<String> = active_paths.iter().map(|p| format!("'{p}'")).collect();
        format!("[{}]", quoted.join(", "))
    };
    let _ = Command::new(&gs)
        .args([
            "set",
            "org.gnome.settings-daemon.plugins.media-keys",
            "custom-keybindings",
            &list_val,
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

    pub fn sync_global_hotkeys(&self) {
        let (items, is_gnome) = {
            let st = self.state.lock().unwrap();
            let tr_or = |k: &str, def: &str| st.tr.get(k).cloned().unwrap_or_else(|| def.into());
            let items = vec![
                ("open_search", tr_or("hk_search", "Arama Kısmını Aç"), st.cfg.hotkey_search.clone(), "search"),
                ("open_controls", tr_or("hk_controls", "Kontrol Merkezi"), st.cfg.hotkey_controls.clone(), "open controls"),
                ("open_calendar", tr_or("hk_calendar", "Takvim & Planlar"), st.cfg.hotkey_calendar.clone(), "open calendar"),
                ("open_tasks", tr_or("hk_tasks", "Görev Yöneticisi"), st.cfg.hotkey_tasks.clone(), "open tasks"),
                ("open_apps", tr_or("hk_apps", "Uygulamalar & Ek Kontroller"), st.cfg.hotkey_apps.clone(), "open apps"),
                ("open_notifications", tr_or("hk_notifications", "Bildirimler"), st.cfg.hotkey_notifications.clone(), "open notifications"),
            ];
            (items, self.current_desktop.contains("gnome"))
        };

        if is_gnome {
            thread::spawn(move || {
                Self::sync_gnome_custom_keybindings(&items);
            });
            return;
        }

        let payload: Vec<Value> = items
            .into_iter()
            .map(|(id, label, shortcut, _)| json!({"id": id, "label": label, "shortcut": shortcut}))
            .collect();
        if let Ok(s) = serde_json::to_string(&payload) {
            if let Ok(cs) = CString::new(s) {
                unsafe {
                    qt_sync_kglobalaccel_shortcuts(cs.as_ptr());
                }
            }
        }
    }

    fn set_desktop_focused(&self, focused: bool) {
        let (changed, should_close_search) = {
            let mut st = self.state.lock().unwrap();
            let ch = st.desktop_focused != focused;
            st.desktop_focused = focused;
            let close_s = !focused && st.search_forced;
            (ch, close_s)
        };
        if should_close_search {
            self.clear_search();
        } else if changed {
            self.emit_groups(SIG_STATE, 0);
        }
    }

    fn on_desktop_search_typed(&self, term: &str) {
        let enabled = self.state.lock().unwrap().cfg.desktop_type_search;
        if !enabled {
            return;
        }
        if term.is_empty() {
            self.open_search_popup("");
            return;
        }
        stop_qt_timer(TIMER_COLLAPSE);
        stop_qt_timer(TIMER_CC_LEAVE);
        let next_q = {
            let mut st = self.state.lock().unwrap();
            st.collapse_timer_running = false;
            if st.mode == "control_center" || st.mode == "hidden" {
                st.cc_sub_menu.clear();
                st.wifi_password_ssid.clear();
                st.mode = st.resting_mode();
            }
            let combined = if st.search_forced && !st.search_query.is_empty() {
                format!("{}{}", st.search_query, term)
            } else {
                term.to_string()
            };
            st.search_forced = true;
            combined
        };
        self.update_search_query(Some(&next_q));
    }

    pub fn open_search_popup(&self, initial_query: &str) {
        stop_qt_timer(TIMER_COLLAPSE);
        stop_qt_timer(TIMER_CC_LEAVE);
        self.suppress_builtin_de_search();
        let toggle_off = {
            let st = self.state.lock().unwrap();
            initial_query.is_empty() && st.search_forced && st.mode != "control_center"
        };
        if toggle_off {
            self.clear_search();
            return;
        }
        {
            let mut st = self.state.lock().unwrap();
            st.collapse_timer_running = false;
            if st.mode == "control_center" || st.mode == "hidden" {
                st.cc_sub_menu.clear();
                st.wifi_password_ssid.clear();
                st.mode = st.resting_mode();
            }
            st.search_forced = true;
        }
        self.update_search_query((!initial_query.is_empty()).then_some(initial_query));
    }

    fn open_cc_tab(self: &Arc<Self>, tab_id: &str) {
        let valid_tab = match tab_id {
            "controls" | "calendar" | "tasks" | "apps" | "notifications" => tab_id,
            _ => "controls",
        };
        stop_qt_timer(TIMER_COLLAPSE);
        stop_qt_timer(TIMER_CC_LEAVE);
        let need_x11_poll = {
            let mut st = self.state.lock().unwrap();
            st.collapse_timer_running = false;
            st.search_forced = false;
            st.search_query.clear();
            st.search_results.clear();
            st.cc_sub_menu.clear();
            st.wifi_password_ssid.clear();
            st.mode = "control_center".to_string();
            st.update_secondary_bubble_info();
            st.cc_opened_ts = Instant::now();
            st.prev_outside_btn_mask = 0x700;
            st.requested_cc_tab = valid_tab.to_string();
            st.cfg.cc_close_on_outside_click
                && !st.kwin_cursor_active
                && !st.use_layer_shell
        };
        if need_x11_poll {
            arm_qt_timer(TIMER_X11_OUTSIDE, 60, false);
        }
        self.emit_groups(SIG_STATE | SIG_MEDIA | SIG_SEARCH | SIG_OPEN_TAB, 0);
        self.refresh_system_controls();
    }

    fn on_global_hotkey(self: &Arc<Self>, action_id: &str) {
        match action_id {
            "open_search" => self.open_search_popup(""),
            "open_controls" => self.open_cc_tab("controls"),
            "open_calendar" => self.open_cc_tab("calendar"),
            "open_tasks" => self.open_cc_tab("tasks"),
            "open_apps" => self.open_cc_tab("apps"),
            "open_notifications" => self.open_cc_tab("notifications"),
            _ => {}
        }
    }

    pub fn refresh_clock_font_async(self: &Arc<Self>) {
        let fid = self.state.lock().unwrap().cfg.clock_font.trim().to_string();
        if fid.is_empty() || fid == "original" {
            let changed = {
                let mut st = self.state.lock().unwrap();
                if !st.clock_font_url.is_empty() || !st.clock_font_family.is_empty() {
                    st.clock_font_url.clear();
                    st.clock_font_family.clear();
                    true
                } else {
                    false
                }
            };
            if changed {
                self.emit_groups(SIG_CONFIG, 0);
            }
            return;
        }
        let (url_fast, fam_fast) = ensure_clock_font_cached(&fid, false);
        if !url_fast.is_empty() {
            let changed = {
                let mut st = self.state.lock().unwrap();
                if st.clock_font_url != url_fast || st.clock_font_family != fam_fast {
                    st.clock_font_url = url_fast;
                    st.clock_font_family = fam_fast;
                    true
                } else {
                    false
                }
            };
            if changed {
                self.emit_groups(SIG_CONFIG, 0);
            }
            return;
        }
        let eng = Arc::clone(self);
        thread::spawn(move || {
            let (u, f) = ensure_clock_font_cached(&fid, true);
            {
                let mut st = eng.state.lock().unwrap();
                st.clock_font_url = u;
                st.clock_font_family = f;
            }
            eng.emit_groups(SIG_CONFIG, 0);
        });
    }

    pub fn on_collapse_timeout(&self) {
        stop_qt_timer(TIMER_COLLAPSE);
        stop_qt_timer(TIMER_X11_OUTSIDE);
        let mut mask = 0u32;
        {
            let mut st = self.state.lock().unwrap();
            st.collapse_timer_running = false;
            st.outside_probe = None;
            st.cc_sub_menu.clear();
            st.wifi_password_ssid.clear();
            if st.cc_edit_snapshot.is_some() || st.cc_edit_active {
                if let Some(snap) = st.cc_edit_snapshot.take() {
                    st.cc_layout = snap.layout;
                    st.shortcuts_raw = snap.shortcuts;
                    st.cfg.show_shortcut_labels = snap.show_labels;
                    st.cfg.show_cc_tile_labels = snap.show_tile_labels;
                    st.rebuild_shortcuts_val();
                    mask |= SIG_CC_LAYOUT | SIG_SHORTCUTS | SIG_CONFIG;
                }
                st.cc_edit_active = false;
            }
            st.expanded_show_clock = false;
            if !st.search_query.is_empty() || !st.search_results.is_empty() {
                st.search_query.clear();
                st.search_results.clear();
                st.search_forced = false;
                mask |= SIG_SEARCH;
            }
            let prev_mode = st.mode.clone();
            let target = st.resting_mode();
            if st.mode != target {
                st.mode = target;
                if matches!(prev_mode.as_str(), "notification" | "media_expanded" | "control_center" | "slider") {
                    st.update_secondary_bubble_info();
                    mask |= SIG_MEDIA;
                }
                mask |= SIG_STATE;
            } else {
                mask |= SIG_STATE;
            }
        }
        self.emit_groups(mask, 0);
    }

    // --- Search ---
    fn update_search_query(&self, query: Option<&str>) {
        let mut st = self.state.lock().unwrap();
        let mut mask = SIG_SEARCH | SIG_STATE;
        if st.mode == "notification" && (st.search_forced || query.is_some_and(|q| !q.is_empty())) {
            stop_qt_timer(TIMER_COLLAPSE);
            st.collapse_timer_running = false;
            st.mode = st.resting_mode();
            st.update_secondary_bubble_info();
            mask |= SIG_MEDIA;
        }
        let Some(q) = query.filter(|q| *q != st.search_query) else {
            // Opening an empty search can change focus and mode without changing the query.
            let patch = st.build_patch(mask);
            drop(st);
            push_patch_to_qt(mask, 0, &patch);
            return;
        };
        st.search_query = q.to_string();
        let q_clean = q.trim().to_string();
        let q_low = q_clean.to_lowercase();

        if q_clean.is_empty() {
            st.search_results.clear();
            let patch = st.build_patch(mask);
            drop(st);
            push_patch_to_qt(mask, 0, &patch);
            return;
        }

        st.desktop_apps = shared_desktop_apps();

        let mut results: Vec<Value> = Vec::new();
        if let Some(val) = safe_eval_math(&q_clean) {
            let val_str = format_math_value(val);
            let sub = st
                .tr
                .get("calc_sub")
                .cloned()
                .unwrap_or_else(|| "Hesaplama Sonucu • Kopyalamak için tıkla".into());
            results.push(json!({
                "name": format!("= {}", val_str),
                "sub": sub,
                "iconUrl": "",
                "sysIcon": "search",
                "cmd": format!("__copy__:{}", val_str),
                "actions": [],
            }));
        }

        let mut scored: Vec<(i32, &DesktopApp)> = Vec::new();
        for app in st.desktop_apps.iter() {
            let n_low = &app.name_low;
            let score = if n_low == &q_low {
                120
            } else if n_low.starts_with(&q_low) {
                100
            } else if n_low.contains(&format!(" {}", q_low)) {
                85
            } else if n_low.contains(&q_low) {
                70
            } else if app.cmd_low.contains(&q_low) {
                55
            } else if app.keywords.contains(&q_low) || app.generic_low.contains(&q_low) {
                40
            } else {
                0
            };
            if score > 0 {
                scored.push((score, app));
            }
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name_low.cmp(&b.1.name_low)));

        for (_, app) in scored.into_iter().take(5) {
            if results.len() >= 5 {
                break;
            }
            let icon_url = resolve_icon_to_url(&app.icon, &app.cmd, &app.name);
            let actions = &app.actions;
            results.push(json!({
                "name": app.name,
                "sub": if app.generic.is_empty() { &app.cmd } else { &app.generic },
                "iconUrl": icon_url,
                "sysIcon": "search",
                "cmd": app.cmd,
                "actions": actions,
            }));
        }

        if results.len() < 5 {
            let explicit_cmd = q_clean
                .strip_prefix('>')
                .or_else(|| q_clean.strip_prefix('$'))
                .map(|s| s.trim());
            let run_cand = explicit_cmd.unwrap_or(&q_clean);
            let first_tok = run_cand
                .split_whitespace()
                .find(|t| !(t.contains('=') && !t.starts_with('/') && !t.starts_with('.')))
                .unwrap_or("");
            let is_path_exec = first_tok.starts_with('/')
                || first_tok.starts_with("./")
                || first_tok.starts_with("~/");
            let is_valid_cmd = explicit_cmd.is_some()
                || is_path_exec
                || (!first_tok.is_empty() && which_bin(first_tok).is_some())
                || is_interactive_cli_cmd(run_cand);

            if is_valid_cmd && !run_cand.is_empty() {
                let run_lbl = st.tr.get("run_cmd").cloned().unwrap_or_else(|| "Komut Çalıştır".into());
                let run_sub = st.tr.get("run_cmd_sub").cloned().unwrap_or_else(|| "Terminal / Sistem Komutu".into());
                let item = json!({
                    "name": format!("{}: {}", run_lbl, run_cand),
                    "sub": run_sub,
                    "iconUrl": resolve_icon_to_url("utilities-terminal", first_tok, "Terminal"),
                    "sysIcon": "search",
                    "cmd": format!("__run__:{}", run_cand),
                    "actions": [],
                });
                if explicit_cmd.is_some() {
                    results.insert(0, item);
                } else {
                    results.push(item);
                }
            } else {
                let encoded: String = q_clean
                    .bytes()
                    .map(|b| {
                        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                            (b as char).to_string()
                        } else if b == b' ' {
                            "+".to_string()
                        } else {
                            format!("%{:02X}", b)
                        }
                    })
                    .collect();
                let url = format!("https://www.google.com/search?q={}", encoded);
                let web_lbl = st.tr.get("web_search").cloned().unwrap_or_else(|| "Web'de Ara".into());
                let web_sub = st.tr.get("web_search_sub").cloned().unwrap_or_else(|| "Varsayılan Tarayıcıda Aç".into());
                results.push(json!({
                    "name": format!("{}: {}", web_lbl, q_clean),
                    "sub": web_sub,
                    "iconUrl": resolve_icon_to_url("web-browser", "xdg-open", "Browser"),
                    "sysIcon": "search",
                    "cmd": format!("__url__:{}", url),
                    "actions": [],
                }));
            }
        }

        results.truncate(5);
        st.search_results = results;
        let patch = st.build_patch(mask);
        drop(st);
        push_patch_to_qt(mask, 0, &patch);
    }

    fn clear_search(&self) {
        let changed = {
            let mut st = self.state.lock().unwrap();
            if !st.search_query.is_empty() || !st.search_results.is_empty() || st.search_forced {
                st.search_query.clear();
                st.search_results.clear();
                st.search_forced = false;
                true
            } else {
                false
            }
        };
        if changed {
            self.emit_groups(SIG_SEARCH | SIG_STATE, 0);
        }
    }

    fn execute_search_result(&self, cmd: &str) {
        self.clear_search();
        if cmd.is_empty() {
            return;
        }
        if let Some(txt) = cmd.strip_prefix("__copy__:") {
            if let Ok(cs) = CString::new(txt) {
                unsafe {
                    qt_set_clipboard_text(cs.as_ptr());
                }
            }
            return;
        }
        if let Some(url) = cmd.strip_prefix("__url__:") {
            if url.starts_with("https://") || url.starts_with("http://") {
                spawn_isolated_argv(&["xdg-open".to_string(), url.to_string()]);
                stop_qt_timer(TIMER_CC_LEAVE);
                self.on_collapse_timeout();
            }
            return;
        }
        if let Some(run_cmd) = cmd.strip_prefix("__run__:") {
            let clean = run_cmd.trim();
            if !clean.is_empty() {
                if is_interactive_cli_cmd(clean) {
                    launch_in_terminal(clean);
                } else {
                    launch_command_detached(clean);
                }
                stop_qt_timer(TIMER_CC_LEAVE);
                self.on_collapse_timeout();
            }
            return;
        }
        launch_command_detached(cmd);
        stop_qt_timer(TIMER_CC_LEAVE);
        self.on_collapse_timeout();
    }

    // --- Multi-Task Dynamic Island Cycling & Selection ---
    fn cycle_task(self: &Arc<Self>, delta: i32) {
        let mut art_job: Option<MediaArtRequest> = None;
        let switched = {
            let mut st = self.state.lock().unwrap();
            if st.progress_tasks.is_empty() && (!st.has_media || st.all_players.len() <= 1) {
                return;
            }
            st.update_secondary_bubble_info();
            if st.task_queue.len() <= 1 {
                return;
            }
            let mut q = if st.mode == "media_expanded" {
                let cur_front = if st.front_progress().is_some() {
                    st.primary_task_key.clone()
                } else if st.expanded_show_clock {
                    "clock".to_string()
                } else if !st.selected_service.is_empty() {
                    st.selected_service.clone()
                } else if !st.active_service.is_empty() {
                    st.active_service.clone()
                } else {
                    st.primary_task_key.clone()
                };
                let mut tmp: Vec<String> = st.task_queue.iter().filter(|&k| k != &cur_front).cloned().collect();
                tmp.insert(0, cur_front);
                tmp
            } else {
                st.task_queue.clone()
            };
            if q.len() <= 1 {
                return;
            }
            if delta < 0 {
                let first = q.remove(0);
                q.push(first);
            } else if let Some(last) = q.pop() {
                q.insert(0, last);
            }
            let nxt = q[0].clone();
            st.task_queue = q;
            st.primary_task_key = nxt.clone();

            if st.front_progress().is_some() {
                st.expanded_show_clock = false;
            } else if nxt == "clock" {
                st.expanded_show_clock = st.mode == "media_expanded";
            } else {
                st.expanded_show_clock = false;
                st.selected_service = nxt.clone();
                if let Some(pos) = st.all_players.iter().position(|p| p.service == nxt) {
                    st.primary_player_idx = pos;
                }
                art_job = st.apply_selected_player_inner();
            }

            if st.mode == "notification" {
                stop_qt_timer(TIMER_COLLAPSE);
                st.collapse_timer_running = false;
                st.mode = "media_compact".to_string();
            } else if st.mode == "media_expanded" && st.collapse_timer_running {
                arm_qt_timer(TIMER_COLLAPSE, st.cfg.media_collapse_ms, true);
            }
            st.update_secondary_bubble_info();
            true
        };
        if switched {
            let anim_dir = if delta < 0 { 1 } else { -1 };
            self.emit_groups(SIG_MEDIA | SIG_STATE | SIG_TASK_SWITCHED, anim_dir);
            if let Some(request) = art_job {
                self.resolve_art_and_colors_async(request);
            }
        }
    }

    fn select_task(self: &Arc<Self>, key: &str) {
        let mut art_job: Option<MediaArtRequest> = None;
        let switched = {
            let mut st = self.state.lock().unwrap();
            if st.progress_tasks.is_empty() && (!st.has_media || st.all_players.len() <= 1) {
                return;
            }
            if key != "clock" && !st.all_players.iter().any(|p| p.service == key) && !st.progress_tasks.iter().any(|t| t.key == key) {
                return;
            }
            let old_primary = if st.mode == "media_expanded" && st.expanded_show_clock {
                "clock".to_string()
            } else {
                st.primary_task_key.clone()
            };
            if key == old_primary {
                return;
            }
            st.task_queue.retain(|x| x != key);
            st.task_queue.insert(0, key.to_string());
            if !old_primary.is_empty() && old_primary != key {
                st.task_queue.retain(|x| x != &old_primary);
                st.task_queue.push(old_primary);
            }

            if st.progress_tasks.iter().any(|t| t.key == key) {
                st.primary_task_key = key.to_string();
                st.expanded_show_clock = false;
            } else if key == "clock" {
                st.primary_task_key = "clock".to_string();
                st.expanded_show_clock = st.mode == "media_expanded";
            } else {
                st.expanded_show_clock = false;
                st.primary_task_key = key.to_string();
                st.selected_service = key.to_string();
                if let Some(pos) = st.all_players.iter().position(|p| p.service == key) {
                    st.primary_player_idx = pos;
                }
                art_job = st.apply_selected_player_inner();
            }
            if st.mode == "notification" {
                stop_qt_timer(TIMER_COLLAPSE);
                st.collapse_timer_running = false;
                st.mode = "media_compact".to_string();
            }
            st.update_secondary_bubble_info();
            true
        };
        if switched {
            self.emit_groups(SIG_MEDIA | SIG_STATE | SIG_TASK_SWITCHED, 1);
            if let Some(request) = art_job {
                self.resolve_art_and_colors_async(request);
            }
        }
    }

    pub fn set_progress(&self, tasks: Vec<crate::progress::Task>) {
        {
            let mut st = self.state.lock().unwrap();
            if st.progress_tasks == tasks {
                return;
            }
            let was_empty = st.progress_tasks.is_empty();
            let front_removed = st.front_progress().is_some()
                && !tasks.iter().any(|t| t.key == st.primary_task_key);
            if let Some(task) = tasks.iter().find(|t| t.key == "progress:preview" && !st.progress_tasks.iter().any(|old| old.key == t.key))
                .or_else(|| tasks.first().filter(|_| (was_empty && st.mode == "hidden") || front_removed)) {
                st.primary_task_key = task.key.clone();
                st.expanded_show_clock = false;
            }
            st.progress_tasks = tasks;
            if matches!(st.mode.as_str(), "idle" | "hidden" | "media_compact")
                || (front_removed && st.mode == "media_expanded" && !st.has_media && st.progress_tasks.is_empty()) {
                st.mode = st.resting_mode();
            }
            st.update_secondary_bubble_info();
        }
        self.emit_groups(SIG_STATE | SIG_MEDIA, 0);
    }

    fn set_hovered(&self, hovered: bool) {
        let mut mask = 0u32;
        {
            let mut st = self.state.lock().unwrap();
            if st.mode == "control_center" {
                if hovered {
                    stop_qt_timer(TIMER_CC_LEAVE);
                } else if st.wifi_password_ssid.is_empty() {
                    arm_qt_timer(TIMER_CC_LEAVE, 1100, true);
                }
                return;
            }
            if !st.cfg.hover_expand {
                return;
            }
            if hovered {
                if (st.has_media || !st.progress_tasks.is_empty())
                    && (st.mode == "idle" || st.mode == "media_compact" || st.mode == "media_expanded")
                {
                    stop_qt_timer(TIMER_COLLAPSE);
                    st.collapse_timer_running = false;
                    if st.mode != "media_expanded" {
                        st.expanded_show_clock = !st.progress_tasks.is_empty() && st.primary_task_key == "clock";
                        st.mode = "media_expanded".to_string();
                        st.update_secondary_bubble_info();
                        mask |= SIG_MEDIA;
                    }
                    mask |= SIG_STATE;
                }
            } else if st.mode == "media_expanded" {
                st.collapse_timer_running = true;
                arm_qt_timer(TIMER_COLLAPSE, 350, true);
            } else if (st.mode == "slider" || st.mode == "notification") && !st.collapse_timer_running {
                st.collapse_timer_running = true;
                arm_qt_timer(TIMER_COLLAPSE, 500, true);
            }
        }
        if mask != 0 {
            self.emit_groups(mask, 0);
        }
    }

    // --- Fullscreen, Browser Fullscreen & Hidden-Cursor Game Protection ---
    pub fn is_fullscreen_cursor_hidden(&self) -> bool {
        let st = self.state.lock().unwrap();
        st.needs_fullscreen_cursor() && !st.fs_cursor_visible
    }

    pub fn set_fullscreen_info(&self, is_fs: bool, win_class: &str) {
        self.update_fullscreen_window(is_fs, win_class, "", 0, None);
    }

    fn update_fullscreen_window(
        &self,
        is_fs: bool,
        win_class: &str,
        window: &str,
        pid: u32,
        in_zone: Option<bool>,
    ) {
        self.apply_fullscreen_window(self.state.lock().unwrap(), is_fs, win_class, window, pid, in_zone);
    }

    fn apply_fullscreen_window(
        &self,
        mut st: std::sync::MutexGuard<'_, DynaisState>,
        is_fs: bool,
        win_class: &str,
        window: &str,
        pid: u32,
        in_zone: Option<bool>,
    ) {
        let is_browser = is_fs && is_browser_window_class(win_class);
        let gamescope_pid =
            (is_fs && win_class.to_ascii_lowercase().contains("gamescope")).then_some(pid);
        let changed = st.fullscreen_active != is_fs
            || st.fullscreen_is_browser != is_browser
            || st.fullscreen_window != window
            || st.gamescope_pid != gamescope_pid;
        if changed {
            st.fullscreen_active = is_fs;
            st.fullscreen_is_browser = is_browser;
            st.fullscreen_window = window.to_string();
            st.gamescope_pid = gamescope_pid;
            st.gamescope_cursor_grabbed = false;
            st.gamescope_input_target = None;
            st.gamescope_pointer_captured = false;
            st.fullscreen_cursor_probe = None;
            st.cursor_zone_since = None;
            st.cursor_peek = false;
            // In Gamescope, wait for positive confirmation before accepting pointer input.
            st.fs_cursor_visible = gamescope_pid.is_none();
            st.update_fullscreen_cursor_timer();
        }
        let collapse = changed && st.is_effectively_fs_hidden() && st.mode == "control_center";
        drop(st);
        if let Some(in_zone) = in_zone {
            self.set_cursor_peek(in_zone);
        }
        if collapse {
            self.on_collapse_timeout();
        }
        if changed {
            self.emit_groups(SIG_STATE | SIG_FS_CURSOR, 0);
        }
    }

    pub fn set_cursor_peek(&self, in_zone: bool) {
        let clear_peek = {
            let mut st = self.state.lock().unwrap();
            let in_zone = in_zone && st.fullscreen_active;
            if !st.compositor_cursor_active()
                || st.gamescope_cursor_grabbed
                || in_zone == st.cursor_zone_since.is_some()
            {
                return;
            }
            st.cursor_zone_since = in_zone.then(Instant::now);
            st.update_fullscreen_cursor_timer();
            !in_zone && std::mem::take(&mut st.cursor_peek)
        };
        if clear_peek {
            self.emit_groups(SIG_STATE, 0);
            self.set_hovered(false);
        }
    }

    fn poll_fs_cursor(&self) {
        let change = {
            let mut st = self.state.lock().unwrap();
            if !st.needs_fullscreen_cursor() {
                st.update_fullscreen_cursor_timer();
                return;
            }
            let pid = st.gamescope_pid;
            let position = !st.compositor_cursor_active();
            let sample = CursorProbe::sample(&mut st.fullscreen_cursor_probe, pid, position, false);
            sample.map(|sample| {
                let mut window_width = 0.0;
                let mut screen_width = 0.0;
                let mut screen_height = 0.0;
                if sample.gamescope_grabbed == Some(true) && sample.position.is_some() {
                    unsafe {
                        qt_get_window_screen_geom(&mut window_width, &mut screen_width, &mut screen_height);
                    }
                }
                st.apply_fullscreen_cursor_sample(sample, (screen_width, screen_height))
            })
        };
        let Some((visibility_changed, peek_changed, peek, collapse)) = change else {
            return;
        };
        if visibility_changed || peek_changed {
            self.emit_groups(SIG_STATE | SIG_FS_CURSOR, 0);
        }
        if collapse {
            self.on_collapse_timeout();
        } else if peek_changed {
            self.set_hovered(peek);
        }
    }

    fn start_fullscreen_polling(self: &Arc<Self>) {
        let engine = Arc::downgrade(self);
        thread::spawn(move || {
            let interval = Duration::from_millis(1200);
            let mut delay = interval;
            loop {
                thread::sleep(delay);
                let Some(engine) = engine.upgrade() else { return };
                let started = Instant::now();
                let epoch = {
                    let st = engine.state.lock().unwrap();
                    if st.compositor_cursor_active() || st.legacy_gnome_fullscreen {
                        delay = interval;
                        continue;
                    }
                    st.fullscreen_bridge_epoch
                };
                if let Some((fs, class, pid)) = engine.detect_other_de_fullscreen() {
                    let st = engine.state.lock().unwrap();
                    if !st.compositor_cursor_active() && !st.legacy_gnome_fullscreen && st.fullscreen_bridge_epoch == epoch {
                        engine.apply_fullscreen_window(st, fs, &class, "", pid, None);
                    }
                }
                delay = interval.checked_sub(started.elapsed()).unwrap_or(interval);
            }
        });
    }

    fn detect_other_de_fullscreen(&self) -> Option<(bool, String, u32)> {
        let mut timed_out = false;
        let mut query_output = |program: &Path, args: &[&str]| {
            let result = fullscreen_query_output(program, args, Duration::from_secs(3));
            if let Err(err) = &result {
                timed_out |= err.kind() == io::ErrorKind::TimedOut;
            }
            result
        };
        if self.current_desktop.contains("hyprland") || env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
            if let Some(hyprctl) = which_bin("hyprctl") {
                if let Ok(out) = query_output(&hyprctl, &["activewindow", "-j"])
                {
                    if let Ok(v) = serde_json::from_slice::<Value>(&out) {
                        let fs = v.get("fullscreen").and_then(|x| x.as_i64()).unwrap_or(0) != 0
                            || v.get("fullscreen").and_then(|x| x.as_bool()).unwrap_or(false);
                        let cls = format!(
                            "{} {}",
                            v.get("class").and_then(|x| x.as_str()).unwrap_or(""),
                            v.get("initialClass").and_then(|x| x.as_str()).unwrap_or("")
                        );
                        let pid = v.get("pid").and_then(Value::as_u64).unwrap_or(0) as u32;
                        return Some((fs, cls, pid));
                    }
                }
            }
        } else if self.current_desktop.contains("sway") || env::var_os("SWAYSOCK").is_some() {
            if let Some(swaymsg) = which_bin("swaymsg") {
                if let Ok(out) = query_output(&swaymsg, &["-t", "get_tree"])
                {
                    if let Ok(root) = serde_json::from_slice::<Value>(&out) {
                        fn find_focused(node: &Value, parent_fullscreen: bool) -> Option<(bool, String, u32)> {
                            let fs = parent_fullscreen || node.get("fullscreen_mode").and_then(Value::as_i64).unwrap_or(0) != 0;
                            if node.get("focused").and_then(Value::as_bool).unwrap_or(false) {
                                let app_id = node.get("app_id").and_then(|v| v.as_str()).unwrap_or("");
                                let wcls = node
                                    .get("window_properties")
                                    .and_then(|p| p.get("class"))
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("");
                                let pid = node.get("pid").and_then(Value::as_u64).unwrap_or(0) as u32;
                                return Some((fs, format!("{} {}", app_id, wcls), pid));
                            }
                            for key in ["nodes", "floating_nodes"] {
                                if let Some(arr) = node.get(key).and_then(|v| v.as_array()) {
                                    for ch in arr {
                                        if let Some(res) = find_focused(ch, fs) {
                                            return Some(res);
                                        }
                                    }
                                }
                            }
                            None
                        }
                        if let Some(window) = find_focused(&root, false) {
                            return Some(window);
                        }
                    }
                }
            }
        }
        if env::var_os("NIRI_SOCKET").is_some() {
            if let Some(niri) = which_bin("niri") {
                let mut query = |command: &str| -> io::Result<Value> {
                    let out = query_output(&niri, &["msg", "--json", command])?;
                    Ok(serde_json::from_slice(&out)?)
                };
                if let Ok(window) = query("focused-window") {
                    let class = window.get("app_id").and_then(Value::as_str).unwrap_or("");
                    let pid = window.get("pid").and_then(Value::as_u64).unwrap_or(0) as u32;
                    // Niri exposes the Gamescope tile extent through IPC.
                    let tile = window.pointer("/layout/tile_size").and_then(Value::as_array);
                    let fullscreen = if let Some(tile) = tile.filter(|_| class.to_ascii_lowercase().contains("gamescope")) {
                        let output = match query("focused-output") {
                            Ok(value) => value,
                            Err(e) if e.kind() == io::ErrorKind::TimedOut => return None,
                            Err(_) => Value::Null,
                        };
                        [("/logical/width", 0), ("/logical/height", 1)].iter().all(|(dimension, index)| {
                            output.pointer(dimension).and_then(Value::as_f64).zip(tile.get(*index).and_then(Value::as_f64))
                                .is_some_and(|(size, tile)| size > 0.0 && (size - tile).abs() <= 2.0)
                        })
                    } else {
                        false
                    };
                    return Some((fullscreen, class.to_string(), pid));
                }
            }
        }
        if env::var_os("DISPLAY").is_some() {
            if let Some(xprop) = which_bin("xprop") {
                if let Ok(r_out) = query_output(&xprop, &["-root", "_NET_ACTIVE_WINDOW"])
                {
                    let s = String::from_utf8_lossy(&r_out);
                    if let Some(hex_idx) = s.find("0x") {
                        let wid: String = s[hex_idx..]
                            .chars()
                            .take_while(|c| c.is_ascii_hexdigit() || *c == 'x')
                            .collect();
                        if !wid.is_empty() && wid != "0x0" {
                            if let Ok(w_out) = query_output(&xprop, &["-id", &wid, "_NET_WM_STATE", "WM_CLASS", "_NET_WM_PID"])
                            {
                                let out_s = String::from_utf8_lossy(&w_out);
                                let fs = out_s.contains("_NET_WM_STATE_FULLSCREEN");
                                let mut class = "";
                                let mut pid = 0;
                                for line in out_s.lines() {
                                    if line.starts_with("WM_CLASS(") {
                                        class = line.split_once('=').map_or("", |(_, value)| value.trim());
                                    } else if line.starts_with("_NET_WM_PID(") {
                                        pid = line.split_once('=').and_then(|(_, value)| value.trim().parse().ok()).unwrap_or(0);
                                    }
                                }
                                return Some((fs, class.to_string(), pid));
                            }
                        }
                    }
                }
            }
        }
        (!timed_out).then(|| (false, String::new(), 0))
    }

    // --- MPRIS Media Polling & Controls ---
    pub fn poll_mpris_async(self: &Arc<Self>, fetch_pos: bool) {
        let sender = {
            let mut guard = self.mpris_tx.lock().unwrap();
            if let Some(tx) = guard.as_ref() {
                tx.clone()
            } else {
                let (tx, rx) = std::sync::mpsc::sync_channel::<bool>(1);
                let eng = Arc::clone(self);
                thread::spawn(move || {
                    let mut reusable_buf = vec![0u8; 65536];
                    while let Ok(fp) = rx.recv() {
                        eng.poll_mpris_inner(fp, &mut reusable_buf);
                    }
                });
                *guard = Some(tx.clone());
                tx
            }
        };
        let _ = sender.try_send(fetch_pos);
    }

    fn poll_mpris_inner(self: &Arc<Self>, fetch_pos: bool, buf: &mut [u8]) {
        let n = unsafe { qt_mpris_poll_json(fetch_pos, buf.as_mut_ptr() as *mut c_char, buf.len()) };
        let raw_arr: Vec<Value> = if n > 0 {
            serde_json::from_slice(&buf[..n]).unwrap_or_default()
        } else {
            Vec::new()
        };

        let norm_title = |t: &str| -> String {
            let mut s = t.trim().to_string();
            for suffix in [" - YouTube", " | YouTube", " – YouTube", " - Spotify", " - Twitch", " - Netflix"] {
                if let Some(idx) = s.to_lowercase().find(&suffix.to_lowercase()) {
                    s.truncate(idx);
                }
            }
            s.trim().to_lowercase()
        };

        let mut active_list: Vec<MprisPlayer> = Vec::new();
        for item in raw_arr {
            let srv = item.get("service").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if srv.is_empty() {
                continue;
            }
            let status = item.get("status").and_then(|v| v.as_str()).unwrap_or("");
            let playing = status == "Playing";
            let de = item.get("de").and_then(|v| v.as_str()).unwrap_or("");
            let ident = item.get("ident").and_then(|v| v.as_str()).unwrap_or("");
            let title = item.get("title").and_then(|v| v.as_str()).unwrap_or("Medya").to_string();
            let artist = item.get("artist").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let art_url = item.get("art_url").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let track_id = item.get("track_id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let len_us = item.get("len_us").and_then(|v| v.as_i64()).unwrap_or(0);
            let pos_us = item.get("pos_us").and_then(|v| v.as_i64()).unwrap_or(0);

            let len_sec = ((len_us as f64) / 1_000_000.0).round().max(0.0) as i32;
            let mut pos_sec = ((pos_us as f64) / 1_000_000.0).round().max(0.0) as i32;
            if len_sec > 0 && pos_sec > len_sec {
                pos_sec = len_sec;
            }
            let icon_url = resolve_icon_to_url(de, &srv, ident);

            let nt = norm_title(&title);
            let mut dup_idx = None;
            for (ei, ex) in active_list.iter().enumerate() {
                let ne = norm_title(&ex.title);
                let same_len = len_sec > 0 && ex.len_sec == len_sec;
                let similar = !nt.is_empty()
                    && !ne.is_empty()
                    && (nt == ne || nt.starts_with(&ne) || ne.starts_with(&nt));
                let prefix_eq = same_len
                    && nt.chars().take(12).collect::<String>()
                        == ne.chars().take(12).collect::<String>();
                if similar || prefix_eq {
                    dup_idx = Some(ei);
                    break;
                }
            }

            if let Some(di) = dup_idx {
                if !de.is_empty() && !active_list[di].has_de {
                    active_list[di].service = srv;
                    active_list[di].playing = playing || active_list[di].playing;
                    active_list[di].icon_url = icon_url;
                    active_list[di].has_de = true;
                } else if playing {
                    active_list[di].playing = true;
                }
                continue;
            }

            active_list.push(MprisPlayer {
                service: srv,
                playing,
                title,
                artist,
                art_url,
                icon_url,
                track_id,
                len_sec,
                pos_sec,
                pos_fetched: fetch_pos,
                has_de: !de.is_empty(),
            });
        }

        active_list.sort_by(|a, b| b.playing.cmp(&a.playing).then_with(|| a.service.cmp(&b.service)));

        let game_cursor_hidden = self.is_fullscreen_cursor_hidden();
        let mut mask = 0u32;
        let mut art_job: Option<MediaArtRequest> = None;
        {
            let mut st = self.state.lock().unwrap();
            if !active_list.is_empty() {
                let prev_title = st.track_title.clone();
                let was_media = st.has_media;
                let prev_player_count = st.all_players.len();
                let prev_snap = st.media_snapshot_tuple();
                let prev_sec = st.secondary_tasks.clone();
                let prev_back = st.expanded_back_tasks.clone();

                st.all_players = active_list;
                if st.progress_tasks.is_empty() && prev_player_count <= 1 && st.all_players.len() >= 2 && st.primary_task_key == "clock" {
                    st.primary_task_key = st.all_players[0].service.clone();
                }
                st.primary_player_idx = st
                    .all_players
                    .iter()
                    .position(|p| p.service == st.selected_service)
                    .unwrap_or(0);
                art_job = st.apply_selected_player_inner();
                st.update_secondary_bubble_info();

                if st.media_snapshot_tuple() != prev_snap
                    || st.secondary_tasks != prev_sec
                    || st.expanded_back_tasks != prev_back
                {
                    mask |= SIG_MEDIA;
                }
                if st.secondary_tasks != prev_sec || st.expanded_back_tasks != prev_back {
                    mask |= SIG_STATE;
                }

                let track_changed = (st.track_title != prev_title) || !was_media;
                if track_changed
                    && st.is_playing
                    && st.front_progress().is_none()
                    && st.cfg.expand_on_track_change
                    && !game_cursor_hidden
                    && !matches!(st.mode.as_str(), "slider" | "notification" | "control_center")
                {
                    st.mode = "media_expanded".to_string();
                    st.collapse_timer_running = true;
                    arm_qt_timer(TIMER_COLLAPSE, st.cfg.media_collapse_ms, true);
                    st.update_secondary_bubble_info();
                    mask |= SIG_STATE | SIG_MEDIA;
                } else if matches!(st.mode.as_str(), "idle" | "media_compact") {
                    let target = st.resting_mode();
                    if st.mode != target {
                        st.mode = target;
                        st.update_secondary_bubble_info();
                        mask |= SIG_STATE | SIG_MEDIA;
                    }
                }
            } else if st.has_media {
                st.all_players.clear();
                st.has_media = false;
                st.is_playing = false;
                st.active_service.clear();
                st.raw_art_url.clear();
                st.update_secondary_bubble_info();
                mask |= SIG_MEDIA;
                if (st.mode == "media_compact" || st.mode == "media_expanded") && st.progress_tasks.is_empty() {
                    st.mode = st.resting_mode();
                    mask |= SIG_STATE;
                }
            }
        }

        if mask != 0 {
            self.emit_groups(mask, 0);
        }
        if let Some(request) = art_job {
            self.resolve_art_and_colors_async(request);
        }
    }

    fn resolve_art_and_colors_async(self: &Arc<Self>, request: MediaArtRequest) {
        let eng = Arc::clone(self);
        thread::spawn(move || {
            let MediaArtRequest {
                generation,
                art_url,
                fallback_icon,
                accent_hex,
            } = request;
            let dir = art_cache_dir();
            let _ = fs::create_dir_all(&dir);
            let mut local_url = String::new();

            if let Some(p) = art_url.strip_prefix("file://") {
                if Path::new(p).is_file() {
                    local_url = art_url.clone();
                }
            } else if art_url.starts_with("http://") || art_url.starts_with("https://") {
                let h = short_hash(&art_url);
                let dest = dir.join(format!("cover_{}.jpg", h));
                if !dest.exists() && is_safe_public_http_url(&art_url) {
                    let agent = ureq::AgentBuilder::new()
                        .timeout(Duration::from_millis(2500))
                        .build();
                    if let Ok(resp) = agent.get(&art_url).set("User-Agent", &format!("DynaIS/{}", dynais_core::APP_VERSION)).call() {
                        let mut data = Vec::new();
                        if resp.into_reader().take(4 * 1024 * 1024).read_to_end(&mut data).is_ok()
                            && !data.is_empty()
                        {
                            let _ = fs::write(&dest, &data);
                        }
                    }
                }
                if dest.exists() {
                    local_url = format!("file://{}", dest.display());
                }
            } else if art_url.starts_with("data:image/") {
                let h = short_hash(&art_url[..art_url.len().min(256)]);
                let dest = dir.join(format!("cover_{}.png", h));
                if !dest.exists() {
                    if let Some((_, b64)) = art_url.split_once(',') {
                        if let Some(bytes) = decode_base64(b64) {
                            let _ = fs::write(&dest, &bytes);
                        }
                    }
                }
                if dest.exists() {
                    local_url = format!("file://{}", dest.display());
                }
            }

            let color_src = if !local_url.is_empty() {
                &local_url
            } else {
                &fallback_icon
            };
            let (c1, c2) = extract_colors_cached(color_src, &accent_hex);
            {
                let mut st = eng.state.lock().unwrap();
                if !st.has_media || st.media_art_generation != generation {
                    return;
                }
                st.track_art = local_url;
                st.cover_color1 = c1;
                st.cover_color2 = c2;
            }
            eng.emit_groups(SIG_MEDIA, 0);
        });
    }

    fn send_mpris_method(&self, method: &str) {
        let srv = {
            let st = self.state.lock().unwrap();
            if st.mode == "media_expanded" && st.collapse_timer_running {
                arm_qt_timer(TIMER_COLLAPSE, st.cfg.media_collapse_ms, true);
            }
            st.active_service.clone()
        };
        if srv.is_empty() {
            return;
        }
        if let (Ok(srv), Ok(method)) = (CString::new(srv), CString::new(method)) {
            unsafe { qt_send_mpris_method(srv.as_ptr(), method.as_ptr()); }
        }
        arm_qt_timer(TIMER_MPRIS_QUICK, 240, true);
    }

    fn seek_media_ratio(&self, ratio: f64) {
        let r = ratio.clamp(0.0, 1.0);
        let (srv, tid, target_us, delta_us) = {
            let mut st = self.state.lock().unwrap();
            if st.active_service.is_empty() || st.track_len_sec <= 0 {
                return;
            }
            if st.mode == "media_expanded" && st.collapse_timer_running {
                arm_qt_timer(TIMER_COLLAPSE, st.cfg.media_collapse_ms, true);
            }
            let target_sec = ((r * (st.track_len_sec as f64)).round() as i64).max(0);
            let target_us = target_sec * 1_000_000;
            let delta_us = (target_sec - (st.track_pos_sec as i64)) * 1_000_000;
            st.track_pos_sec = target_sec as i32;
            st.ignoring_pos_poll = true;
            (
                st.active_service.clone(),
                st.track_id.clone(),
                target_us,
                delta_us,
            )
        };
        self.emit_groups(SIG_MEDIA, 0);
        arm_qt_timer(TIMER_IGNORE_POS, 700, true);
        thread::spawn(move || {
            if let (Ok(c_srv), Ok(c_tid)) = (CString::new(srv), CString::new(tid)) {
                unsafe {
                    qt_mpris_seek(c_srv.as_ptr(), c_tid.as_ptr(), target_us, delta_us);
                }
            }
        });
    }

    // --- Notifications ---
    pub fn handle_external_notification(
        &self,
        dbus_id: u32,
        app_name: String,
        app_icon: String,
        title: String,
        body: String,
        actions: Vec<Value>,
        desktop_entry: String,
        has_default: bool,
    ) {
        let game_cursor_hidden = self.is_fullscreen_cursor_hidden();
        let mut mask = 0u32;
        let mut timeout_ms = 0i32;
        {
            let mut st = self.state.lock().unwrap();
            let clean_title = if !title.trim().is_empty() {
                title.trim().to_string()
            } else if !app_name.trim().is_empty() {
                app_name.trim().to_string()
            } else {
                st.tr.get("notif_default").cloned().unwrap_or_else(|| "Bildirim".into())
            };
            let rule = st.get_app_notif_rule(&desktop_entry, &app_name, &clean_title);
            if rule == "blocked" {
                return;
            }
            let mut clean_body = strip_html_tags(&body);
            if clean_body.is_empty()
                && !app_name.trim().is_empty()
                && !app_name.trim().eq_ignore_ascii_case(&clean_title)
            {
                clean_body = app_name.trim().to_string();
            }
            let icon_hint = if !app_icon.is_empty() {
                &app_icon
            } else if !desktop_entry.is_empty() {
                &desktop_entry
            } else {
                &app_name
            };
            let cmd_hint = if !desktop_entry.is_empty() {
                &desktop_entry
            } else {
                &app_name
            };
            let raw_icon_url = resolve_icon_to_url(icon_hint, cmd_hint, &app_name);
            let clean_icon = if raw_icon_url.contains("application-x-executable") {
                String::new()
            } else {
                raw_icon_url
            };
            let clean_actions: Vec<Value> = actions.into_iter().take(3).collect();

            st.record_notification(
                &clean_title,
                &clean_body,
                &clean_icon,
                dbus_id,
                &clean_actions,
                &desktop_entry,
                &app_name,
                has_default,
            );
            mask |= SIG_NOTIF_HISTORY;

            if !game_cursor_hidden && st.cfg.dnd_glow_effect != "none" && rule != "silent" {
                let local_icon = clean_icon.strip_prefix("file://").unwrap_or(&clean_icon);
                let fallback = st.cfg.accent_color.clone();
                let (c1, c2) = if !local_icon.is_empty() && Path::new(local_icon).is_file() {
                    extract_colors_cached(local_icon, &fallback)
                } else {
                    (fallback, "#cba6f7".to_string())
                };
                st.dnd_glow_color1 = c1;
                st.dnd_glow_color2 = c2;
                mask |= SIG_STATE | SIG_DND_GLOW;
            }

            if !game_cursor_hidden && st.can_show_notification_popup() && rule != "silent" {
                st.notif_title = clean_title;
                st.notif_body = clean_body;
                st.notif_icon_url = clean_icon;
                st.notif_dbus_id = dbus_id;
                st.notif_actions = clean_actions;
                st.notif_desktop_entry = desktop_entry;
                st.notif_app_name = app_name;
                st.notif_has_default = has_default;
                st.mode = "notification".to_string();
                st.update_secondary_bubble_info();
                st.collapse_timer_running = true;
                timeout_ms = st.cfg.notification_timeout_ms.max(1000);
                mask |= SIG_MEDIA | SIG_STATE;
            }
        }
        if timeout_ms > 0 {
            arm_qt_timer(TIMER_COLLAPSE, timeout_ms, true);
        }
        if mask != 0 {
            self.emit_groups(mask, 0);
        }
    }

    fn set_app_notif_rule(&self, app_key: &str, app_label: &str, icon_url: &str, mode: &str) {
        let k = notif_app_key(app_key, app_label, "");
        if k.is_empty() {
            return;
        }
        {
            let mut st = self.state.lock().unwrap();
            if matches!(mode, "normal" | "" | "unmute") {
                st.notif_rules.remove(&k);
            } else if matches!(mode, "silent" | "blocked") {
                let lbl = if app_label.trim().is_empty() {
                    k.clone()
                } else {
                    app_label.trim().to_string()
                };
                st.notif_rules.insert(
                    k.clone(),
                    json!({
                        "name": lbl,
                        "iconUrl": icon_url,
                        "mode": mode,
                    }),
                );
                if mode == "blocked" {
                    st.notif_history.retain(|n| {
                        let de = n.get("desktopEntry").and_then(|v| v.as_str()).unwrap_or("");
                        let an = n.get("appName").and_then(|v| v.as_str()).unwrap_or("");
                        let ti = n.get("title").and_then(|v| v.as_str()).unwrap_or("");
                        notif_app_key(de, an, ti) != k
                    });
                    save_notif_history(&st.notif_history);
                }
            }
            save_notif_rules(&st.notif_rules);
        }
        self.emit_groups(SIG_NOTIF_HISTORY, 0);
    }

    fn invoke_or_focus_app(
        &self,
        dbus_id: u32,
        action_key: &str,
        desktop_entry: &str,
        app_name: &str,
        has_default: bool,
    ) {
        if dbus_id > 0 && (action_key != "default" || has_default) {
            if let Ok(cs) = CString::new(action_key) {
                unsafe {
                    qt_kde_invoke_notif_action(dbus_id, cs.as_ptr());
                }
            }
        }
        let target_cmd = {
            let mut st = self.state.lock().unwrap();
            st.desktop_apps = shared_desktop_apps();
            let de_low = desktop_entry
                .trim()
                .to_lowercase()
                .trim_end_matches(".desktop")
                .to_string();
            let an_low = app_name.trim().to_lowercase();

            // Window focus hint via kdotool / wmctrl
            let win_hint = if !de_low.is_empty() {
                de_low.clone()
            } else {
                an_low.clone()
            };
            if !win_hint.is_empty() {
                let safe_hint: String = win_hint
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_' || *c == '.')
                    .collect();
                if !safe_hint.is_empty() {
                    if which_bin("kdotool").is_some() {
                        let script = format!(
                            "wid=$(kdotool search --name \"{}\" | head -n 1); [ -n \"$wid\" ] && kdotool windowactivate \"$wid\"",
                            safe_hint
                        );
                        let _ = Command::new("sh")
                            .args(["-c", &script])
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .spawn_background();
                    } else if let Some(wmctrl) = which_bin("wmctrl") {
                        let _ = Command::new(wmctrl)
                            .args(["-x", "-a", &safe_hint])
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .spawn_background();
                    }
                }
            }

            let mut found_cmd = String::new();
            for app in st.desktop_apps.iter() {
                let aid = app.id.to_lowercase().trim_end_matches(".desktop").to_string();
                let acmd_bin = app
                    .cmd_low
                    .split_whitespace()
                    .next()
                    .and_then(|s| Path::new(s).file_name())
                    .and_then(|s| s.to_str())
                    .unwrap_or("");
                let de_match = !de_low.is_empty()
                    && (aid == de_low
                        || aid.contains(&de_low)
                        || acmd_bin == de_low
                        || acmd_bin.contains(&de_low));
                let an_match = !an_low.is_empty()
                    && (app.name_low == an_low
                        || aid == an_low
                        || app.name_low.contains(&an_low)
                        || acmd_bin == an_low);
                if de_match || an_match {
                    found_cmd = app.cmd.clone();
                    break;
                }
            }
            if found_cmd.is_empty() {
                if !de_low.is_empty() && which_bin(&de_low).is_some() {
                    found_cmd = de_low;
                } else if !an_low.is_empty() && which_bin(&an_low).is_some() {
                    found_cmd = an_low;
                }
            }
            found_cmd
        };
        if !target_cmd.is_empty() {
            launch_command_detached(&target_cmd);
        }
    }

    fn check_due_calendar_reminders(&self) {
        let now_epoch = unsafe { libc::time(std::ptr::null_mut()) as i64 };
        let due: Vec<(String, String, i32)> = {
            let mut st = self.state.lock().unwrap();
            let mut fired = Vec::new();
            let mut changed = false;
            for ev in st.cal_events.iter_mut() {
                if is_reminder_due(ev, now_epoch) {
                    ev.reminded = true;
                    changed = true;
                    fired.push((ev.title.clone(), ev.time.clone(), ev.remind_before_min));
                }
            }
            if changed {
                save_cal_events(&st.cal_events);
            }
            fired
        };

        if due.is_empty() {
            return;
        }
        let (lbl_now, lbl_min, lbl_hr) = {
            let st = self.state.lock().unwrap();
            (
                st.tr.get("cal_remind_now").cloned().unwrap_or_else(|| "Şimdi başlıyor".into()),
                st.tr.get("cal_remind_min_before").cloned().unwrap_or_else(|| "dk sonra".into()),
                st.tr.get("cal_remind_hr_before").cloned().unwrap_or_else(|| "1 saat sonra".into()),
            )
        };
        for (title, time, lead) in due {
            let body = if lead <= 0 {
                format!("{lbl_now} • {time}")
            } else if lead == 60 {
                format!("{lbl_hr} • {time}")
            } else {
                format!("{lead} {lbl_min} • {time}")
            };
            self.handle_external_notification(
                0,
                "DynaIS".to_string(),
                "office-calendar".to_string(),
                title,
                body,
                Vec::new(),
                "dev.dynais.Overlay".to_string(),
                false,
            );
        }
        self.emit_groups(SIG_CALENDAR, 0);
    }

    fn show_internal_distro_notif(&self, title: &str, body: &str) {
        self.handle_external_notification(
            0,
            "DynaIS".to_string(),
            "system-software-update".to_string(),
            title.to_string(),
            body.to_string(),
            Vec::new(),
            "dev.dynais.Overlay".to_string(),
            false,
        );
    }

    fn spawn_distro_update_worker(
        self: &Arc<Self>,
        plan: crate::distro_update::DistroUpdatePlan,
        password: String,
    ) {
        let started_msg = {
            let mut st = self.state.lock().unwrap();
            st.distro_update_running = true;
            st.sudo_prompt_busy = false;
            st.sudo_prompt_error.clear();
            st.pending_distro_plan = None;
            st.tr
                .get("distro_upd_started")
                .cloned()
                .unwrap_or_else(|| "Sistem güncellemesi arkaplanda başlatıldı.".into())
        };
        self.on_collapse_timeout();
        self.show_internal_distro_notif(&plan.distro_label, &started_msg);

        let eng = Arc::clone(self);
        thread::spawn(move || {
            let res = crate::distro_update::run_background_update(&plan, &password);
            drop(password);
            let (title, body) = {
                let mut st = eng.state.lock().unwrap();
                st.distro_update_running = false;
                match res {
                    Ok(()) => (
                        st.tr
                            .get("distro_upd_done_title")
                            .cloned()
                            .unwrap_or_else(|| "Sistem Güncellendi".into()),
                        st.tr
                            .get("distro_upd_done_body")
                            .cloned()
                            .unwrap_or_else(|| "Tüm paketler başarıyla güncellendi.".into()),
                    ),
                    Err(err) => (
                        st.tr
                            .get("distro_upd_fail_title")
                            .cloned()
                            .unwrap_or_else(|| "Güncelleme Başarısız".into()),
                        err,
                    ),
                }
            };
            eng.emit_groups(SIG_STATE, 0);
            eng.show_internal_distro_notif(&title, &body);
        });
    }

    fn maybe_handle_distro_update_action(
        self: &Arc<Self>,
        app_name: &str,
        desktop_entry: &str,
        title: &str,
        body: &str,
        action_key: &str,
        action_label: &str,
    ) -> bool {
        if !crate::distro_update::is_system_update_notification(app_name, desktop_entry, title, body)
            || !crate::distro_update::is_update_action(action_key, action_label)
        {
            return false;
        }
        let Some(plan) = crate::distro_update::detect_distro_update_plan() else {
            return false;
        };

        stop_qt_timer(TIMER_COLLAPSE);
        stop_qt_timer(TIMER_CC_LEAVE);

        let already_running = {
            let st = self.state.lock().unwrap();
            st.distro_update_running
        };
        if already_running {
            let (t, b) = {
                let st = self.state.lock().unwrap();
                (
                    st.tr
                        .get("sudo_prompt_title")
                        .cloned()
                        .unwrap_or_else(|| "Sistem Güncellemesi".into()),
                    st.tr
                        .get("distro_upd_running")
                        .cloned()
                        .unwrap_or_else(|| "Sistem güncellemesi zaten devam ediyor.".into()),
                )
            };
            self.on_collapse_timeout();
            self.show_internal_distro_notif(&t, &b);
            return true;
        }

        if !plan.needs_sudo {
            self.spawn_distro_update_worker(plan, String::new());
            return true;
        }

        {
            let mut st = self.state.lock().unwrap();
            st.collapse_timer_running = false;
            st.cc_sub_menu.clear();
            st.sudo_prompt_title = st
                .tr
                .get("sudo_prompt_title")
                .cloned()
                .unwrap_or_else(|| "Sistem Güncellemesi".into());
            st.sudo_prompt_subtitle = plan.distro_label.clone();
            st.sudo_prompt_error.clear();
            st.sudo_prompt_busy = false;
            st.pending_distro_plan = Some(plan);
            st.mode = "sudo_prompt".to_string();
        }
        self.emit_groups(SIG_STATE, 0);
        true
    }

    fn submit_sudo_password(self: &Arc<Self>, password: String) {
        if password.is_empty() {
            return;
        }
        let plan = {
            let mut st = self.state.lock().unwrap();
            if st.sudo_prompt_busy || st.mode != "sudo_prompt" {
                return;
            }
            let Some(p) = st.pending_distro_plan.clone() else {
                return;
            };
            st.sudo_prompt_busy = true;
            st.sudo_prompt_error.clear();
            p
        };
        self.emit_groups(SIG_STATE, 0);

        let eng = Arc::clone(self);
        thread::spawn(move || {
            match crate::distro_update::verify_sudo_password(&password) {
                Ok(()) => {
                    eng.spawn_distro_update_worker(plan, password);
                }
                Err(err_key) => {
                    drop(password);
                    {
                        let mut st = eng.state.lock().unwrap();
                        st.sudo_prompt_busy = false;
                        st.sudo_prompt_error = st
                            .tr
                            .get(err_key)
                            .cloned()
                            .unwrap_or_else(|| "Hatalı şifre, tekrar deneyin".into());
                    }
                    eng.emit_groups(SIG_STATE, 0);
                }
            }
        });
    }

    fn cancel_sudo_prompt(&self) {
        {
            let mut st = self.state.lock().unwrap();
            if st.sudo_prompt_busy {
                return;
            }
            st.sudo_prompt_error.clear();
            st.sudo_prompt_title.clear();
            st.sudo_prompt_subtitle.clear();
            st.pending_distro_plan = None;
        }
        self.on_collapse_timeout();
    }

    fn invoke_current_notif_action(self: &Arc<Self>, action_key: &str) {
        let (id, de, an, ti, bo, lbl, hd) = {
            let st = self.state.lock().unwrap();
            let app = if st.notif_app_name.is_empty() {
                st.notif_title.clone()
            } else {
                st.notif_app_name.clone()
            };
            let lbl = st
                .notif_actions
                .iter()
                .find(|a| a.get("key").and_then(|v| v.as_str()) == Some(action_key))
                .and_then(|a| a.get("label").and_then(|v| v.as_str()))
                .unwrap_or("")
                .to_string();
            (
                st.notif_dbus_id,
                st.notif_desktop_entry.clone(),
                app,
                st.notif_title.clone(),
                st.notif_body.clone(),
                lbl,
                st.notif_has_default,
            )
        };
        if self.maybe_handle_distro_update_action(&an, &de, &ti, &bo, action_key, &lbl) {
            return;
        }
        self.invoke_or_focus_app(id, action_key, &de, &an, hd);
        stop_qt_timer(TIMER_COLLAPSE);
        self.on_collapse_timeout();
    }

    fn activate_current_notif(self: &Arc<Self>) {
        let click_act = self.state.lock().unwrap().cfg.notif_click_activate;
        if !click_act {
            return;
        }
        self.invoke_current_notif_action("default");
    }

    fn invoke_history_notif_action(self: &Arc<Self>, hist_id: i64, action_key: &str) {
        let found = {
            let st = self.state.lock().unwrap();
            st.notif_history
                .iter()
                .find(|n| n.get("id").and_then(|x| x.as_i64()) == Some(hist_id))
                .cloned()
        };
        if let Some(n) = found {
            let dbus_id = n.get("dbusId").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let de = n.get("desktopEntry").and_then(|v| v.as_str()).unwrap_or("");
            let ti = n.get("title").and_then(|v| v.as_str()).unwrap_or("");
            let bo = n.get("body").and_then(|v| v.as_str()).unwrap_or("");
            let an = n
                .get("appName")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(ti);
            let lbl = n
                .get("actions")
                .and_then(|v| v.as_array())
                .and_then(|arr| {
                    arr.iter()
                        .find(|a| a.get("key").and_then(|v| v.as_str()) == Some(action_key))
                        .and_then(|a| a.get("label").and_then(|v| v.as_str()))
                })
                .unwrap_or("");
            if self.maybe_handle_distro_update_action(an, de, ti, bo, action_key, lbl) {
                return;
            }
            let hd = n.get("hasDefault").and_then(|v| v.as_bool()).unwrap_or(false);
            self.invoke_or_focus_app(dbus_id, action_key, de, an, hd);
            stop_qt_timer(TIMER_CC_LEAVE);
            self.on_collapse_timeout();
        }
    }

    fn activate_history_notif(self: &Arc<Self>, hist_id: i64) {
        if !self.state.lock().unwrap().cfg.notif_click_activate {
            return;
        }
        self.invoke_history_notif_action(hist_id, "default");
    }

    // --- Wi-Fi & Bluetooth Submenus ---
    fn scan_wifi(self: &Arc<Self>, force_rescan: bool) {
        {
            let mut st = self.state.lock().unwrap();
            if st.wifi_scanning {
                return;
            }
            st.wifi_scanning = true;
        }
        self.emit_groups(SIG_WIFI_LIST, 0);

        let eng = Arc::clone(self);
        thread::spawn(move || {
            let mut nets: Vec<Value> = Vec::new();
            if let Some(nmcli) = which_bin("nmcli") {
                let mut saved_names = HashSet::new();
                if let Ok(s_out) = cmd_c(&nmcli)
                    .args(["-t", "-e", "no", "-f", "NAME,TYPE", "connection", "show"])
                    .stderr(Stdio::null())
                    .output()
                {
                    for ln in String::from_utf8_lossy(&s_out.stdout).lines() {
                        if let Some(name) = ln.strip_suffix(":802-11-wireless") {
                            saved_names.insert(name.to_string());
                        }
                    }
                }
                let rescan_arg = if force_rescan { "yes" } else { "no" };
                if let Ok(out) = cmd_c(&nmcli)
                    .args([
                        "-t", "-e", "no",
                        "-f",
                        "IN-USE,SSID,SIGNAL,SECURITY",
                        "device",
                        "wifi",
                        "list",
                        "--rescan",
                        rescan_arg,
                    ])
                    .stderr(Stdio::null())
                    .output()
                {
                    let mut by_ssid: HashMap<String, (bool, i32, bool, bool, String)> = HashMap::new();
                    for ln in String::from_utf8_lossy(&out.stdout).lines() {
                        if ln.trim().is_empty() {
                            continue;
                        }
                        let Some((active, rest)) = ln.split_once(':') else { continue };
                        let mut fields = rest.rsplitn(3, ':');
                        let (Some(sec), Some(sig), Some(ssid)) = (fields.next(), fields.next(), fields.next()) else { continue };
                        let ssid = ssid.to_owned();
                        if ssid.is_empty() { continue; }
                        let in_use = active == "*";
                        let sig = sig.parse::<i32>().unwrap_or(50);
                        let sec = sec.trim().to_string();
                        let secured = !sec.is_empty() && sec != "--" && sec != "OWE";
                        let is_saved = saved_names.contains(&ssid);
                        let sec_lbl = if secured { sec } else { "Açık".to_string() };
                        let replace = match by_ssid.get(&ssid) {
                            None => true,
                            Some(prev) => in_use || (!prev.0 && sig > prev.1),
                        };
                        if replace {
                            by_ssid.insert(ssid, (in_use, sig, secured, is_saved, sec_lbl));
                        }
                    }
                    let mut items: Vec<(String, bool, i32, bool, bool, String)> = by_ssid
                        .into_iter()
                        .map(|(k, v)| (k, v.0, v.1, v.2, v.3, v.4))
                        .collect();
                    items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.2.cmp(&a.2)));
                    for (ssid, conn, sig, secured, saved, sec_lbl) in items.into_iter().take(12) {
                        nets.push(json!({
                            "ssid": ssid,
                            "signal": sig,
                            "connected": conn,
                            "secured": secured,
                            "saved": saved,
                            "security": sec_lbl,
                        }));
                    }
                }
            }
            {
                let mut conn_ssid = String::new();
                let mut conn_sig = 0i32;
                for n in &nets {
                    if n.get("connected").and_then(|v| v.as_bool()).unwrap_or(false) {
                        conn_ssid = n.get("ssid").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        conn_sig = n.get("signal").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                        break;
                    }
                }
                let mut st = eng.state.lock().unwrap();
                st.wifi_scanning = false;
                if st.wifi_on {
                    st.wifi_ssid = conn_ssid;
                    st.wifi_signal_pct = conn_sig;
                } else {
                    st.wifi_ssid.clear();
                    st.wifi_signal_pct = 0;
                }
                st.wifi_networks = if st.mode == "control_center" { nets } else { Vec::new() };
            }
            eng.emit_groups(SIG_WIFI_LIST | SIG_SYSTEM | SIG_STATE, 0);
        });
    }

    fn click_wifi_network(self: &Arc<Self>, ssid: &str, connected: bool, needs_password: bool) {
        if self.state.lock().unwrap().wifi_connecting { return; }
        if connected {
            let ssid_s = ssid.to_string();
            let eng = Arc::clone(self);
            thread::spawn(move || {
                if let Some(nmcli) = which_bin("nmcli") {
                    let _ = Command::new(nmcli)
                        .args(["connection", "down", &ssid_s])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                }
                eng.scan_wifi(false);
            });
        } else if needs_password {
            {
                let mut st = self.state.lock().unwrap();
                st.wifi_error = "";
                if st.wifi_password_ssid == ssid {
                    st.wifi_password_ssid.clear();
                } else {
                    st.wifi_password_ssid = ssid.to_string();
                }
            }
            self.emit_groups(SIG_WIFI_LIST | SIG_STATE, 0);
        } else {
            self.connect_wifi(ssid, None);
        }
    }

    fn connect_wifi(self: &Arc<Self>, ssid: &str, form: Option<Value>) {
        let security = {
            let mut st = self.state.lock().unwrap();
            if st.wifi_connecting || ssid.is_empty() { return; }
            let Some(network) = st.wifi_networks.iter().find(|n| n["ssid"] == ssid) else { return };
            let security = network["security"].as_str().unwrap_or("").to_owned();
            st.wifi_connecting = true;
            st.wifi_error = "";
            security
        };
        self.emit_groups(SIG_WIFI_LIST, 0);
        let eng = Arc::clone(self);
        let ssid = ssid.to_owned();
        thread::spawn(move || {
            let result = crate::network::connect(&ssid, &security, form.as_ref());
            {
                let mut st = eng.state.lock().unwrap();
                st.wifi_connecting = false;
                if st.cc_sub_menu == "wifi" {
                    if let Err(key) = result {
                        st.wifi_error = key;
                        if key == "wifi_save_error" {
                            st.wifi_password_ssid.clear();
                        } else if st.wifi_networks.iter().any(|n| n["ssid"] == ssid && n["secured"] == true) {
                            st.wifi_password_ssid = ssid;
                        }
                    } else {
                        st.wifi_password_ssid.clear();
                    }
                }
            }
            eng.emit_groups(SIG_WIFI_LIST | SIG_STATE, 0);
            eng.scan_wifi(false);
        });
    }

    fn bt_device_icon_kind(bluez_icon: &str, name: &str) -> &'static str {
        let ic = bluez_icon.trim().to_ascii_lowercase();
        let nm = name.trim().to_ascii_lowercase();

        // Check name for TV first since many smart TVs report "audio-card" or "video-display" or empty icon.
        if ic == "video-display"
            || ic == "video-television"
            || nm.contains(" tv")
            || nm.ends_with("tv")
            || nm.contains("smarttv")
            || nm.contains("bravia")
            || nm.contains("webos")
            || nm.contains("tizen")
            || nm.contains("oled")
            || nm.contains("qled")
            || nm.contains("fire tv")
            || nm.contains("apple tv")
            || nm.contains("mi box")
            || nm.contains("chromecast")
            || nm.contains("televizyon")
        {
            return "bt-tv";
        }

        match ic.as_str() {
            "phone" | "smartphone" => return "bt-phone",
            "audio-headset" | "audio-headphones" => return "bt-headphones",
            "audio-card" | "audio-speakers" | "multimedia-player" => {
                if nm.contains("buds") || nm.contains("airpod") || nm.contains("headphone") || nm.contains("headset") || nm.contains("earbud") {
                    return "bt-headphones";
                }
                return "bt-speaker";
            }
            "input-gaming" => return "bt-gamepad",
            "input-keyboard" => return "bt-keyboard",
            "input-mouse" | "input-tablet" => return "bt-mouse",
            "computer" => return "bt-computer",
            "camera-photo" | "camera-video" => return "bt-camera",
            "printer" => return "bt-printer",
            _ => {}
        }

        if nm.contains("buds")
            || nm.contains("airpod")
            || nm.contains("headphone")
            || nm.contains("headset")
            || nm.contains("earbud")
            || nm.contains("earphone")
            || nm.contains("freebuds")
            || nm.contains("wh-1000")
            || nm.contains("wf-1000")
            || nm.contains("kulaklık")
            || nm.contains("kulaklik")
        {
            return "bt-headphones";
        }
        if nm.contains("soundcore")
            || nm.contains("speaker")
            || nm.contains("soundbar")
            || nm.contains("jbl")
            || nm.contains("motion+")
            || nm.contains("marshall")
            || nm.contains("hoparlör")
            || nm.contains("hoparlor")
        {
            return "bt-speaker";
        }
        if nm.contains("controller")
            || nm.contains("dualsense")
            || nm.contains("dualshock")
            || nm.contains("gamepad")
            || nm.contains("xbox")
            || nm.contains("joy-con")
            || nm.contains("pro controller")
            || nm.contains("8bitdo")
            || nm.contains("oyun kolu")
        {
            return "bt-gamepad";
        }
        if nm.contains("keyboard") || nm.contains("keychron") || nm.contains("klavye") {
            return "bt-keyboard";
        }
        if nm.contains("mouse")
            || nm.contains("mx master")
            || nm.contains("mx anywhere")
            || nm.contains("superlight")
            || nm.contains("fare")
        {
            return "bt-mouse";
        }
        if nm.contains("watch") || nm.contains("band") || nm.contains("garmin") || nm.contains("fitbit") || nm.contains("saat") {
            return "bt-watch";
        }
        if nm.contains("iphone")
            || nm.contains("galaxy")
            || nm.contains("pixel")
            || nm.contains("redmi")
            || nm.contains("xiaomi")
            || nm.contains("poco")
            || nm.contains("oneplus")
            || nm.contains("huawei")
            || nm.contains("phone")
            || nm.contains("telefon")
        {
            return "bt-phone";
        }
        if nm.contains("macbook")
            || nm.contains("laptop")
            || nm.contains("thinkpad")
            || nm.contains("desktop")
            || nm.contains("bilgisayar")
        {
            return "bt-computer";
        }

        "bluetooth"
    }

    fn bt_icon_fallback_name(icon: &str, mac: &str) -> Option<String> {
        let label = match icon.trim().to_ascii_lowercase().as_str() {
            "audio-headset" | "audio-headphones" => "Bluetooth Kulaklık",
            "audio-card" | "audio-speakers" | "multimedia-player" => "Bluetooth Ses Cihazı",
            "input-gaming" => "Bluetooth Oyun Kolu",
            "input-keyboard" => "Bluetooth Klavye",
            "input-mouse" | "input-tablet" => "Bluetooth Fare",
            "phone" => "Bluetooth Telefon",
            "computer" => "Bluetooth Bilgisayar",
            "video-display" => "Bluetooth Ekran",
            "camera-photo" | "camera-video" => "Bluetooth Kamera",
            "printer" => "Bluetooth Yazıcı",
            _ => return None,
        };
        let suffix: String = mac
            .trim()
            .chars()
            .rev()
            .take(5)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        if suffix.is_empty() {
            Some(label.to_string())
        } else {
            Some(format!("{label} ({suffix})"))
        }
    }

    fn collect_bluez_devices() -> Vec<Value> {
        let mut by_mac: HashMap<String, Value> = HashMap::new();
        let mut buf = vec![0u8; 262144];
        let n = unsafe { qt_bluez_collect_json(buf.as_mut_ptr() as *mut c_char, buf.len()) };
        if n > 0 {
            if let Ok(arr) = serde_json::from_slice::<Vec<Value>>(&buf[..n]) {
                for item in arr {
                    let mac = item.get("mac").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                    if mac.is_empty() {
                        continue;
                    }
                    let raw_name = item.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
                    let alias = item.get("alias").and_then(|v| v.as_str()).unwrap_or("").trim();
                    let icon = item.get("icon").and_then(|v| v.as_str()).unwrap_or("").trim();
                    let connected = item.get("connected").and_then(|v| v.as_bool()).unwrap_or(false);
                    let paired = item.get("paired").and_then(|v| v.as_bool()).unwrap_or(false);
                    let trusted = item.get("trusted").and_then(|v| v.as_bool()).unwrap_or(false);
                    let rssi = item.get("rssi").and_then(|v| v.as_i64()).unwrap_or(-100) as i32;
                    let battery = item.get("battery").and_then(|v| v.as_i64()).unwrap_or(-1) as i32;

                    let (name, unnamed) = if !alias.is_empty() && !is_unnamed_bt_device(alias, &mac) {
                        (alias.to_string(), false)
                    } else if !raw_name.is_empty() && !is_unnamed_bt_device(raw_name, &mac) {
                        (raw_name.to_string(), false)
                    } else if let Some(friendly) = Self::bt_icon_fallback_name(icon, &mac) {
                        (friendly, false)
                    } else if !alias.is_empty() {
                        (alias.to_string(), is_unnamed_bt_device(alias, &mac))
                    } else if !raw_name.is_empty() {
                        (raw_name.to_string(), is_unnamed_bt_device(raw_name, &mac))
                    } else {
                        (mac.clone(), true)
                    };

                    let icon_kind = Self::bt_device_icon_kind(icon, &name);

                    by_mac.insert(
                        mac.clone(),
                        json!({
                            "mac": mac,
                            "name": name,
                            "iconKind": icon_kind,
                            "connected": connected,
                            "paired": paired || trusted,
                            "rssi": rssi,
                            "battery": battery,
                            "unnamed": unnamed,
                        }),
                    );
                }
            }
        }

        if by_mac.is_empty() {
            if let Some(btctl) = which_bin("bluetoothctl") {
                let mut conn_macs = HashSet::new();
                if let Ok(c_out) = Command::new(&btctl)
                    .args(["devices", "Connected"])
                    .stderr(Stdio::null())
                    .output()
                {
                    for ln in String::from_utf8_lossy(&c_out.stdout).lines() {
                        if let Some(rest) = ln.trim().strip_prefix("Device ") {
                            if let Some(mac) = rest.split_whitespace().next() {
                                conn_macs.insert(mac.to_string());
                            }
                        }
                    }
                }
                let mut paired_macs = HashSet::new();
                if let Ok(p_out) = Command::new(&btctl)
                    .args(["devices", "Paired"])
                    .stderr(Stdio::null())
                    .output()
                {
                    for ln in String::from_utf8_lossy(&p_out.stdout).lines() {
                        if let Some(rest) = ln.trim().strip_prefix("Device ") {
                            if let Some(mac) = rest.split_whitespace().next() {
                                paired_macs.insert(mac.to_string());
                            }
                        }
                    }
                }
                if let Ok(out) = Command::new(&btctl)
                    .arg("devices")
                    .stderr(Stdio::null())
                    .output()
                {
                    for ln in String::from_utf8_lossy(&out.stdout).lines() {
                        if let Some(rest) = ln.trim().strip_prefix("Device ") {
                            let (m, nm_raw) = match rest.split_once(' ') {
                                Some((mac, name)) => (mac.trim().to_string(), name.trim().to_string()),
                                None => (rest.trim().to_string(), rest.trim().to_string()),
                            };
                            if m.is_empty() {
                                continue;
                            }
                            let nm = if nm_raw.is_empty() { m.clone() } else { nm_raw };
                            let unnamed = is_unnamed_bt_device(&nm, &m);
                            let conn = conn_macs.contains(&m);
                            let paired = paired_macs.contains(&m);
                            let icon_kind = Self::bt_device_icon_kind("", &nm);
                            by_mac.insert(
                                m.clone(),
                                json!({
                                    "mac": m,
                                    "name": nm,
                                    "iconKind": icon_kind,
                                    "connected": conn,
                                    "paired": paired,
                                    "rssi": -100,
                                    "battery": -1,
                                    "unnamed": unnamed,
                                }),
                            );
                        }
                    }
                }
            }
        }

        let mut devs: Vec<Value> = by_mac.into_values().collect();
        devs.sort_by(|a, b| {
            let ac = a.get("connected").and_then(|v| v.as_bool()).unwrap_or(false);
            let bc = b.get("connected").and_then(|v| v.as_bool()).unwrap_or(false);
            let au = a.get("unnamed").and_then(|v| v.as_bool()).unwrap_or(false);
            let bu = b.get("unnamed").and_then(|v| v.as_bool()).unwrap_or(false);
            let ap = a.get("paired").and_then(|v| v.as_bool()).unwrap_or(false);
            let bp = b.get("paired").and_then(|v| v.as_bool()).unwrap_or(false);
            let ar = a.get("rssi").and_then(|v| v.as_i64()).unwrap_or(-100);
            let br = b.get("rssi").and_then(|v| v.as_i64()).unwrap_or(-100);
            let an = a.get("name").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            let bn = b.get("name").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            bc.cmp(&ac)
                .then_with(|| bp.cmp(&ap))
                .then_with(|| au.cmp(&bu))
                .then_with(|| br.cmp(&ar))
                .then_with(|| an.cmp(&bn))
        });
        devs.truncate(80);
        devs
    }

    fn scan_bluetooth(self: &Arc<Self>, force_rescan: bool) {
        let bt_on = {
            let mut st = self.state.lock().unwrap();
            if st.bt_scanning {
                return;
            }
            st.bt_scanning = true;
            st.bt_on
        };
        self.emit_groups(SIG_BT_LIST, 0);

        let eng = Arc::clone(self);
        thread::spawn(move || {
            let initial = Self::collect_bluez_devices();
            if !initial.is_empty() {
                eng.state.lock().unwrap().bt_devices_raw = initial;
                eng.emit_groups(SIG_BT_LIST, 0);
            }
            if force_rescan && bt_on {
                let started = unsafe { qt_bluez_set_discovery(true) };
                if started {
                    // 9 x 750ms (~6.75s) gives both Classic BT EIR and BLE scan-response
                    // packets enough time to resolve remote device names.
                    for _ in 0..9 {
                        thread::sleep(Duration::from_millis(750));
                        let mid = Self::collect_bluez_devices();
                        if !mid.is_empty() {
                            eng.state.lock().unwrap().bt_devices_raw = mid;
                            eng.emit_groups(SIG_BT_LIST, 0);
                        }
                    }
                    unsafe {
                        qt_bluez_set_discovery(false);
                    }
                } else if let Some(btctl) = which_bin("bluetoothctl") {
                    let _ = Command::new(btctl)
                        .args(["--timeout", "6", "scan", "on"])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                }
            }
            let devs = Self::collect_bluez_devices();
            let (bt_cnt, bt_name, bt_bat) = summarize_bt_connected(&devs);
            {
                let mut st = eng.state.lock().unwrap();
                st.bt_scanning = false;
                if st.bt_on {
                    st.bt_connected_count = bt_cnt;
                    st.bt_connected_name = bt_name;
                    st.bt_battery_pct = bt_bat;
                } else {
                    st.bt_connected_count = 0;
                    st.bt_connected_name.clear();
                    st.bt_battery_pct = -1;
                }
                st.bt_devices_raw = devs;
            }
            eng.emit_groups(SIG_BT_LIST | SIG_SYSTEM | SIG_STATE, 0);
        });
    }

    fn toggle_bt_device(self: &Arc<Self>, mac: &str, connected: bool) {
        self.state.lock().unwrap().bt_scanning = true;
        self.emit_groups(SIG_BT_LIST, 0);
        let mac_s = mac.to_string();
        let eng = Arc::clone(self);
        thread::spawn(move || {
            if let Some(btctl) = which_bin("bluetoothctl") {
                let act = if connected { "disconnect" } else { "connect" };
                let _ = Command::new(btctl)
                    .args([act, &mac_s])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
            eng.state.lock().unwrap().bt_scanning = false;
            eng.scan_bluetooth(false);
        });
    }

    // --- System Hardware Controls & Power Actions ---
    fn power_action(&self, action: &str) {
        stop_qt_timer(TIMER_CC_LEAVE);
        self.on_collapse_timeout();
        match action {
            "lock" => {
                let _ = Command::new("loginctl")
                    .arg("lock-session")
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn_background();
            }
            "suspend" => {
                let _ = Command::new("systemctl")
                    .arg("suspend")
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn_background();
            }
            "logout" => {
                let de = &self.current_desktop;
                if de.contains("kde") || de.contains("plasma") {
                    let _ = Command::new("gdbus")
                        .args([
                            "call",
                            "--session",
                            "--dest",
                            "org.kde.Shutdown",
                            "--object-path",
                            "/Shutdown",
                            "--method",
                            "org.kde.Shutdown.logout",
                        ])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn_background();
                } else if de.contains("gnome") {
                    let _ = Command::new("gnome-session-quit")
                        .args(["--logout", "--no-prompt"])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn_background();
                } else if de.contains("hyprland") || which_bin("hyprctl").is_some() {
                    let _ = Command::new("hyprctl")
                        .args(["dispatch", "exit"])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn_background();
                } else if de.contains("sway") || which_bin("swaymsg").is_some() {
                    let _ = Command::new("swaymsg")
                        .arg("exit")
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn_background();
                } else if de.contains("niri") || which_bin("niri").is_some() {
                    let _ = Command::new("niri")
                        .args(["msg", "action", "quit", "--skip-confirmation"])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn_background();
                } else if de.contains("xfce") {
                    let _ = Command::new("xfce4-session-logout")
                        .arg("--logout")
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn_background();
                } else if let Ok(user) = env::var("USER") {
                    let _ = Command::new("loginctl")
                        .args(["terminate-user", &user])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn_background();
                }
            }
            "reboot" => {
                let _ = Command::new("systemctl")
                    .arg("reboot")
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn_background();
            }
            "poweroff" => {
                let _ = Command::new("systemctl")
                    .arg("poweroff")
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn_background();
            }
            _ => {}
        }
    }

    fn set_system_volume(&self, pct: i32) {
        let p = pct.clamp(0, 100);
        {
            let mut st = self.state.lock().unwrap();
            st.vol_pct = p;
            st.ignoring_vol_watch = true;
        }
        self.emit_groups(SIG_SYSTEM, 0);
        arm_qt_timer(TIMER_IGNORE_VOL, 400, true);

        queue_control_write(ControlWrite::Volume, move || {
            if let Some(wpctl) = which_bin("wpctl") {
                let _ = Command::new(wpctl)
                    .args(["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{}%", p)])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            } else if let Some(pactl) = which_bin("pactl") {
                let _ = Command::new(pactl)
                    .args(["set-sink-volume", "@DEFAULT_SINK@", &format!("{}%", p)])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            } else if let Some(amixer) = which_bin("amixer") {
                let _ = Command::new(amixer)
                    .args(["set", "Master", &format!("{}%", p)])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        });
    }

    fn toggle_mute(&self) {
        {
            let mut st = self.state.lock().unwrap();
            st.ignoring_vol_watch = true;
            st.vol_muted = !st.vol_muted;
        }
        self.emit_groups(SIG_SYSTEM, 0);
        arm_qt_timer(TIMER_IGNORE_VOL, 400, true);

        queue_control_write(ControlWrite::Toggle, move || {
            if let Some(wpctl) = which_bin("wpctl") {
                let _ = Command::new(wpctl)
                    .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            } else if let Some(pactl) = which_bin("pactl") {
                let _ = Command::new(pactl)
                    .args(["set-sink-mute", "@DEFAULT_SINK@", "toggle"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            } else if let Some(amixer) = which_bin("amixer") {
                let _ = Command::new(amixer)
                    .args(["set", "Master", "toggle"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        });
    }

    fn set_system_brightness(&self, pct: i32) {
        let p = pct.clamp(5, 100);
        let raw_val = {
            let mut st = self.state.lock().unwrap();
            st.bri_pct = p;
            st.ignoring_bri_watch = true;
            (((p as f64) / 100.0) * (st.bri_max as f64)).round() as i32
        };
        self.emit_groups(SIG_SYSTEM, 0);
        arm_qt_timer(TIMER_IGNORE_BRI, 400, true);

        let desktop = self.current_desktop.clone();
        queue_control_write(ControlWrite::Brightness, move || {
            if desktop.contains("kde") || desktop.contains("plasma") {
                if unsafe { qt_set_brightness(true, raw_val) } { return; }
            }
            if desktop.contains("gnome")
                || desktop.contains("ubuntu")
                || desktop.contains("budgie")
            {
                if unsafe { qt_set_brightness(false, p) } { return; }
            }
            if let Some(bctl) = which_bin("brightnessctl") {
                let _ = Command::new(bctl)
                    .args(["set", &format!("{}%", p)])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            } else if let Some(light) = which_bin("light") {
                let _ = Command::new(light)
                    .args(["-S", &p.to_string()])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        });
    }

    fn set_osd_slider_value(&self, pct: i32) {
        let (kind, timeout_ms, use_popup, need_unmute) = {
            let mut st = self.state.lock().unwrap();
            let icon = st.slider_icon.clone();
            let timeout = st.cfg.slider_timeout_ms.max(600);
            let popup = st.osd_popup_active;
            if icon == "brightness" {
                let p = pct.clamp(5, 100);
                st.slider_pct = p;
                st.slider_text = format!("{}%", p);
                ("brightness", timeout, popup, false)
            } else if matches!(icon.as_str(), "volume" | "volume-low" | "mute") {
                let p = pct.clamp(0, 100);
                let unmute = st.vol_muted && p > 0;
                if unmute {
                    st.vol_muted = false;
                }
                st.slider_pct = p;
                st.slider_text = format!("{}%", p);
                st.slider_icon = if p == 0 {
                    "mute".into()
                } else if p < 40 {
                    "volume-low".into()
                } else {
                    "volume".into()
                };
                ("volume", timeout, popup, unmute)
            } else {
                ("", 0, false, false)
            }
        };

        if kind.is_empty() {
            return;
        }
        if use_popup {
            arm_qt_timer(TIMER_OSD_HIDE, timeout_ms, true);
        } else {
            arm_qt_timer(TIMER_COLLAPSE, timeout_ms, true);
        }
        self.emit_groups(SIG_STATE, 0);

        if kind == "brightness" {
            self.set_system_brightness(pct.clamp(5, 100));
        } else if kind == "volume" {
            if need_unmute {
                queue_control_write(ControlWrite::Toggle, move || {
                    if let Some(wpctl) = which_bin("wpctl") {
                        let _ = Command::new(wpctl)
                            .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "0"])
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .status();
                    } else if let Some(pactl) = which_bin("pactl") {
                        let _ = Command::new(pactl)
                            .args(["set-sink-mute", "@DEFAULT_SINK@", "0"])
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .status();
                    }
                });
            }
            self.set_system_volume(pct.clamp(0, 100));
        }
    }

    pub fn show_vol_osd(&self, pct: i32, muted: bool, force_even_if_ignoring: bool) {
        let game_cursor_hidden = self.is_fullscreen_cursor_hidden();
        let mut timeout_ms = 0i32;
        let mut use_popup = false;
        let mut mask = SIG_SYSTEM;
        {
            let mut st = self.state.lock().unwrap();
            if env::var_os("DYNAIS_DEBUG_OSD").is_some() {
                eprintln!(
                    "[osd-vol] pct={} muted={} ignoring={} game_hidden={} mode={} show_osd={} fs_active={}",
                    pct, muted, st.ignoring_vol_watch, game_cursor_hidden, st.mode, st.cfg.show_osd, st.fullscreen_active
                );
            }
            st.vol_pct = pct;
            st.vol_muted = muted;
            if (!st.ignoring_vol_watch || force_even_if_ignoring)
                && !game_cursor_hidden
                && st.mode != "control_center"
                && st.cfg.show_osd
            {
                st.slider_icon = if muted || pct == 0 {
                    "mute".into()
                } else if pct < 50 {
                    "volume-low".into()
                } else {
                    "volume".into()
                };
                st.slider_pct = if muted { 0 } else { pct.clamp(0, 100) };
                st.slider_text = if muted {
                    st.tr.get("silent").cloned().unwrap_or_else(|| "Sessiz".into())
                } else {
                    format!("{}%", pct)
                };
                timeout_ms = st.cfg.slider_timeout_ms.max(600);
                if matches!(st.mode.as_str(), "notification" | "media_expanded") {
                    st.osd_popup_active = true;
                    use_popup = true;
                } else {
                    st.osd_popup_active = false;
                    st.mode = "slider".to_string();
                    st.collapse_timer_running = true;
                }
                mask |= SIG_STATE;
            }
        }
        if timeout_ms > 0 {
            if use_popup {
                arm_qt_timer(TIMER_OSD_HIDE, timeout_ms, true);
            } else {
                arm_qt_timer(TIMER_COLLAPSE, timeout_ms, true);
            }
        }
        self.emit_groups(mask, 0);
    }

    pub fn show_battery_osd(&self, pct: i32, charging: bool) {
        let game_cursor_hidden = self.is_fullscreen_cursor_hidden();
        let p = pct.clamp(0, 100);
        let mut timeout_ms = 0i32;
        let mut use_popup = false;
        let mut mask = SIG_SYSTEM;
        {
            let mut st = self.state.lock().unwrap();
            st.bat_pct = p;
            st.bat_charging = charging;
            if !game_cursor_hidden && st.mode != "control_center" && st.cfg.show_osd {
                st.slider_icon = if charging { "charging".into() } else { "battery".into() };
                st.slider_pct = p;
                st.slider_text = format!("{}%", p);
                timeout_ms = if charging {
                    st.cfg.slider_timeout_ms.max(2400)
                } else {
                    st.cfg.slider_timeout_ms.max(1800)
                };
                if matches!(st.mode.as_str(), "notification" | "media_expanded") {
                    st.osd_popup_active = true;
                    use_popup = true;
                } else {
                    st.osd_popup_active = false;
                    st.mode = "slider".to_string();
                    st.collapse_timer_running = true;
                }
                mask |= SIG_STATE;
            }
        }
        if timeout_ms > 0 {
            if use_popup {
                arm_qt_timer(TIMER_OSD_HIDE, timeout_ms, true);
            } else {
                arm_qt_timer(TIMER_COLLAPSE, timeout_ms, true);
            }
        }
        self.emit_groups(mask, 0);
    }

    pub fn show_bri_osd(&self, raw_or_pct: i32, is_raw_kde: bool) {
        let game_cursor_hidden = self.is_fullscreen_cursor_hidden();
        let mut timeout_ms = 0i32;
        let mut use_popup = false;
        let mut mask = SIG_SYSTEM;
        {
            let mut st = self.state.lock().unwrap();
            let pct = if is_raw_kde {
                let mx = st.bri_max.max(1) as f64;
                (((raw_or_pct as f64) / mx) * 100.0).round() as i32
            } else {
                raw_or_pct
            }
            .clamp(0, 100);
            if env::var_os("DYNAIS_DEBUG_OSD").is_some() {
                eprintln!(
                    "[osd-bri] raw={} pct={} ignoring={} game_hidden={} mode={} show_osd={} fs_active={}",
                    raw_or_pct, pct, st.ignoring_bri_watch, game_cursor_hidden, st.mode, st.cfg.show_osd, st.fullscreen_active
                );
            }
            st.bri_pct = pct;
            if !st.ignoring_bri_watch && !game_cursor_hidden && st.mode != "control_center" && st.cfg.show_osd {
                st.slider_icon = "brightness".to_string();
                st.slider_pct = pct;
                st.slider_text = format!("{}%", pct);
                timeout_ms = st.cfg.slider_timeout_ms.max(600);
                if matches!(st.mode.as_str(), "notification" | "media_expanded") {
                    st.osd_popup_active = true;
                    use_popup = true;
                } else {
                    st.osd_popup_active = false;
                    st.mode = "slider".to_string();
                    st.collapse_timer_running = true;
                }
                mask |= SIG_STATE;
            }
        }
        if timeout_ms > 0 {
            if use_popup {
                arm_qt_timer(TIMER_OSD_HIDE, timeout_ms, true);
            } else {
                arm_qt_timer(TIMER_COLLAPSE, timeout_ms, true);
            }
        }
        self.emit_groups(mask, 0);
    }

    pub fn handle_ipc_command(self: &Arc<Self>, kind: &str, arg1: &str, arg2: &str) {
        match kind {
            "toggle" => {
                stop_qt_timer(TIMER_COLLAPSE);
                {
                    let mut st = self.state.lock().unwrap();
                    st.collapse_timer_running = false;
                    st.osd_popup_active = false;
                    st.mode = if st.mode == "hidden" {
                        "idle".to_string()
                    } else {
                        "hidden".to_string()
                    };
                }
                self.emit_groups(SIG_STATE, 0);
            }
            "volume" => {
                let pct = arg1.parse::<i32>().unwrap_or(75).clamp(0, 100);
                let (timeout_ms, use_popup) = {
                    let mut st = self.state.lock().unwrap();
                    st.slider_icon = if pct == 0 {
                        "mute".into()
                    } else if pct < 50 {
                        "volume-low".into()
                    } else {
                        "volume".into()
                    };
                    st.slider_pct = pct;
                    st.slider_text = format!("{}%", pct);
                    let to = st.cfg.slider_timeout_ms.max(600);
                    if matches!(st.mode.as_str(), "notification" | "media_expanded") {
                        st.osd_popup_active = true;
                        (to, true)
                    } else {
                        st.osd_popup_active = false;
                        st.mode = "slider".to_string();
                        st.collapse_timer_running = true;
                        (to, false)
                    }
                };
                if use_popup {
                    arm_qt_timer(TIMER_OSD_HIDE, timeout_ms, true);
                } else {
                    arm_qt_timer(TIMER_COLLAPSE, timeout_ms, true);
                }
                self.emit_groups(SIG_STATE, 0);
            }
            "brightness" => {
                let pct = arg1.parse::<i32>().unwrap_or(80).clamp(0, 100);
                let (timeout_ms, use_popup) = {
                    let mut st = self.state.lock().unwrap();
                    st.slider_icon = "brightness".to_string();
                    st.slider_pct = pct;
                    st.slider_text = format!("{}%", pct);
                    let to = st.cfg.slider_timeout_ms.max(600);
                    if matches!(st.mode.as_str(), "notification" | "media_expanded") {
                        st.osd_popup_active = true;
                        (to, true)
                    } else {
                        st.osd_popup_active = false;
                        st.mode = "slider".to_string();
                        st.collapse_timer_running = true;
                        (to, false)
                    }
                };
                if use_popup {
                    arm_qt_timer(TIMER_OSD_HIDE, timeout_ms, true);
                } else {
                    arm_qt_timer(TIMER_COLLAPSE, timeout_ms, true);
                }
                self.emit_groups(SIG_STATE, 0);
            }
            "battery" => {
                let pct = arg1.parse::<i32>().unwrap_or(90).clamp(0, 100);
                let charging = arg2.eq_ignore_ascii_case("charging");
                let (timeout_ms, use_popup) = {
                    let mut st = self.state.lock().unwrap();
                    st.slider_icon = if charging { "charging".into() } else { "battery".into() };
                    st.slider_pct = pct;
                    st.slider_text = format!("{}%", pct);
                    let to = if charging {
                        st.cfg.slider_timeout_ms.max(2400)
                    } else {
                        st.cfg.slider_timeout_ms.max(1600)
                    };
                    if matches!(st.mode.as_str(), "notification" | "media_expanded") {
                        st.osd_popup_active = true;
                        (to, true)
                    } else {
                        st.osd_popup_active = false;
                        st.mode = "slider".to_string();
                        st.collapse_timer_running = true;
                        (to, false)
                    }
                };
                if use_popup {
                    arm_qt_timer(TIMER_OSD_HIDE, timeout_ms, true);
                } else {
                    arm_qt_timer(TIMER_COLLAPSE, timeout_ms, true);
                }
                self.emit_groups(SIG_STATE, 0);
            }
            "dnd_glow" => {
                {
                    let mut st = self.state.lock().unwrap();
                    let c1 = if arg1.starts_with('#') && arg1.len() >= 4 {
                        arg1.to_string()
                    } else {
                        st.cfg.accent_color.clone()
                    };
                    let c2 = if arg2.starts_with('#') && arg2.len() >= 4 {
                        arg2.to_string()
                    } else {
                        "#f38ba8".to_string()
                    };
                    st.dnd_glow_color1 = c1;
                    st.dnd_glow_color2 = c2;
                }
                self.emit_groups(SIG_STATE | SIG_DND_GLOW, 0);
            }
            "search" => {
                self.open_search_popup(arg1);
            }
            "open_tab" => {
                self.open_cc_tab(arg1);
            }
            "notify" => {
                let (timeout_ms, emit_glow) = {
                    let mut st = self.state.lock().unwrap();
                    st.record_notification(arg1, arg2, "", 0, &[], "", arg1, false);
                    let glow = st.cfg.dnd_glow_effect != "none";
                    if glow {
                        st.dnd_glow_color1 = st.cfg.accent_color.clone();
                        st.dnd_glow_color2 = "#cba6f7".to_string();
                    }
                    if !st.can_show_notification_popup() {
                        (0, glow)
                    } else {
                        st.notif_title = arg1.to_string();
                        st.notif_body = arg2.to_string();
                        st.notif_icon_url.clear();
                        st.notif_dbus_id = 0;
                        st.notif_actions.clear();
                        st.notif_desktop_entry.clear();
                        st.notif_app_name = arg1.to_string();
                        st.notif_has_default = false;
                        st.mode = "notification".to_string();
                        st.collapse_timer_running = true;
                        (st.cfg.notification_timeout_ms.max(1000), glow)
                    }
                };
                if timeout_ms > 0 {
                    arm_qt_timer(TIMER_COLLAPSE, timeout_ms, true);
                }
                let mut mask = SIG_NOTIF_HISTORY | SIG_STATE;
                if emit_glow {
                    mask |= SIG_DND_GLOW;
                }
                self.emit_groups(mask, 0);
            }
            _ => {}
        }
    }

    fn toggle_wifi(self: &Arc<Self>) {
        let (on, sub) = {
            let mut st = self.state.lock().unwrap();
            st.wifi_on = !st.wifi_on;
            if !st.wifi_on {
                st.wifi_ssid.clear();
                st.wifi_signal_pct = 0;
            }
            (st.wifi_on, st.cc_sub_menu.clone())
        };
        self.emit_groups(SIG_SYSTEM, 0);
        if let Some(nmcli) = which_bin("nmcli") {
            let _ = Command::new(nmcli)
                .args(["radio", "wifi", if on { "on" } else { "off" }])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn_background();
        } else if let Some(rfkill) = which_bin("rfkill") {
            let _ = Command::new(rfkill)
                .args([if on { "unblock" } else { "block" }, "wifi"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn_background();
        }
        if on {
            let eng = Arc::clone(self);
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(1800));
                if sub == "wifi" {
                    eng.scan_wifi(false);
                } else {
                    eng.refresh_system_controls();
                }
            });
        }
    }

    fn toggle_bluetooth(self: &Arc<Self>) {
        let (on, sub) = {
            let mut st = self.state.lock().unwrap();
            if !st.bt_present { return; }
            st.bt_on = !st.bt_on;
            if !st.bt_on {
                st.bt_connected_count = 0;
                st.bt_connected_name.clear();
                st.bt_battery_pct = -1;
            }
            (st.bt_on, st.cc_sub_menu.clone())
        };
        self.emit_groups(SIG_SYSTEM, 0);
        if let Some(rfkill) = which_bin("rfkill") {
            let _ = Command::new(rfkill)
                .args([if on { "unblock" } else { "block" }, "bluetooth"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn_background();
        } else if let Some(btctl) = which_bin("bluetoothctl") {
            let _ = Command::new(btctl)
                .args(["power", if on { "on" } else { "off" }])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn_background();
        }
        if on {
            let eng = Arc::clone(self);
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(1200));
                if sub == "bluetooth" {
                    eng.scan_bluetooth(true);
                } else {
                    eng.refresh_system_controls();
                }
            });
        }
    }

    fn toggle_dark_theme(&self) {
        let dark = {
            let mut st = self.state.lock().unwrap();
            st.dark_theme = !st.dark_theme;
            st.dark_theme
        };
        self.emit_groups(SIG_SYSTEM, 0);
        if let Some(p_bin) = which_bin("plasma-apply-colorscheme") {
            let _ = Command::new(p_bin)
                .arg(if dark { "BreezeDark" } else { "BreezeLight" })
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn_background();
        } else if let Some(gs) = which_bin("gsettings") {
            let _ = Command::new(gs)
                .args([
                    "set",
                    "org.gnome.desktop.interface",
                    "color-scheme",
                    if dark { "prefer-dark" } else { "default" },
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn_background();
        }
    }

    fn toggle_hotspot(self: &Arc<Self>) {
        let on = {
            let st = self.state.lock().unwrap();
            !st.hotspot_on
        };
        if on {
            let (ssid, pass) = {
                let st = self.state.lock().unwrap();
                (st.hotspot_ssid.clone(), st.hotspot_password.clone())
            };
            self.start_hotspot_with_config(&ssid, &pass);
        } else {
            self.stop_hotspot();
        }
    }

    fn refresh_hotspot_config(self: &Arc<Self>) {
        let eng = Arc::clone(self);
        thread::spawn(move || {
            let Some(nmcli) = which_bin("nmcli") else {
                return;
            };
            let mut active = false;
            if let Ok(out) = cmd_c(&nmcli)
                .args(["-t", "-f", "NAME,TYPE", "connection", "show", "--active"])
                .stderr(Stdio::null())
                .output()
            {
                active = String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .any(|l| l.starts_with("Hotspot:"));
            }
            let mut ssid = String::new();
            let mut psk = String::new();
            if let Ok(out) = cmd_c(&nmcli)
                .args([
                    "-s",
                    "-g",
                    "802-11-wireless.ssid,802-11-wireless-security.psk",
                    "connection",
                    "show",
                    "Hotspot",
                ])
                .stderr(Stdio::null())
                .output()
            {
                if out.status.success() {
                    let lines: Vec<String> = String::from_utf8_lossy(&out.stdout)
                        .lines()
                        .map(|l| l.trim().to_string())
                        .collect();
                    if let Some(s) = lines.first() {
                        if !s.is_empty() {
                            ssid = s.clone();
                        }
                    }
                    if let Some(p) = lines.get(1) {
                        if !p.is_empty() {
                            psk = p.clone();
                        }
                    }
                }
            }
            {
                let mut st = eng.state.lock().unwrap();
                st.hotspot_on = active;
                if !ssid.is_empty() {
                    st.hotspot_ssid = ssid;
                } else if st.hotspot_ssid.trim().is_empty() {
                    st.hotspot_ssid = "DynaIS-Hotspot".to_string();
                }
                if !psk.is_empty() {
                    st.hotspot_password = psk;
                }
            }
            eng.emit_groups(SIG_SYSTEM, 0);
        });
    }

    fn start_hotspot_with_config(self: &Arc<Self>, raw_ssid: &str, raw_password: &str) {
        let clean_ssid = {
            let t = raw_ssid.trim();
            if t.is_empty() { "DynaIS-Hotspot".to_string() } else { t.to_string() }
        };
        let clean_pass = raw_password.trim().to_string();
        if !clean_pass.is_empty() && clean_pass.chars().count() < 8 {
            {
                let mut st = self.state.lock().unwrap();
                st.hotspot_ssid = clean_ssid;
                st.hotspot_password = clean_pass;
                st.hotspot_error = "hotspot_pass_short";
            }
            self.emit_groups(SIG_SYSTEM, 0);
            return;
        }
        {
            let mut st = self.state.lock().unwrap();
            st.hotspot_ssid = clean_ssid.clone();
            st.hotspot_password = clean_pass.clone();
            st.hotspot_error = "";
            st.hotspot_busy = true;
        }
        self.emit_groups(SIG_SYSTEM, 0);
        let eng = Arc::clone(self);
        thread::spawn(move || {
            let Some(nmcli) = which_bin("nmcli") else {
                {
                    let mut st = eng.state.lock().unwrap();
                    st.hotspot_busy = false;
                    st.hotspot_on = false;
                    st.hotspot_error = "hotspot_err_no_nmcli";
                }
                eng.emit_groups(SIG_SYSTEM, 0);
                return;
            };
            let _ = cmd_c(&nmcli)
                .args(["connection", "down", "Hotspot"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            let mut args = vec![
                "device".to_string(),
                "wifi".to_string(),
                "hotspot".to_string(),
                "ssid".to_string(),
                clean_ssid.clone(),
            ];
            if !clean_pass.is_empty() {
                args.push("password".to_string());
                args.push(clean_pass.clone());
            }
            let ok = cmd_c(&nmcli)
                .args(&args)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            let mut resolved_pass = clean_pass;
            if ok && resolved_pass.is_empty() {
                if let Ok(out) = cmd_c(&nmcli)
                    .args(["-s", "-g", "802-11-wireless-security.psk", "connection", "show", "Hotspot"])
                    .stderr(Stdio::null())
                    .output()
                {
                    let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !p.is_empty() {
                        resolved_pass = p;
                    }
                }
            }
            {
                let mut st = eng.state.lock().unwrap();
                st.hotspot_busy = false;
                st.hotspot_on = ok;
                st.hotspot_password = resolved_pass;
                st.hotspot_error = if ok { "" } else { "hotspot_err_failed" };
            }
            eng.emit_groups(SIG_SYSTEM, 0);
        });
    }

    fn stop_hotspot(self: &Arc<Self>) {
        {
            let mut st = self.state.lock().unwrap();
            st.hotspot_busy = true;
            st.hotspot_error = "";
        }
        self.emit_groups(SIG_SYSTEM, 0);
        let eng = Arc::clone(self);
        thread::spawn(move || {
            if let Some(nmcli) = which_bin("nmcli") {
                let _ = cmd_c(&nmcli)
                    .args(["connection", "down", "Hotspot"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
            {
                let mut st = eng.state.lock().unwrap();
                st.hotspot_on = false;
                st.hotspot_busy = false;
            }
            eng.emit_groups(SIG_SYSTEM, 0);
        });
    }

    fn toggle_nightlight(&self) {
        let on = {
            let mut st = self.state.lock().unwrap();
            st.nightlight_on = !st.nightlight_on;
            st.nightlight_on
        };
        self.emit_groups(SIG_SYSTEM, 0);
        let de = self.current_desktop.clone();
        thread::spawn(move || {
            if de.contains("kde") || de.contains("plasma") {
                if unsafe { qt_kde_nightlight_preview(on) } {
                    return;
                }
            }
            if de.contains("gnome") || de.contains("cosmic") || de.contains("budgie") || de.contains("unity") {
                if let Some(gs) = which_bin("gsettings") {
                    let _ = Command::new(gs)
                        .args([
                            "set",
                            "org.gnome.settings-daemon.plugins.color",
                            "night-light-enabled",
                            if on { "true" } else { "false" },
                        ])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                    return;
                }
            }
            if de.contains("cinnamon") {
                if let Some(gs) = which_bin("gsettings") {
                    let _ = Command::new(gs)
                        .args([
                            "set",
                            "org.cinnamon.settings-daemon.plugins.color",
                            "night-light-enabled",
                            if on { "true" } else { "false" },
                        ])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                    return;
                }
            }
            if let Some(wls) = which_bin("wlsunset") {
                if on {
                    let _ = Command::new(wls)
                        .args(["-t", "4000", "-T", "4001"])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn_background();
                } else {
                    let _ = Command::new("pkill").args(["-x", "wlsunset"]).status();
                }
            } else if let Some(gstep) = which_bin("gammastep") {
                let _ = Command::new(gstep)
                    .args(if on { &["-O", "4000"][..] } else { &["-x"][..] })
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            } else if let Some(rshift) = which_bin("redshift") {
                let _ = Command::new(rshift)
                    .args(if on { &["-O", "4000"][..] } else { &["-x"][..] })
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            } else if let Some(hs) = which_bin("hyprsunset") {
                if on {
                    let _ = Command::new(hs)
                        .args(["-t", "4000"])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn_background();
                } else {
                    let _ = Command::new("pkill").args(["-x", "hyprsunset"]).status();
                }
            }
        });
    }

    fn toggle_airplane(&self) {
        let on = {
            let mut st = self.state.lock().unwrap();
            st.airplane_on = !st.airplane_on;
            st.wifi_on = st.adapters.wifi && !st.airplane_on;
            st.bt_on = st.bt_present && !st.airplane_on;
            st.airplane_on
        };
        self.emit_groups(SIG_SYSTEM, 0);
        thread::spawn(move || {
            if on {
                if let Some(nmcli) = which_bin("nmcli") {
                    let _ = Command::new(nmcli).args(["radio", "all", "off"]).status();
                }
                if let Some(rfkill) = which_bin("rfkill") {
                    let _ = Command::new(rfkill).args(["block", "all"]).status();
                }
            } else {
                if let Some(rfkill) = which_bin("rfkill") {
                    let _ = Command::new(rfkill).args(["unblock", "all"]).status();
                }
                if let Some(nmcli) = which_bin("nmcli") {
                    let _ = Command::new(nmcli).args(["radio", "all", "on"]).status();
                }
            }
        });
    }

    fn toggle_dnd(self: &Arc<Self>) {
        let target = {
            let mut st = self.state.lock().unwrap();
            st.dnd_until = None;
            st.dnd_remaining_min = 0;
            !st.dnd_on
        };
        self.set_dnd_enabled(target);
    }

    fn set_dnd_timer(self: &Arc<Self>, minutes: i32) {
        {
            let mut st = self.state.lock().unwrap();
            if minutes > 0 {
                st.dnd_until = Some(Instant::now() + Duration::from_secs(minutes as u64 * 60));
                st.dnd_remaining_min = minutes;
            } else {
                st.dnd_until = None;
                st.dnd_remaining_min = 0;
            }
        }
        self.set_dnd_enabled(true);
    }

    fn set_dnd_glow_effect(self: &Arc<Self>, effect: &str) {
        let valid = matches!(
            effect,
            "breathe_inner" | "breathe_edge" | "orbit" | "wave_inner" | "shimmer_inner" | "shimmer_edge" | "none"
        );
        if !valid {
            return;
        }
        let preview = {
            let mut st = self.state.lock().unwrap();
            st.cfg.dnd_glow_effect = effect.to_string();
            let _ = save_config(&st.cfg);
            if effect != "none" {
                st.dnd_glow_color1 = st.cfg.accent_color.clone();
                st.dnd_glow_color2 = "#f38ba8".to_string();
                true
            } else {
                false
            }
        };
        if preview {
            self.emit_groups(SIG_CONFIG | SIG_STATE | SIG_DND_GLOW, 0);
        } else {
            self.emit_groups(SIG_CONFIG, 0);
        }
    }

    fn preview_dnd_glow(&self) {
        {
            let mut st = self.state.lock().unwrap();
            st.dnd_glow_color1 = st.cfg.accent_color.clone();
            st.dnd_glow_color2 = "#f38ba8".to_string();
        }
        self.emit_groups(SIG_STATE | SIG_DND_GLOW, 0);
    }

    fn set_dnd_enabled(self: &Arc<Self>, on: bool) {
        let prev_cookie = {
            let mut st = self.state.lock().unwrap();
            st.dnd_on = on;
            if !on {
                st.dnd_until = None;
                st.dnd_remaining_min = 0;
            }
            st.dnd_cookie
        };
        self.emit_groups(SIG_SYSTEM, 0);
        let de = self.current_desktop.clone();
        let eng = Arc::clone(self);
        thread::spawn(move || {
            if de.contains("gnome") || de.contains("unity") || de.contains("budgie") || de.contains("cosmic") {
                if let Some(gs) = which_bin("gsettings") {
                    let _ = Command::new(gs)
                        .args([
                            "set",
                            "org.gnome.desktop.notifications",
                            "show-banners",
                            if on { "false" } else { "true" },
                        ])
                        .status();
                    return;
                }
            }
            if de.contains("cinnamon") {
                if let Some(gs) = which_bin("gsettings") {
                    let _ = Command::new(gs)
                        .args([
                            "set",
                            "org.cinnamon.desktop.notifications",
                            "display-notifications",
                            if on { "false" } else { "true" },
                        ])
                        .status();
                    return;
                }
            }
            if !(de.contains("kde") || de.contains("plasma")) {
                if let Some(dunst) = which_bin("dunstctl") {
                    let _ = Command::new(dunst)
                        .args(["set-paused", if on { "true" } else { "false" }])
                        .status();
                    return;
                }
                if let Some(mako) = which_bin("makoctl") {
                    let _ = Command::new(mako)
                        .args(["mode", if on { "-a" } else { "-r" }, "do-not-disturb"])
                        .status();
                    return;
                }
            }
            let reason = CString::new("Rahatsız Etme Modu").unwrap();
            let cookie = unsafe { qt_notif_inhibit(on, prev_cookie, reason.as_ptr()) };
            eng.state.lock().unwrap().dnd_cookie = cookie;
            if cookie == 0 && on {
                if let Some(swaync) = which_bin("swaync-client") {
                    let _ = Command::new(swaync).arg("-d").status();
                }
            } else if !on {
                if let Some(swaync) = which_bin("swaync-client") {
                    let _ = Command::new(swaync).arg("-df").status();
                }
            }
        });
    }

    pub fn refresh_audio_devices(self: &Arc<Self>) {
        {
            let mut st = self.state.lock().unwrap();
            st.audio_scanning = true;
        }
        self.emit_groups(SIG_AUDIO_DEVICES, 0);
        let eng = Arc::clone(self);
        thread::spawn(move || {
            let (outputs, inputs, mic_pct, mic_muted) = collect_audio_devices();
            let (vol_pct, vol_muted) = get_system_volume();
            {
                let mut st = eng.state.lock().unwrap();
                st.audio_outputs = if st.mode == "control_center" { outputs } else { Vec::new() };
                st.audio_inputs = if st.mode == "control_center" { inputs } else { Vec::new() };
                st.mic_pct = mic_pct;
                st.mic_muted = mic_muted;
                st.vol_pct = vol_pct;
                st.vol_muted = vol_muted;
                st.audio_scanning = false;
            }
            eng.emit_groups(SIG_AUDIO_DEVICES | SIG_SYSTEM, 0);
        });
    }

    fn set_default_audio_output(self: &Arc<Self>, name: &str) {
        let sink = name.trim().to_string();
        if sink.is_empty() {
            return;
        }
        let eng = Arc::clone(self);
        thread::spawn(move || {
            if let Some(pactl) = which_bin("pactl") {
                let _ = cmd_c(&pactl)
                    .args(["set-default-sink", &sink])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                // Move all active playback streams to the newly selected output
                if let Ok(out) = cmd_c(&pactl)
                    .args(["list", "short", "sink-inputs"])
                    .stderr(Stdio::null())
                    .output()
                {
                    let txt = String::from_utf8_lossy(&out.stdout);
                    for line in txt.lines() {
                        if let Some(id) = line.split_whitespace().next() {
                            if id.chars().all(|c| c.is_ascii_digit()) {
                                let _ = cmd_c(&pactl)
                                    .args(["move-sink-input", id, &sink])
                                    .stdout(Stdio::null())
                                    .stderr(Stdio::null())
                                    .status();
                            }
                        }
                    }
                }
            }
            eng.refresh_audio_devices();
        });
    }

    fn set_default_audio_input(self: &Arc<Self>, name: &str) {
        let source = name.trim().to_string();
        if source.is_empty() {
            return;
        }
        let eng = Arc::clone(self);
        thread::spawn(move || {
            if let Some(pactl) = which_bin("pactl") {
                let _ = cmd_c(&pactl)
                    .args(["set-default-source", &source])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                // Move all active recording streams to the newly selected input
                if let Ok(out) = cmd_c(&pactl)
                    .args(["list", "short", "source-outputs"])
                    .stderr(Stdio::null())
                    .output()
                {
                    let txt = String::from_utf8_lossy(&out.stdout);
                    for line in txt.lines() {
                        if let Some(id) = line.split_whitespace().next() {
                            if id.chars().all(|c| c.is_ascii_digit()) {
                                let _ = cmd_c(&pactl)
                                    .args(["move-source-output", id, &source])
                                    .stdout(Stdio::null())
                                    .stderr(Stdio::null())
                                    .status();
                            }
                        }
                    }
                }
            }
            eng.refresh_audio_devices();
        });
    }

    fn set_mic_volume(&self, pct: i32) {
        let p = pct.clamp(0, 100);
        {
            let mut st = self.state.lock().unwrap();
            st.mic_pct = p;
            if p > 0 {
                st.mic_muted = false;
            }
        }
        self.emit_groups(SIG_AUDIO_DEVICES, 0);
        queue_control_write(ControlWrite::Microphone, move || {
            if let Some(wpctl) = which_bin("wpctl") {
                let _ = cmd_c(&wpctl)
                    .args(["set-mute", "@DEFAULT_AUDIO_SOURCE@", "0"])
                    .status();
                let _ = cmd_c(&wpctl)
                    .args(["set-volume", "@DEFAULT_AUDIO_SOURCE@", &format!("{}%", p)])
                    .status();
            } else if let Some(pactl) = which_bin("pactl") {
                let _ = cmd_c(&pactl)
                    .args(["set-source-mute", "@DEFAULT_SOURCE@", "0"])
                    .status();
                let _ = cmd_c(&pactl)
                    .args(["set-source-volume", "@DEFAULT_SOURCE@", &format!("{}%", p)])
                    .status();
            }
        });
    }

    fn toggle_mic_mute(&self) {
        let muted = {
            let mut st = self.state.lock().unwrap();
            st.mic_muted = !st.mic_muted;
            st.mic_muted
        };
        self.emit_groups(SIG_AUDIO_DEVICES, 0);
        queue_control_write(ControlWrite::Toggle, move || {
            if let Some(wpctl) = which_bin("wpctl") {
                let _ = cmd_c(&wpctl)
                    .args([
                        "set-mute",
                        "@DEFAULT_AUDIO_SOURCE@",
                        if muted { "1" } else { "0" },
                    ])
                    .status();
            } else if let Some(pactl) = which_bin("pactl") {
                let _ = cmd_c(&pactl)
                    .args([
                        "set-source-mute",
                        "@DEFAULT_SOURCE@",
                        if muted { "1" } else { "0" },
                    ])
                    .status();
            }
        });
    }

    pub fn refresh_system_controls(self: &Arc<Self>) {
        {
            let mut st = self.state.lock().unwrap();
            if st.sys_refresh_busy {
                return;
            }
            st.sys_refresh_busy = true;
        }
        let eng = Arc::clone(self);
        thread::spawn(move || {
            let (vol, muted) = get_system_volume();

            let mut cur_b = 0i32;
            let mut max_b = 0i32;
            let mut bri_opt = None;
            if unsafe { qt_kde_get_brightness(&mut cur_b, &mut max_b) } && max_b > 0 {
                let pct = (((cur_b as f64) / (max_b as f64)) * 100.0).round() as i32;
                bri_opt = Some((pct.clamp(5, 100), max_b));
            } else if let Some((pct, mx)) = read_sysfs_backlight() {
                bri_opt = Some((pct, mx));
            } else if let Some(bctl) = which_bin("brightnessctl") {
                if let (Ok(g_out), Ok(m_out)) = (
                    Command::new(&bctl).arg("g").stderr(Stdio::null()).output(),
                    Command::new(&bctl).arg("m").stderr(Stdio::null()).output(),
                ) {
                    if let (Ok(c), Ok(m)) = (
                        String::from_utf8_lossy(&g_out.stdout).trim().parse::<i32>(),
                        String::from_utf8_lossy(&m_out.stdout).trim().parse::<i32>(),
                    ) {
                        if m > 0 {
                            bri_opt = Some(((((c as f64) / (m as f64)) * 100.0).round() as i32, m));
                        }
                    }
                }
            }

            let (wifi_on, wifi_ssid, wifi_sig) = query_wifi_status();

            let adapters = crate::network::Adapters::read();
            let bt_radio = crate::network::radio_state("bluetooth");
            let bt_present = bt_radio.is_some() || fs::read_dir("/sys/class/bluetooth")
                .is_ok_and(|mut entries| entries.any(|e| e.is_ok_and(|e| e.file_name().to_string_lossy().starts_with("hci"))));
            let bt_on = bt_present && bt_radio.unwrap_or(true);
            let wifi_on = wifi_on && adapters.wifi;
            let (bt_cnt, bt_name, bt_bat) = if bt_on {
                let devs = Self::collect_bluez_devices();
                summarize_bt_connected(&devs)
            } else {
                (0, String::new(), -1)
            };

            let mut hotspot_on = false;
            if let Some(nmcli) = which_bin("nmcli") {
                if let Ok(out) = cmd_c(nmcli)
                    .args(["-t", "-f", "NAME", "connection", "show", "--active"])
                    .stderr(Stdio::null())
                    .output()
                {
                    hotspot_on = String::from_utf8_lossy(&out.stdout)
                        .lines()
                        .any(|l| l.trim().eq_ignore_ascii_case("hotspot"));
                }
            }

            let pwr_prof = query_power_profile();

            {
                let mut st = eng.state.lock().unwrap();
                st.vol_pct = vol;
                st.vol_muted = muted;
                if let Some((bp, bm)) = bri_opt {
                    st.bri_pct = bp;
                    st.bri_max = bm;
                }
                st.airplane_on = (adapters.wifi || bt_present) && !wifi_on && !bt_on;
                st.adapters = adapters;
                st.bt_present = bt_present;
                st.wifi_on = wifi_on;
                st.wifi_ssid = wifi_ssid;
                st.wifi_signal_pct = wifi_sig;
                st.bt_on = bt_on;
                st.bt_connected_count = bt_cnt;
                st.bt_connected_name = bt_name;
                st.bt_battery_pct = bt_bat;
                st.hotspot_on = hotspot_on;
                st.power_profile = pwr_prof;
                let (b, bc, c, r) = read_sys_metrics(&mut st.prev_cpu);
                st.bat_pct = b;
                st.bat_charging = bc;
                st.cpu_pct = c;
                st.ram_pct = r;
                st.sys_refresh_busy = false;
            }
            eng.emit_groups(SIG_SYSTEM, 0);
        });
    }

    fn check_timed_toggles(self: &Arc<Self>) {
        let now = Instant::now();
        let (disable_dnd, disable_caf, changed) = {
            let mut st = self.state.lock().unwrap();
            let mut dnd_off = false;
            let mut caf_off = false;
            let mut dirty = false;

            if st.dnd_on {
                if let Some(end) = st.dnd_until {
                    if now >= end {
                        st.dnd_until = None;
                        st.dnd_remaining_min = 0;
                        dnd_off = true;
                        dirty = true;
                    } else {
                        let rem = (((end - now).as_secs() + 59) / 60).max(1) as i32;
                        if rem != st.dnd_remaining_min {
                            st.dnd_remaining_min = rem;
                            dirty = true;
                        }
                    }
                }
            }
            if st.caffeine_on {
                if let Some(end) = st.caffeine_until {
                    if now >= end {
                        st.caffeine_until = None;
                        st.caffeine_remaining_min = 0;
                        caf_off = true;
                        dirty = true;
                    } else {
                        let rem = (((end - now).as_secs() + 59) / 60).max(1) as i32;
                        if rem != st.caffeine_remaining_min {
                            st.caffeine_remaining_min = rem;
                            dirty = true;
                        }
                    }
                }
            }
            (dnd_off, caf_off, dirty)
        };
        if disable_dnd {
            self.set_dnd_enabled(false);
        }
        if disable_caf {
            self.set_caffeine_enabled(false);
        }
        if changed && !disable_dnd && !disable_caf {
            self.emit_groups(SIG_SYSTEM, 0);
        }
    }

    fn toggle_caffeine(self: &Arc<Self>) {
        let target = {
            let mut st = self.state.lock().unwrap();
            st.caffeine_until = None;
            st.caffeine_remaining_min = 0;
            !st.caffeine_on
        };
        self.set_caffeine_enabled(target);
    }

    fn set_caffeine_timer(self: &Arc<Self>, minutes: i32) {
        {
            let mut st = self.state.lock().unwrap();
            if minutes > 0 {
                st.caffeine_until = Some(Instant::now() + Duration::from_secs(minutes as u64 * 60));
                st.caffeine_remaining_min = minutes;
            } else {
                st.caffeine_until = None;
                st.caffeine_remaining_min = 0;
            }
        }
        self.set_caffeine_enabled(true);
    }

    fn set_caffeine_enabled(self: &Arc<Self>, on: bool) {
        let prev_cookie = {
            let mut st = self.state.lock().unwrap();
            st.caffeine_on = on;
            if !on {
                st.caffeine_until = None;
                st.caffeine_remaining_min = 0;
                if let Some(mut child) = st.caffeine_proc.take() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
            st.caffeine_cookie
        };
        self.emit_groups(SIG_SYSTEM, 0);
        let eng = Arc::clone(self);
        thread::spawn(move || {
            let cookie = unsafe { qt_screensaver_inhibit(on, prev_cookie) };
            let mut fallback_child = None;
            if on && cookie == 0 {
                if let Some(sd_inh) = which_bin("systemd-inhibit") {
                    let mut c = Command::new(sd_inh);
                    c.args([
                        "--what=idle:sleep",
                        "--who=DynaIS",
                        "--why=DynaIS Keep Awake",
                        "sleep",
                        "infinity",
                    ])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                    unsafe {
                        use std::os::unix::process::CommandExt;
                        c.pre_exec(|| {
                            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                            Ok(())
                        });
                    }
                    fallback_child = c.spawn().ok();
                }
                if env::var_os("WAYLAND_DISPLAY").is_none() {
                    if let Some(xset) = which_bin("xset") {
                        let _ = Command::new(xset)
                            .args(["s", "off", "-dpms"])
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .status();
                    }
                }
            } else if !on && env::var_os("WAYLAND_DISPLAY").is_none() {
                if let Some(xset) = which_bin("xset") {
                    let _ = Command::new(xset)
                        .args(["s", "on", "+dpms"])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                }
            }
            let mut st = eng.state.lock().unwrap();
            if st.caffeine_on == on {
                st.caffeine_cookie = cookie;
                if let Some(ch) = fallback_child {
                    st.caffeine_proc = Some(ch);
                }
            } else if let Some(mut ch) = fallback_child {
                let _ = ch.kill();
                let _ = ch.wait();
            }
        });
    }

    fn cycle_power_profile(self: &Arc<Self>) {
        let next = {
            let st = self.state.lock().unwrap();
            match st.power_profile.as_str() {
                "power-saver" => "balanced",
                "balanced" => "performance",
                "performance" => "power-saver",
                _ => "balanced",
            }
        };
        self.set_power_profile(next);
    }

    fn set_power_profile(self: &Arc<Self>, profile: &str) {
        if !matches!(profile, "power-saver" | "balanced" | "performance") {
            return;
        }
        let target = profile.to_string();
        {
            let mut st = self.state.lock().unwrap();
            st.power_profile = target.clone();
        }
        self.emit_groups(SIG_SYSTEM, 0);
        let eng = Arc::clone(self);
        thread::spawn(move || {
            apply_power_profile(&target);
            let actual = query_power_profile();
            let changed = {
                let mut st = eng.state.lock().unwrap();
                if st.power_profile != actual {
                    st.power_profile = actual;
                    true
                } else {
                    false
                }
            };
            if changed {
                eng.emit_groups(SIG_SYSTEM, 0);
            }
        });
    }

    pub fn refresh_displays(self: &Arc<Self>) {
        {
            let mut st = self.state.lock().unwrap();
            if st.display_scanning || st.display_revert_snap.is_some() {
                return;
            }
            st.display_scanning = true;
        }
        self.emit_groups(SIG_DISPLAY_LIST, 0);
        let eng = Arc::clone(self);
        thread::spawn(move || {
            let outs = crate::display::collect_displays_json();
            {
                let mut st = eng.state.lock().unwrap();
                st.display_outputs = if st.mode == "control_center" || st.display_confirm_sec > 0 { outs } else { Vec::new() };
                st.display_scanning = false;
            }
            eng.emit_groups(SIG_DISPLAY_LIST, 0);
        });
    }

    fn apply_display_config(
        self: &Arc<Self>,
        backend: &str,
        output_name: &str,
        res_wh: &str,
        hz: f64,
        mode_id: &str,
        rotation: &str,
    ) {
        let previous = {
            let st = self.state.lock().unwrap();
            let Some(out) = st.display_outputs.iter().find(|o| o["name"] == output_name && o["backend"] == backend) else { return };
            if out["enabled"] == false { return; }
            if out["curModeId"] == mode_id && out["curRot"] == rotation { return; }
            DisplayChange::Mode {
                backend: backend.into(), name: output_name.into(),
                resolution: out["curRes"].as_str().unwrap_or_default().into(),
                hz: out["curHzNum"].as_f64().unwrap_or(60.0),
                mode_id: out["curModeId"].as_str().unwrap_or_default().into(),
                rotation: out["curRot"].as_str().unwrap_or("normal").into(),
            }
        };
        let requested = DisplayChange::Mode {
            backend: backend.into(), name: output_name.into(), resolution: res_wh.into(),
            hz, mode_id: mode_id.into(), rotation: rotation.into(),
        };
        self.preview_display_change(move || Some((requested, previous)));
    }

    fn preview_display_change(
        self: &Arc<Self>,
        plan: impl FnOnce() -> Option<(DisplayChange, DisplayChange)> + Send + 'static,
    ) {
        {
            let mut st = self.state.lock().unwrap();
            if st.display_scanning || st.display_revert_snap.is_some() { return; }
            st.display_scanning = true;
            st.display_change_failed = false;
        }
        self.emit_groups(SIG_DISPLAY_LIST, 0);
        let eng = Arc::clone(self);
        thread::spawn(move || {
            let revert = plan().and_then(|(apply, undo)| apply.apply().then_some(undo));
            let applied = revert.is_some();
            let outputs = crate::display::collect_displays_json();
            {
                let mut st = eng.state.lock().unwrap();
                st.display_scanning = false;
                st.display_change_failed = !applied;
                st.display_revert_snap = revert;
                st.display_outputs = outputs;
                if applied {
                    st.display_confirm_sec = 10;
                    arm_qt_timer(TIMER_DISPLAY_REVERT, 1000, false);
                }
            }
            eng.emit_groups(SIG_DISPLAY_LIST, 0);
        });
    }

    fn confirm_display_change(&self) {
        stop_qt_timer(TIMER_DISPLAY_REVERT);
        {
            let mut st = self.state.lock().unwrap();
            st.display_confirm_sec = 0;
            st.display_revert_snap = None;
        }
        self.emit_groups(SIG_DISPLAY_LIST, 0);
    }

    fn revert_display_change(self: &Arc<Self>) {
        stop_qt_timer(TIMER_DISPLAY_REVERT);
        let snap = {
            let mut st = self.state.lock().unwrap();
            st.display_confirm_sec = 0;
            if st.display_revert_snap.is_some() { st.display_scanning = true; }
            st.display_revert_snap.take()
        };
        self.emit_groups(SIG_DISPLAY_LIST, 0);
        if let Some(s) = snap {
            self.revert_display_with_snapshot(s);
        }
    }

    fn revert_display_with_snapshot(self: &Arc<Self>, snap: DisplayChange) {
        let eng = Arc::clone(self);
        thread::spawn(move || {
            let ok = snap.apply();
            let outs = crate::display::collect_displays_json();
            {
                let mut st = eng.state.lock().unwrap();
                st.display_scanning = false;
                st.display_change_failed = !ok;
                st.display_outputs = outs;
            }
            eng.emit_groups(SIG_DISPLAY_LIST, 0);
        });
    }

    fn on_outside_window_clicked(&self) {
        let should_close = {
            let st = self.state.lock().unwrap();
            st.mode == "control_center"
                && st.cfg.cc_close_on_outside_click
                && !st.cc_edit_active
                && st.wifi_password_ssid.is_empty()
                && !st.cal_input_active
                && !st.hotspot_input_active
                && !st.hotspot_busy
                && !st.display_scanning && st.display_confirm_sec == 0
                && st.cc_opened_ts.elapsed() >= Duration::from_millis(280)
        };
        if should_close {
            stop_qt_timer(TIMER_CC_LEAVE);
            self.on_collapse_timeout();
        }
    }

    fn poll_x11_outside_click(&self) {
        let active = {
            let st = self.state.lock().unwrap();
            st.mode == "control_center" && st.cfg.cc_close_on_outside_click
        };
        if !active {
            stop_qt_timer(TIMER_X11_OUTSIDE);
            self.state.lock().unwrap().outside_probe = None;
            return;
        }
        let pointer = CursorProbe::sample(&mut self.state.lock().unwrap().outside_probe, None, true, true)
            .and_then(|sample| sample.position);
        let Some(pointer) = pointer else {
            return;
        };
        let mask = pointer.buttons;
        let btn_pressed = (mask & 0x700) != 0;
        let was_pressed = {
            let mut st = self.state.lock().unwrap();
            let prev = (st.prev_outside_btn_mask & 0x700) != 0;
            st.prev_outside_btn_mask = mask;
            prev
        };
        if btn_pressed && !was_pressed {
            // XQueryPointer returns the immediate child of the root at press time.
            // The unmanaged overlay is a root child. X already applies its current input mask.
            let overlay = unsafe { qt_overlay_window_id() };
            if overlay != 0 && pointer.child_window != overlay {
                self.on_outside_window_clicked();
            }
        }
    }

    // --- Task Manager ---
    fn set_task_manager_active(self: &Arc<Self>, active: bool) {
        let should_clear = {
            let mut st = self.state.lock().unwrap();
            if st.tm_active == active {
                if active {
                    arm_qt_timer(TIMER_TM_LIVE, 1200, false);
                }
                return;
            }
            st.tm_active = active;
            st.tm_session = st.tm_session.wrapping_add(1);
            if active {
                arm_qt_timer(TIMER_TM_DEBOUNCE, 40, true);
                arm_qt_timer(TIMER_TM_WARMUP, 480, true);
                arm_qt_timer(TIMER_TM_LIVE, 1200, false);
                false
            } else {
                stop_qt_timer(TIMER_TM_DEBOUNCE);
                stop_qt_timer(TIMER_TM_WARMUP);
                stop_qt_timer(TIMER_TM_LIVE);
                let changed = !st.task_list.is_empty() || st.net_total_text != "—";
                st.task_list = Vec::new();
                st.net_total_text = "—".into();
                changed
            }
        };
        if !active {
            // A running sampler owns the mutex until its snapshot is complete.
            // Release it on that worker or here, without waiting on the GUI.
            if let Ok(mut sampler) = self.tm_sampler.try_lock() {
                *sampler = TaskManagerSampler::default();
            }
        }
        if should_clear {
            self.emit_groups(SIG_TASK_LIST, 0);
        }
    }

    fn poll_task_manager_if_active(self: &Arc<Self>) {
        let active = {
            let st = self.state.lock().unwrap();
            st.tm_active && st.mode == "control_center"
        };
        if active {
            self.poll_task_manager_async();
        }
    }

    fn poll_task_manager_async(self: &Arc<Self>) {
        let (sort_key, session) = {
            let mut st = self.state.lock().unwrap();
            if st.tm_busy || !st.tm_active || st.mode != "control_center" {
                return;
            }
            st.tm_busy = true;
            (st.task_sort.clone(), st.tm_session)
        };
        let eng = Arc::clone(self);
        thread::spawn(move || {
            let (mut rows, net_str) = {
                let mut sampler = eng.tm_sampler.lock().unwrap();
                let current = || {
                    let st = eng.state.lock().unwrap();
                    st.tm_active && st.tm_session == session
                };
                if current() {
                    sampler.begin_session(session);
                    let result = sampler.sample(&sort_key);
                    if !current() { *sampler = TaskManagerSampler::default(); }
                    result
                } else {
                    *sampler = TaskManagerSampler::default();
                    (Vec::new(), String::new())
                }
            };
            for r in &mut rows {
                let ak = r.get("app_key").and_then(|v| v.as_str()).unwrap_or("");
                let cmd = r.get("cmd").and_then(|v| v.as_str()).unwrap_or("");
                let nm = r.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let ic = resolve_icon_to_url(ak, cmd, nm);
                if let Some(obj) = r.as_object_mut() {
                    obj.insert("iconUrl".to_string(), Value::String(ic));
                }
            }
            let changed = {
                let mut st = eng.state.lock().unwrap();
                st.tm_busy = false;
                if !st.tm_active
                    || st.tm_session != session
                    || st.task_sort != sort_key
                    || (st.task_list == rows && st.net_total_text == net_str)
                {
                    false
                } else {
                    st.task_list = rows;
                    st.net_total_text = net_str;
                    true
                }
            };
            if changed {
                eng.emit_groups(SIG_TASK_LIST, 0);
            }
        });
    }
}

impl DynaisState {
    pub fn is_effectively_fs_hidden(&self) -> bool {
        if !self.fullscreen_active || !self.cfg.hide_in_fullscreen {
            return false;
        }
        if self.fullscreen_is_browser && self.cfg.show_in_browser_fullscreen {
            return false;
        }
        true
    }

    fn compositor_cursor_active(&self) -> bool {
        self.kwin_cursor_active || self.gnome_cursor_active
    }

    fn needs_fullscreen_cursor(&self) -> bool {
        self.gamescope_pid.is_some() || self.is_effectively_fs_hidden()
    }

    fn update_fullscreen_cursor_timer(&mut self) {
        if self.needs_fullscreen_cursor() {
            let interval = if self.compositor_cursor_active()
                && self.gamescope_pid.is_none()
                && self.cursor_zone_since.is_none()
            {
                FS_CURSOR_IDLE_POLL_MS
            } else {
                FS_CURSOR_POLL_MS
            };
            arm_qt_timer(TIMER_FS_CURSOR, interval, false);
        } else {
            self.fullscreen_cursor_probe = None;
            stop_qt_timer(TIMER_FS_CURSOR);
        }
    }

    fn apply_fullscreen_cursor_sample(
        &mut self,
        sample: CursorSample,
        screen_size: (f64, f64),
    ) -> (bool, bool, bool, bool) {
        let grabbed = sample.gamescope_grabbed.unwrap_or(self.gamescope_cursor_grabbed);
        let grab_changed = grabbed != self.gamescope_cursor_grabbed;
        self.gamescope_cursor_grabbed = grabbed;
        if grab_changed {
            self.cursor_zone_since = None;
        }
        let target = sample.gamescope_display.zip(sample.gamescope_owner);
        let target_changed = target.is_some() && target != self.gamescope_input_target;
        if target_changed || !grabbed {
            self.gamescope_input_target = target;
            self.gamescope_pointer_captured = false;
        }
        let captured = self.gamescope_pointer_captured && grabbed;
        let visible = captured || sample.visible.unwrap_or(self.gamescope_pid.is_none());
        let visibility_changed = self.fs_cursor_visible != visible;
        self.fs_cursor_visible = visible;
        if !captured && (grabbed || !self.compositor_cursor_active()) {
            let in_zone = sample.position.is_some_and(|pointer| {
                let (half_width, height) = if self.cursor_peek { (185.0, 88.0) } else { (120.0, 40.0) };
                let (x, y) = if grabbed {
                    let (screen_width, screen_height) = screen_size;
                    if screen_width <= 0.0 || screen_height <= 0.0 {
                        return false;
                    }
                    (
                        (f64::from(pointer.x) / f64::from(pointer.width) - 0.5) * screen_width,
                        f64::from(pointer.y) / f64::from(pointer.height) * screen_height,
                    )
                } else {
                    (f64::from(pointer.x - pointer.width / 2), f64::from(pointer.y))
                };
                (0.0..=height).contains(&y) && x.abs() <= half_width
            });
            if in_zone && visible {
                self.cursor_zone_since.get_or_insert_with(Instant::now);
            } else {
                self.cursor_zone_since = None;
            }
        }
        let peek = self.is_effectively_fs_hidden()
            && visible
            && (captured || self.cursor_zone_since.is_some_and(|since| since.elapsed() >= FS_PEEK_DWELL));
        let peek_changed = self.cursor_peek != peek;
        self.cursor_peek = peek;
        let collapse = !visible && peek_changed && self.mode != "control_center";
        (visibility_changed || grab_changed || target_changed, peek_changed, peek, collapse)
    }

    fn can_show_notification_popup(&self) -> bool {
        !self.dnd_on && self.mode != "control_center" && !self.search_forced && self.search_query.is_empty()
    }

    fn front_progress(&self) -> Option<&crate::progress::Task> {
        self.progress_tasks.iter().find(|t| t.key == self.primary_task_key)
    }

    fn background_progress(&self) -> Option<&crate::progress::Task> {
        self.front_progress().or_else(|| self.progress_tasks.iter()
            .find(|t| !matches!(t.phase.as_str(), "completed" | "failed" | "cancelled" | "ended")))
            .or_else(|| self.progress_tasks.first())
    }

    fn resting_mode(&self) -> String {
        if !self.progress_tasks.is_empty() || self.all_players.len() >= 2 {
            "media_compact".to_string()
        } else if self.has_media || self.cfg.idle_mode == "pill" {
            "idle".to_string()
        } else {
            "hidden".to_string()
        }
    }

    fn rebuild_shortcuts_val(&mut self) {
        let mut out = Vec::with_capacity(self.shortcuts_raw.len());
        for s in &mut self.shortcuts_raw {
            if s.icon.is_empty() || !s.icon.is_ascii() {
                let low = format!("{} {}", s.cmd, s.name).to_lowercase();
                let mut found = None;
                for &(k, v) in CMD_ICON_FALLBACKS {
                    if low.contains(k) {
                        found = Some(v.to_string());
                        break;
                    }
                }
                s.icon = found.unwrap_or_else(|| {
                    s.cmd
                        .split_whitespace()
                        .next()
                        .and_then(|tok| Path::new(tok).file_name())
                        .and_then(|n| n.to_str())
                        .unwrap_or("application-x-executable")
                        .to_string()
                });
            }
            let icon_url = resolve_icon_to_url(&s.icon, &s.cmd, &s.name);
            let actions = get_app_context_actions(&s.name, &s.cmd, &s.icon);
            out.push(json!({
                "name": s.name,
                "hidden": s.hidden,
                "icon": s.icon,
                "iconUrl": icon_url,
                "cmd": s.cmd,
                "actions": actions,
            }));
        }
        self.shortcuts_val = out;
    }

    fn media_snapshot_tuple(&self) -> (String, bool, bool, String, String, String, String, i32, i32, String) {
        (
            self.active_service.clone(),
            self.has_media,
            self.is_playing,
            self.track_title.clone(),
            self.track_artist.clone(),
            self.player_icon_url.clone(),
            self.track_id.clone(),
            self.track_len_sec,
            self.track_pos_sec,
            self.primary_task_key.clone(),
        )
    }

    fn apply_selected_player_inner(&mut self) -> Option<MediaArtRequest> {
        if self.all_players.is_empty() {
            return None;
        }
        self.primary_player_idx %= self.all_players.len();
        let sel = self.all_players[self.primary_player_idx].clone();
        let art_changed = !self.has_media
            || sel.service != self.active_service
            || sel.art_url != self.raw_art_url
            || sel.track_id != self.track_id
            || sel.title != self.track_title
            || sel.artist != self.track_artist
            || (sel.art_url.is_empty() && sel.icon_url != self.player_icon_url);

        self.active_service = sel.service.clone();
        self.selected_service = sel.service;
        self.has_media = true;
        self.is_playing = sel.playing;
        self.track_title = sel.title;
        self.track_artist = sel.artist;
        self.player_icon_url = sel.icon_url.clone();
        self.track_id = sel.track_id;
        if !self.ignoring_pos_poll && sel.pos_fetched {
            self.track_len_sec = sel.len_sec;
            self.track_pos_sec = sel.pos_sec;
        } else if !self.ignoring_pos_poll {
            self.track_len_sec = sel.len_sec;
        }

        if art_changed {
            self.raw_art_url = sel.art_url.clone();
            self.media_art_generation = self.media_art_generation.wrapping_add(1);
            Some(MediaArtRequest {
                generation: self.media_art_generation,
                art_url: sel.art_url,
                fallback_icon: sel.icon_url,
                accent_hex: self.cfg.accent_color.clone(),
            })
        } else {
            None
        }
    }

    fn update_secondary_bubble_info(&mut self) {
        if self.progress_tasks.is_empty() && (!self.has_media || self.all_players.len() <= 1) {
            self.task_queue = vec!["clock".to_string()];
            if let Some(p) = self.all_players.first() {
                self.task_queue.push(p.service.clone());
            }
            self.primary_task_key = "clock".to_string();
            self.secondary_tasks.clear();
            self.expanded_back_tasks.clear();
            self.secondary_icon_url.clear();
            self.secondary_is_clock = false;
            return;
        }

        let mut valid_keys = vec!["clock".to_string()];
        for p in &self.all_players {
            valid_keys.push(p.service.clone());
        }

        valid_keys.extend(self.progress_tasks.iter().map(|task| task.key.clone()));

        let mut cleaned_q: Vec<String> = self
            .task_queue
            .iter()
            .filter(|k| valid_keys.contains(k))
            .cloned()
            .collect();
        for vk in &valid_keys {
            if !cleaned_q.contains(vk) {
                cleaned_q.push(vk.clone());
            }
        }
        if !valid_keys.contains(&self.primary_task_key) {
            self.primary_task_key = cleaned_q.first().cloned().unwrap_or_else(|| "clock".into());
        }
        cleaned_q.retain(|k| k != &self.primary_task_key);
        cleaned_q.insert(0, self.primary_task_key.clone());
        self.task_queue = cleaned_q.clone();

        let clock_label = if self.cfg.language.eq_ignore_ascii_case("tr") {
            "Saat"
        } else {
            "Clock"
        };

        let task_item = |k: &str| -> Option<Value> {
            if k == "clock" {
                Some(json!({
                    "key": "clock",
                    "iconUrl": "",
                    "isClock": true,
                    "label": clock_label,
                }))
            } else {
                if let Some(task) = self.progress_tasks.iter().find(|t| t.key == k) {
                    return Some(json!({"key": k, "kind":task.kind, "iconUrl":"", "isClock":false, "label":task.name}));
                }
                self.all_players.iter().find(|p| p.service == k).map(|p| {
                    json!({
                        "key": k,
                        "iconUrl": p.icon_url,
                        "isClock": false,
                        "label": p.title,
                    })
                })
            }
        };

        // Hide right-side task bubbles whenever the Media Player or Control Center is open;
        // queued tasks stay exclusively in the stacked cards / mouse wheel inside the media player.
        let tasks: Vec<Value> = if matches!(self.mode.as_str(), "media_expanded" | "control_center" | "slider") {
            Vec::new()
        } else {
            let visible_slice = if self.mode == "notification" {
                &cleaned_q[..]
            } else if cleaned_q.len() > 1 {
                &cleaned_q[1..]
            } else {
                &[]
            };
            visible_slice.iter().filter_map(|k| task_item(k)).collect()
        };
        self.secondary_icon_url = tasks
            .first()
            .and_then(|t| t.get("iconUrl"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        self.secondary_is_clock = tasks
            .first()
            .and_then(|t| t.get("isClock"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        self.secondary_tasks = tasks;

        let front_exp_key = if self.front_progress().is_some() {
            self.primary_task_key.clone()
        } else if self.expanded_show_clock {
            "clock".to_string()
        } else if !self.selected_service.is_empty() {
            self.selected_service.clone()
        } else if !self.active_service.is_empty() {
            self.active_service.clone()
        } else {
            cleaned_q[0].clone()
        };
        self.expanded_back_tasks = cleaned_q
            .iter()
            .filter(|&k| k != &front_exp_key)
            .filter_map(|k| task_item(k))
            .collect();
    }

    fn get_app_notif_rule(&self, desktop_entry: &str, app_name: &str, title: &str) -> String {
        for cand in [desktop_entry, app_name, title] {
            let k = notif_app_key(cand, "", "");
            if !k.is_empty() {
                if let Some(info) = self.notif_rules.get(&k) {
                    return info
                        .get("mode")
                        .and_then(|v| v.as_str())
                        .unwrap_or("normal")
                        .to_string();
                }
            }
        }
        "normal".to_string()
    }

    fn record_notification(
        &mut self,
        title: &str,
        body: &str,
        icon_url: &str,
        dbus_id: u32,
        actions: &[Value],
        desktop_entry: &str,
        app_name: &str,
        has_default: bool,
    ) {
        self.notif_seq += 1;
        let app_key = notif_app_key(desktop_entry, app_name, title);
        let disp_app = if app_name.is_empty() { title } else { app_name };
        self.notif_history.insert(
            0,
            json!({
                "id": self.notif_seq,
                "dbusId": dbus_id,
                "title": title,
                "body": body,
                "iconUrl": icon_url,
                "time": now_hm_string(),
                "actions": actions,
                "desktopEntry": desktop_entry,
                "appName": disp_app,
                "appKey": app_key,
                "hasDefault": has_default,
            }),
        );
        self.notif_history.truncate(30);
        save_notif_history(&self.notif_history);
    }

    fn build_header_status_text(&self) -> String {
        let mut parts = Vec::new();
        if self.cfg.show_battery {
            parts.push(format!("{}%", self.bat_pct));
        }
        if self.cfg.show_cpu {
            parts.push(format!("CPU {}%", self.cpu_pct));
        }
        if self.cfg.show_ram {
            parts.push(format!("RAM {}%", self.ram_pct));
        }
        if parts.is_empty() {
            "DynaIS".to_string()
        } else {
            parts.join("   •   ")
        }
    }

    fn build_patch(&self, mask: u32) -> Value {
        let mut m = Map::new();

        if mask & SIG_STATE != 0 {
            m.insert("mode".into(), json!(self.mode));
            m.insert("ccSubMenu".into(), json!(self.cc_sub_menu));
            m.insert("fullscreenActive".into(), json!(self.fullscreen_active));
            m.insert(
                "fullscreenHidden".into(),
                json!(self.is_effectively_fs_hidden()),
            );
            m.insert("cursorPeek".into(), json!(self.cursor_peek));
            m.insert("gamePointerGrabbed".into(), json!(self.gamescope_cursor_grabbed));
            m.insert("gamePointerTarget".into(), json!(self.gamescope_input_target));
            m.insert(
                "gameCursorBlocked".into(),
                json!(self.gamescope_pid.is_some() && !self.fs_cursor_visible),
            );
            m.insert("desktopFocused".into(), json!(self.desktop_focused));
            m.insert("searchForced".into(), json!(self.search_forced));
            m.insert("requestedCcTab".into(), json!(self.requested_cc_tab));
            m.insert("sliderIcon".into(), json!(self.slider_icon));
            m.insert("sliderPct".into(), json!(self.slider_pct));
            m.insert("sliderText".into(), json!(self.slider_text));
            m.insert("osdPopupActive".into(), json!(self.osd_popup_active));
            m.insert("dndGlowColor1".into(), json!(self.dnd_glow_color1));
            m.insert("dndGlowColor2".into(), json!(self.dnd_glow_color2));
            m.insert("notifTitle".into(), json!(self.notif_title));
            m.insert("notifBody".into(), json!(self.notif_body));
            m.insert("notifIconUrl".into(), json!(self.notif_icon_url));
            m.insert("notifDbusId".into(), json!(self.notif_dbus_id));
            m.insert("notifActions".into(), json!(self.notif_actions));
            m.insert("sudoPromptTitle".into(), json!(self.sudo_prompt_title));
            m.insert("sudoPromptSubtitle".into(), json!(self.sudo_prompt_subtitle));
            m.insert("sudoPromptError".into(), json!(self.sudo_prompt_error));
            m.insert("sudoPromptBusy".into(), json!(self.sudo_prompt_busy));
            m.insert("distroUpdateRunning".into(), json!(self.distro_update_running));
        }

        if mask & SIG_LANGUAGE != 0 {
            m.insert("calWeekdayHeaders".into(), json!(weekday_headers(&self.cfg.language)));
            m.insert("tr".into(), translations_to_json(&self.tr));
        }
        if mask & SIG_CONFIG != 0 {
            m.insert("btHideUnnamed".into(), json!(self.cfg.bt_hide_unnamed));
            m.insert("searchWidth".into(), json!(self.cfg.search_width.max(140)));
            m.insert("notifClickActivate".into(), json!(self.cfg.notif_click_activate));
            m.insert("showBattery".into(), json!(self.cfg.show_battery));
            m.insert(
                "hasSystemStats".into(),
                json!(self.cfg.show_battery || self.cfg.show_cpu || self.cfg.show_ram),
            );
            let mut pbtns = Vec::new();
            let tr_or = |k: &str, def: &str| self.tr.get(k).cloned().unwrap_or_else(|| def.into());
            if self.cfg.power_lock {
                pbtns.push(json!({"action": "lock", "label": tr_or("lock", "Kilitle"), "icon": "lock", "tone": "neutral"}));
            }
            if self.cfg.power_suspend {
                pbtns.push(json!({"action": "suspend", "label": tr_or("suspend", "Uyku"), "icon": "moon", "tone": "neutral"}));
            }
            if self.cfg.power_logout {
                pbtns.push(json!({"action": "logout", "label": tr_or("logout", "Çıkış"), "icon": "back", "tone": "neutral"}));
            }
            if self.cfg.power_reboot {
                pbtns.push(json!({"action": "reboot", "label": tr_or("reboot", "Yeniden"), "icon": "reboot", "tone": "warn"}));
            }
            if self.cfg.power_poweroff {
                pbtns.push(json!({"action": "poweroff", "label": tr_or("poweroff", "Kapat"), "icon": "power", "tone": "danger"}));
            }
            m.insert("powerButtons".into(), json!(pbtns));
            m.insert("powerCompact".into(), json!(self.cfg.power_compact));
            m.insert("defaultCcTab".into(), json!(self.cfg.default_cc_tab));
            m.insert("showShortcutLabels".into(), json!(self.cfg.show_shortcut_labels));
            m.insert("showCcTileLabels".into(), json!(self.cfg.show_cc_tile_labels));
            m.insert("ccCloseOnOutsideClick".into(), json!(self.cfg.cc_close_on_outside_click));
            m.insert("ccBtnAnim".into(), json!(self.cfg.cc_btn_anim));
            m.insert("ccBtnAnimSpeedMs".into(), json!(self.cfg.cc_btn_anim_speed_ms));
            m.insert("clock24h".into(), json!(self.cfg.clock_24h));
            m.insert("clockFontUrl".into(), json!(self.clock_font_url));
            m.insert("clockFontFamily".into(), json!(self.clock_font_family));
            m.insert("marginTop".into(), json!(self.cfg.margin_top));
            m.insert("idleWidth".into(), json!(self.cfg.idle_width));
            m.insert("idleHeight".into(), json!(self.cfg.idle_height));
            m.insert("scaleFactor".into(), json!((self.cfg.scale_pct as f64) / 100.0));
            m.insert("animDuration".into(), json!(self.cfg.anim_duration_ms.max(60)));
            m.insert("mediaEffect".into(), json!(self.cfg.media_effect));
            m.insert("progressEdgeEffect".into(), json!(self.cfg.progress_edge_effect));
            m.insert("progressEffect".into(), json!(self.cfg.progress_effect));
            m.insert("progressColor".into(), json!(if self.cfg.progress_color_mode == "custom" { &self.cfg.progress_custom_color } else { &self.cfg.accent_color }));
            m.insert("dndGlowEffect".into(), json!(self.cfg.dnd_glow_effect));
            m.insert("osdStyle".into(), json!(self.cfg.osd_style));
            m.insert("dndGlowThickness".into(), json!(self.cfg.dnd_glow_thickness));
            m.insert("dndGlowSpeedMs".into(), json!(self.cfg.dnd_glow_speed_ms));
            m.insert("hoverExpand".into(), json!(self.cfg.hover_expand));
            m.insert("desktopTypeSearch".into(), json!(self.cfg.desktop_type_search));
            m.insert("mediaCcClickMode".into(), json!(self.cfg.media_cc_click_mode));
            m.insert("bgColor".into(), json!(self.cfg.bg_color));
            m.insert("bgOpacity".into(), json!(self.cfg.bg_opacity));
            m.insert("accentColor".into(), json!(self.cfg.accent_color));
            m.insert("textColor".into(), json!(self.cfg.text_color));
            m.insert("fontSize".into(), json!(self.cfg.font_size));
            m.insert("reduceMotion".into(), json!(self.cfg.reduce_motion));
        }

        if mask & SIG_MEDIA != 0 {
            m.insert("hasMedia".into(), json!(self.has_media));
            m.insert("isPlaying".into(), json!(self.is_playing));
            m.insert("trackTitle".into(), json!(self.track_title));
            m.insert("trackArtist".into(), json!(self.track_artist));
            m.insert("trackArt".into(), json!(self.track_art));
            m.insert("playerIconUrl".into(), json!(self.player_icon_url));
            m.insert("coverColor1".into(), json!(self.coverColor1_or_accent()));
            m.insert("coverColor2".into(), json!(self.cover_color2));
            m.insert("trackPosSec".into(), json!(self.track_pos_sec));
            m.insert("trackLenSec".into(), json!(self.track_len_sec));
            m.insert(
                "trackPosText".into(),
                json!(format!("{:02}:{:02}", self.track_pos_sec / 60, self.track_pos_sec % 60)),
            );
            m.insert(
                "trackLenText".into(),
                json!(format!("{:02}:{:02}", self.track_len_sec / 60, self.track_len_sec % 60)),
            );
            let ratio = if self.track_len_sec > 0 {
                (self.track_pos_sec as f64) / (self.track_len_sec as f64)
            } else {
                0.0
            };
            m.insert("trackProgressRatio".into(), json!(ratio));
            m.insert(
                "primaryTaskKind".into(),
                json!(self.front_progress().map(|t| t.kind.as_str()).unwrap_or(if self.primary_task_key == "clock" { "clock" } else { "media" })),
            );
            m.insert("progressTask".into(), self.background_progress().map(|t| json!(t)).unwrap_or_else(|| json!({})));
            m.insert("secondaryTasks".into(), json!(self.secondary_tasks));
            m.insert("expandedShowClock".into(), json!(self.expanded_show_clock));
            m.insert("expandedBackTasks".into(), json!(self.expanded_back_tasks));
            m.insert("secondaryIconUrl".into(), json!(self.secondary_icon_url));
            m.insert("secondaryIsClock".into(), json!(self.secondary_is_clock));
        }

        if mask & SIG_SYSTEM != 0 {
            let hdr = self.build_header_status_text();
            let cmp = hdr.replace("   •   ", "  ·  ");
            m.insert("todayDateStr".into(), json!(build_today_date_str(&self.cfg.language)));
            m.insert("volPct".into(), json!(self.vol_pct));
            m.insert("volMuted".into(), json!(self.vol_muted));
            m.insert("briPct".into(), json!(self.bri_pct));
            m.insert("wifiOn".into(), json!(self.wifi_on));
            m.insert("wifiPresent".into(), json!(self.adapters.wifi));
            m.insert("wiredAvailable".into(), json!(!self.adapters.ethernet.is_empty()));
            m.insert("wiredConnected".into(), json!(self.adapters.wired));
            m.insert("btPresent".into(), json!(self.bt_present));
            m.insert("wifiSsid".into(), json!(self.wifi_ssid));
            m.insert("wifiSignalPct".into(), json!(self.wifi_signal_pct));
            m.insert("btOn".into(), json!(self.bt_on));
            m.insert("btConnectedCount".into(), json!(self.bt_connected_count));
            m.insert("btConnectedName".into(), json!(self.bt_connected_name));
            m.insert("btBatteryPct".into(), json!(self.bt_battery_pct));
            m.insert("darkTheme".into(), json!(self.dark_theme));
            m.insert("hotspotOn".into(), json!(self.hotspot_on));
            m.insert("hotspotSsid".into(), json!(self.hotspot_ssid));
            m.insert("hotspotPassword".into(), json!(self.hotspot_password));
            m.insert("hotspotError".into(), json!(self.hotspot_error));
            m.insert("hotspotBusy".into(), json!(self.hotspot_busy));
            m.insert("nightLightOn".into(), json!(self.nightlight_on));
            m.insert("airplaneOn".into(), json!(self.airplane_on));
            m.insert("dndOn".into(), json!(self.dnd_on));
            m.insert("dndRemainingMin".into(), json!(self.dnd_remaining_min));
            m.insert("caffeineOn".into(), json!(self.caffeine_on));
            m.insert("caffeineRemainingMin".into(), json!(self.caffeine_remaining_min));
            m.insert("powerProfile".into(), json!(self.power_profile));
            m.insert("batPct".into(), json!(self.bat_pct));
            m.insert("batCharging".into(), json!(self.bat_charging));
            m.insert("cpuPct".into(), json!(self.cpu_pct));
            m.insert("ramPct".into(), json!(self.ram_pct));
            m.insert("headerStatusText".into(), json!(hdr));
            m.insert("compactStatusText".into(), json!(cmp));
        }

        if mask & SIG_SHORTCUTS != 0 {
            m.insert("shortcuts".into(), json!(self.shortcuts_val));
        }

        if mask & SIG_WIFI_LIST != 0 {
            m.insert("wifiConnecting".into(), json!(self.wifi_connecting));
            m.insert("wifiError".into(), json!(self.wifi_error));
            m.insert("wifiPasswordSsid".into(), json!(self.wifi_password_ssid));
            m.insert("wifiNetworks".into(), json!(self.wifi_networks));
            m.insert("wifiScanning".into(), json!(self.wifi_scanning));
        }

        if mask & (SIG_BT_LIST | SIG_CONFIG) != 0 {
            let filtered: Vec<Value> = if !self.cfg.bt_hide_unnamed {
                self.bt_devices_raw.clone()
            } else {
                self.bt_devices_raw
                    .iter()
                    .filter(|d| {
                        !d.get("unnamed").and_then(|v| v.as_bool()).unwrap_or(false)
                            || d.get("connected").and_then(|v| v.as_bool()).unwrap_or(false)
                            || d.get("paired").and_then(|v| v.as_bool()).unwrap_or(false)
                    })
                    .cloned()
                    .collect()
            };
            m.insert("btDevices".into(), json!(filtered));
            m.insert("btScanning".into(), json!(self.bt_scanning));
        }

        if mask & SIG_SEARCH != 0 {
            m.insert("searchQuery".into(), json!(self.search_query));
            m.insert("searchResults".into(), json!(self.search_results));
        }

        if mask & SIG_FS_CURSOR != 0 {
            m.insert("fsCursorX".into(), json!(self.fs_cursor_x));
            m.insert("fsCursorY".into(), json!(self.fs_cursor_y));
            m.insert("fsCursorVisible".into(), json!(self.fs_cursor_visible));
        }

        if mask & SIG_TASK_LIST != 0 {
            m.insert("taskList".into(), json!(self.task_list));
            m.insert("taskSort".into(), json!(self.task_sort));
            m.insert("netTotalText".into(), json!(self.net_total_text));
        }

        if mask & SIG_AUDIO_DEVICES != 0 {
            m.insert("audioOutputs".into(), json!(self.audio_outputs));
            m.insert("audioInputs".into(), json!(self.audio_inputs));
            m.insert("micPct".into(), json!(self.mic_pct));
            m.insert("micMuted".into(), json!(self.mic_muted));
            m.insert("audioScanning".into(), json!(self.audio_scanning));
        }

        if mask & SIG_DISPLAY_LIST != 0 {
            m.insert("displayOutputs".into(), json!(self.display_outputs));
            m.insert("displayChangeFailed".into(), json!(self.display_change_failed));
            m.insert("displayScanning".into(), json!(self.display_scanning));
            m.insert("displayConfirmSec".into(), json!(self.display_confirm_sec));
        }

        if mask & SIG_NOTIF_HISTORY != 0 {
            m.insert("notifHistory".into(), json!(self.notif_history));
            let mut muted = Vec::new();
            for (k, info) in &self.notif_rules {
                let md = info.get("mode").and_then(|v| v.as_str()).unwrap_or("normal");
                if md == "silent" || md == "blocked" {
                    let nm = info.get("name").and_then(|v| v.as_str()).unwrap_or(k);
                    let ic = info.get("iconUrl").and_then(|v| v.as_str()).unwrap_or("");
                    muted.push(json!({
                        "key": k,
                        "name": nm,
                        "iconUrl": ic,
                        "mode": md,
                    }));
                }
            }
            muted.sort_by(|a, b| {
                let an = a.get("name").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
                let bn = b.get("name").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
                an.cmp(&bn)
            });
            m.insert("mutedNotifApps".into(), json!(muted));
        }

        if mask & SIG_CALENDAR != 0 {
            m.insert(
                "calMonthTitle".into(),
                json!(build_cal_month_title(self.cal_year, self.cal_month, &self.cfg.language)),
            );
            m.insert(
                "calDays".into(),
                json!(build_cal_days(
                    self.cal_year,
                    self.cal_month,
                    &self.cal_selected_date,
                    &self.cal_events
                )),
            );
            m.insert(
                "calSelectedDateText".into(),
                json!(build_cal_selected_date_text(&self.cal_selected_date, &self.cfg.language)),
            );
            let mut sel_evs: Vec<&CalendarEvent> = self
                .cal_events
                .iter()
                .filter(|e| e.date == self.cal_selected_date)
                .collect();
            sel_evs.sort_by(|a, b| {
                let ta = if a.time.is_empty() { "99:99" } else { &a.time };
                let tb = if b.time.is_empty() { "99:99" } else { &b.time };
                ta.cmp(tb).then_with(|| a.id.cmp(&b.id))
            });
            m.insert("calSelectedEvents".into(), json!(sel_evs));
        }

        if mask & (SIG_CC_LAYOUT | SIG_CONFIG) != 0 {
            let tr_or = |k: &str, def: &str| self.tr.get(k).cloned().unwrap_or_else(|| def.into());
            let ctrl_secs: Vec<Value> = self
                .cc_layout
                .controls_sections
                .iter()
                .map(|s| {
                    let lbl = match s.as_str() {
                        "tiles" => tr_or("sec_tiles", "Hızlı Butonlar"),
                        "volume" => tr_or("sec_volume", "Ses Çubuğu"),
                        "brightness" => tr_or("sec_brightness", "Parlaklık Çubuğu"),
                        "media" => tr_or("sec_media", "Medya Oynatıcı"),
                        _ => s.clone(),
                    };
                    json!({
                        "id": s,
                        "visible": !self.cc_layout.controls_hidden.contains(s),
                        "label": lbl,
                    })
                })
                .collect();
            let apps_secs: Vec<Value> = self
                .cc_layout
                .apps_sections
                .iter()
                .map(|s| {
                    let lbl = match s.as_str() {
                        "tiles" => tr_or("sec_extra_tiles", "Ek Kontroller"),
                        "shortcuts" => tr_or("sec_shortcuts", "Uygulama Kısayolları"),
                        _ => s.clone(),
                    };
                    json!({
                        "id": s,
                        "visible": !self.cc_layout.apps_hidden.contains(s),
                        "label": lbl,
                    })
                })
                .collect();
            m.insert("ccTabOrder".into(), json!(self.cc_layout.tab_order));
            m.insert("ccHiddenTiles".into(), json!(self.cc_layout.hidden_tiles));
            m.insert("ccControlsTiles".into(), json!(self.cc_layout.controls_tiles));
            m.insert("ccAppsTiles".into(), json!(self.cc_layout.apps_tiles));
            m.insert("ccControlsTileStyle".into(), json!(self.cc_layout.controls_tile_style));
            m.insert("ccAppsTileStyle".into(), json!(self.cc_layout.apps_tile_style));
            m.insert("ccControlsSections".into(), json!(ctrl_secs));
            m.insert("ccAppsSections".into(), json!(apps_secs));
            m.insert("ccShortcutSize".into(), json!(self.cc_layout.shortcut_size));
        }

        Value::Object(m)
    }

    #[allow(non_snake_case)]
    fn coverColor1_or_accent(&self) -> &str {
        if self.cover_color1.is_empty() {
            &self.cfg.accent_color
        } else {
            &self.cover_color1
        }
    }
}

fn notif_app_key(de: &str, app_name: &str, title: &str) -> String {
    let raw = if !de.trim().is_empty() {
        de.trim()
    } else if !app_name.trim().is_empty() {
        app_name.trim()
    } else {
        title.trim()
    };
    raw.to_lowercase().trim_end_matches(".desktop").to_string()
}

fn load_notif_rules() -> BTreeMap<String, Value> {
    let p = config_dir().join("notif_rules.json");
    let Ok(txt) = fs::read_to_string(p) else {
        return BTreeMap::new();
    };
    serde_json::from_str(&txt).unwrap_or_default()
}

fn save_notif_rules(rules: &BTreeMap<String, Value>) {
    let dir = config_dir();
    let _ = fs::create_dir_all(&dir);
    if let Ok(txt) = serde_json::to_string_pretty(rules) {
        let _ = fs::write(dir.join("notif_rules.json"), txt);
    }
}

fn load_notif_history() -> Vec<Value> {
    let p = config_dir().join("notifications.json");
    let Ok(txt) = fs::read_to_string(p) else {
        return Vec::new();
    };
    let mut v: Vec<Value> = serde_json::from_str(&txt).unwrap_or_default();
    v.truncate(30);
    v
}

fn save_notif_history(hist: &[Value]) {
    let dir = config_dir();
    let _ = fs::create_dir_all(&dir);
    let slice = &hist[..hist.len().min(30)];
    if let Ok(txt) = serde_json::to_string_pretty(slice) {
        let _ = fs::write(dir.join("notifications.json"), txt);
    }
}

const KWIN_WATCHER_JS: &str = r#"
var fullscreenWindow = null;
var lastKwinPeek = false;
var lastDesktopFocused = false;
var suppressDeSearch = {{SUPPRESS_DE_SEARCH}};

function isKRunnerWindow(w) {
    if (!w) return false;
    var rc = String(w.resourceClass || "").toLowerCase();
    var rn = String(w.resourceName || "").toLowerCase();
    return rc === "krunner" || rn === "krunner" || rc === "org.kde.krunner";
}

function isDynaisWindow(w) {
    if (!w) return false;
    var rc = String(w.resourceClass || "").toLowerCase();
    var rn = String(w.resourceName || "").toLowerCase();
    return rc === "dynais" || rn === "dynais" || rc.indexOf("dev.dynais") !== -1;
}

function cursorInPeekZone(w) {
    var screen = w && (w.output || workspace.activeScreen);
    if (!screen) return false;
    var sg = screen.geometry;
    var p = workspace.cursorPos;
    var cx = sg.x + sg.width / 2;
    var hitW = lastKwinPeek ? 185 : 120;
    var hitH = lastKwinPeek ? 88 : 40;
    return p.y >= sg.y && p.y <= sg.y + hitH && Math.abs(p.x - cx) <= hitW;
}

function updateCursorPeek() {
    if (!fullscreenWindow) return;
    var inZone = cursorInPeekZone(fullscreenWindow);
    if (inZone === lastKwinPeek) return;
    lastKwinPeek = inZone;
    callDBus("org.dynais.Daemon", "/Dynais", "", "setCursorPeek", inZone);
}

function reportFullscreen(w, winClass) {
    if (w !== fullscreenWindow) lastKwinPeek = false;
    fullscreenWindow = w;
    lastKwinPeek = cursorInPeekZone(w);
    callDBus("org.dynais.Daemon", "/Dynais", "", "setKWinFullscreenInfo",
        Boolean(w), winClass, w ? String(w.internalId) : "", w ? (w.pid || 0) : 0, lastKwinPeek);
}

function evaluateWindow(w) {
    if (isDynaisWindow(w)) {
        return;
    }
    if (suppressDeSearch && isKRunnerWindow(w)) {
        try { w.closeWindow(); } catch (e) {}
        return;
    }
    var isDesktop = Boolean((w && w.desktopWindow) || workspace.showingDesktop);
    if (isDesktop !== lastDesktopFocused) {
        lastDesktopFocused = isDesktop;
        callDBus("org.dynais.Daemon", "/Dynais", "", "setDesktopFocused", isDesktop);
    }
    if (!w || w.desktopWindow || w.dock || w.specialWindow || w.popupWindow || workspace.showingDesktop) {
        reportFullscreen(null, "");
        return;
    }
    var fs = Boolean(w.fullScreen);
    var screen = w.output || workspace.activeScreen;
    var rcl = String(w.resourceClass || "").toLowerCase();
    var rnm = String(w.resourceName || "").toLowerCase();
    if (rcl === "plasmashell" || rcl === "org.kde.plasmashell") {
        fs = false;
    } else if (!fs && screen && w.normalWindow !== false && w.noBorder && w.frameGeometry) {
        var sg = screen.geometry;
        var fg = w.frameGeometry;
        var isFullGeom = Math.abs(fg.x - sg.x) <= 2 && Math.abs(fg.y - sg.y) <= 2
            && Math.abs(fg.width - sg.width) <= 2 && Math.abs(fg.height - sg.height) <= 2;
        if (isFullGeom) {
            var isGameWin = (rcl.indexOf("gamescope") !== -1 || rcl.indexOf("steam_app_") !== -1 || rnm.indexOf("gamescope") !== -1);
            var coversPanel = false;
            try {
                var maxArea = workspace.clientArea(KWin.MaximizeArea, w);
                if (maxArea && maxArea.height > 0 && fg.height > maxArea.height + 4) {
                    coversPanel = true;
                }
            } catch (e) {}
            if (isGameWin || coversPanel) {
                fs = true;
            }
        }
    }
    reportFullscreen(fs ? w : null, rcl + " " + rnm);
}

if (workspace.cursorPosChanged) {
    workspace.cursorPosChanged.connect(updateCursorPeek);
}

function hookWindow(w) {
    if (!w) return;
    function updateActiveWindow() {
        if (workspace.activeWindow === w) evaluateWindow(w);
    }
    if (w.fullScreenChanged) w.fullScreenChanged.connect(updateActiveWindow);
    if (w.frameGeometryChanged) w.frameGeometryChanged.connect(updateActiveWindow);
    if (w.outputChanged) w.outputChanged.connect(updateActiveWindow);
}

workspace.windowActivated.connect(function(w) {
    evaluateWindow(w);
    if (!isDynaisWindow(w)) {
        callDBus("org.dynais.Daemon", "/Dynais", "", "onOutsideWindowClicked");
    }
});
if (workspace.windowRemoved) {
    workspace.windowRemoved.connect(function(w) {
        if (w === fullscreenWindow) {
            var active = workspace.activeWindow;
            evaluateWindow(active === w || isDynaisWindow(active) ? null : active);
        }
    });
}
if (workspace.windowAdded) {
    workspace.windowAdded.connect(function(w) {
        if (suppressDeSearch && isKRunnerWindow(w)) {
            try { w.closeWindow(); } catch (e) {}
        } else {
            hookWindow(w);
        }
    });
}
try {
    workspace.showingDesktopChanged.connect(function() {
        evaluateWindow(workspace.activeWindow);
        if (workspace.showingDesktop) {
            callDBus("org.dynais.Daemon", "/Dynais", "", "onOutsideWindowClicked");
        }
    });
} catch (e) {}
try {
    var wins = workspace.windowList();
    for (var i = 0; i < wins.length; i++) {
        hookWindow(wins[i]);
    }
} catch (e) {}
evaluateWindow(workspace.activeWindow);
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_coexists_with_clock_and_restores_hidden_mode() {
        let eng = DynaisEngine::new();
        {
            let mut st = eng.state.lock().unwrap();
            st.cfg.hover_expand = true;
            st.cfg.idle_mode = "hidden".into();
            st.mode = "hidden".into();
        }
        let task = |key: &str, kind: &str| crate::progress::Task { key:key.into(), kind:kind.into(), ..Default::default() };
        eng.set_progress(vec![task("first","transfer"),task("second","update")]);
        eng.set_hovered(true);
        {
            let st = eng.state.lock().unwrap();
            assert_eq!(st.mode,"media_expanded");
            assert_eq!(st.front_progress().unwrap().kind,"transfer");
            assert_eq!(st.expanded_back_tasks.len(),2);
        }
        eng.select_task("second");
        assert_eq!(eng.state.lock().unwrap().front_progress().unwrap().kind,"update");
        eng.select_task("clock");
        {
            let st = eng.state.lock().unwrap();
            assert!(st.expanded_show_clock);
            assert!(st.front_progress().is_none());
            assert_eq!(st.background_progress().unwrap().kind, "transfer");
        }
        eng.select_task("first");
        eng.on_collapse_timeout();
        assert_eq!(eng.state.lock().unwrap().mode,"media_compact");
        eng.set_progress(Vec::new());
        assert_eq!(eng.state.lock().unwrap().mode,"hidden");
    }

    #[test]
    fn clock_and_media_keep_their_foreground_with_transfer_in_background() {
        let eng = DynaisEngine::new();
        let player = "org.mpris.MediaPlayer2.test";
        {
            let mut st = eng.state.lock().unwrap();
            st.mode = "idle".into();
            st.has_media = true;
            st.all_players.push(MprisPlayer {
                service: player.into(), playing: true, title: "Track".into(), artist: String::new(),
                art_url: String::new(), icon_url: String::new(), track_id: String::new(),
                len_sec: 120, pos_sec: 1, pos_fetched: true, has_de: false,
            });
        }
        let mut transfer = crate::progress::Task {
            key: "copy".into(), kind: "transfer".into(), percent: Some(25.0), ..Default::default()
        };
        eng.set_progress(vec![transfer.clone()]);
        let props = || eng.state.lock().unwrap().build_patch(SIG_MEDIA);
        assert_eq!(props()["primaryTaskKind"], "clock");
        assert_eq!(props()["progressTask"]["percent"], 25.0);
        eng.select_task(player);
        transfer.percent = Some(60.0);
        eng.set_progress(vec![transfer]);
        assert_eq!(props()["primaryTaskKind"], "media");
        assert_eq!(props()["progressTask"]["percent"], 60.0);
        eng.set_progress(Vec::new());
        assert_eq!(props()["progressTask"], json!({}));
    }

    #[test]
    fn reaping_finished_commands_leaves_running_children_alone() {
        let mut running = Command::new("cat")
            .stdin(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap();
        let input = running.stdin.take().unwrap();
        let running_pid = running.id();
        let done = Command::new("true").spawn().unwrap();
        let mut children = vec![running, done];
        let deadline = Instant::now() + Duration::from_secs(2);
        while children.len() == 2 && Instant::now() < deadline {
            reap_finished_children(&mut children);
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(children.len(), 1);
        assert_eq!(children[0].id(), running_pid);
        drop(input);
        children[0].wait().unwrap();
    }

    #[test]
    fn fullscreen_query_drains_large_output_and_reaps_a_stalled_helper() {
        let output = fullscreen_query_output(Path::new("/bin/sh"), &["-c", "head -c 524288 /dev/zero"], Duration::from_secs(3)).unwrap();
        assert_eq!(output.len(), 524288);
        for command in ["exec sleep 30", "exec 1>&-; exec sleep 30"] {
            let err = fullscreen_query_output(Path::new("/bin/sh"), &["-c", command], Duration::from_millis(100)).unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::TimedOut);
        }
    }

    #[test]
    fn kwin_peek_recovers_when_the_cursor_reappears_in_place() {
        let engine = DynaisEngine::new();
        {
            let mut st = engine.state.lock().unwrap();
            st.cfg.hide_in_fullscreen = true;
            st.kwin_cursor_active = true;
        }
        let is_peeking = || engine.state.lock().unwrap().cursor_peek;
        let sample = |visible| {
            let mut st = engine.state.lock().unwrap();
            st.apply_fullscreen_cursor_sample(CursorSample {
                visible,
                ..CursorSample::default()
            }, (1920.0, 1200.0));
        };
        engine.update_fullscreen_window(true, "gamescope", "game", 1, Some(true));
        assert!(engine.is_fullscreen_cursor_hidden());
        sample(Some(true));
        assert!(!is_peeking());
        engine.state.lock().unwrap().cursor_zone_since = Some(Instant::now() - FS_PEEK_DWELL);
        sample(None);
        assert!(!is_peeking());
        sample(Some(true));
        assert!(is_peeking());
        sample(Some(false));
        assert!(!is_peeking());
        sample(Some(true));
        assert!(is_peeking());

        engine.update_fullscreen_window(false, "", "", 0, Some(false));
        let st = engine.state.lock().unwrap();
        assert!(st.fullscreen_cursor_probe.is_none());
        assert!(!st.is_effectively_fs_hidden());
        assert!(!st.cursor_peek);
        assert_eq!(st.gamescope_pid, None);
    }

    #[test]
    fn gamescope_grab_uses_the_visible_nested_cursor_instead_of_kwin_position() {
        use crate::proc_monitor::X11PointerPosition;

        let engine = DynaisEngine::new();
        {
            let mut st = engine.state.lock().unwrap();
            st.cfg.hide_in_fullscreen = true;
            st.kwin_cursor_active = true;
        }
        engine.update_fullscreen_window(true, "gamescope", "game", 9, Some(false));
        let mut st = engine.state.lock().unwrap();
        let sample = |visible, x| CursorSample {
            visible: Some(visible),
            gamescope_grabbed: Some(true),
            gamescope_display: Some(3),
            gamescope_owner: Some(9),
            position: Some(X11PointerPosition {
                x,
                y: 17,
                width: 1600,
                height: 1200,
                buttons: 0,
                child_window: 0,
            }),
        };
        let screen_size = (1920.0, 1200.0);
        st.apply_fullscreen_cursor_sample(sample(false, 800), screen_size);
        assert!(st.gamescope_cursor_grabbed);
        assert!(st.cursor_zone_since.is_none());
        assert!(!st.cursor_peek);
        st.apply_fullscreen_cursor_sample(sample(true, 800), screen_size);
        assert!(!st.cursor_peek);
        st.cursor_zone_since = Some(Instant::now() - FS_PEEK_DWELL);
        st.apply_fullscreen_cursor_sample(sample(true, 800), screen_size);
        assert!(st.cursor_peek);
        assert_eq!(st.gamescope_input_target, Some((3, 9)));
        st.gamescope_pointer_captured = true;
        st.apply_fullscreen_cursor_sample(sample(false, 800), screen_size);
        assert!(st.cursor_peek);
        assert!(st.fs_cursor_visible);
        st.gamescope_pointer_captured = false;
        st.apply_fullscreen_cursor_sample(sample(true, 1200), screen_size);
        assert!(!st.cursor_peek);
        assert!(st.cursor_zone_since.is_none());
    }

}
