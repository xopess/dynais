use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::SystemTime;

use crate::calendar::local_now_parts;
use crate::desktop::which_bin;
use crate::fonts::is_known_clock_font;
use crate::security::{is_valid_hex_color, is_valid_repo_slug, sanitize_toml_str};
use crate::{APP_VERSION, DEFAULT_GITHUB_REPO};

const DEFAULT_MEDIA_EFFECT: &str = "aurora";

pub fn progress_effect(value: &str) -> &str {
    match value {
        "wave" | "shimmer" | "neon" | "particles" | "none" => value,
        _ => "gradient",
    }
}

pub fn progress_edge_effect(value: &str) -> &str {
    match value {
        "orbit" | "neon" | "spectrum" => value,
        _ => "none",
    }
}

pub fn progress_color_mode(value: &str) -> &str {
    if value == "custom" {
        "custom"
    } else {
        "theme"
    }
}

pub fn progress_custom_color(value: &str) -> &str {
    if is_valid_hex_color(value) {
        value.trim()
    } else {
        "#89b4fa"
    }
}

pub fn normalize_media_effect(value: &str) -> Option<&str> {
    match value {
        "prism" => Some("aurora"),
        "ripple" => Some("orbit"),
        "pulse" => Some("spectrum"),
        "aurora" | "orbit" | "spectrum" | "starfield" | "wave" | "particles" | "neon" | "none" => {
            Some(value)
        }
        _ => None,
    }
}

pub fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

pub fn config_dir() -> PathBuf {
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    PATH.get_or_init(|| {
        if let Some(xdg) = env::var_os("XDG_CONFIG_HOME") {
            let p = PathBuf::from(xdg);
            if !p.as_os_str().is_empty() {
                return p.join("dynais");
            }
        }
        home_dir().join(".config").join("dynais")
    })
    .clone()
}

pub fn share_dir() -> PathBuf {
    if let Some(xdg) = env::var_os("XDG_DATA_HOME") {
        let p = PathBuf::from(xdg);
        if !p.as_os_str().is_empty() {
            return p.join("dynais");
        }
    }
    home_dir().join(".local").join("share").join("dynais")
}

pub fn cache_dir() -> PathBuf {
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    PATH.get_or_init(|| {
        if let Some(xdg) = env::var_os("XDG_CACHE_HOME") {
            let p = PathBuf::from(xdg);
            if !p.as_os_str().is_empty() {
                return p.join("dynais");
            }
        }
        home_dir().join(".cache").join("dynais")
    })
    .clone()
}

pub fn bin_dir() -> PathBuf {
    home_dir().join(".local").join("bin")
}

pub fn runtime_dir() -> PathBuf {
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    PATH.get_or_init(|| crate::ipc::runtime().unwrap_or_else(|_| PathBuf::from("/dev/null/dynais")))
        .clone()
}

pub fn socket_path() -> PathBuf {
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    PATH.get_or_init(|| runtime_dir().join("dynais.sock"))
        .clone()
}

pub fn config_toml_path() -> PathBuf {
    config_dir().join("config.toml")
}

pub fn shortcuts_json_path() -> PathBuf {
    config_dir().join("shortcuts.json")
}

pub fn custom_themes_json_path() -> PathBuf {
    config_dir().join("custom_themes.json")
}

pub fn backups_dir() -> PathBuf {
    share_dir().join("backups")
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DynaisConfig {
    pub margin_top: i32,
    pub idle_mode: String,
    pub idle_width: i32,
    pub idle_height: i32,
    pub search_width: i32,
    pub scale_pct: i32,
    pub clock_24h: bool,
    pub show_shortcut_labels: bool,
    pub show_cc_tile_labels: bool,
    pub cc_close_on_outside_click: bool,
    pub cc_icon_navigation: bool,
    pub cc_btn_anim: String,
    pub cc_btn_anim_speed_ms: i32,
    pub bt_hide_unnamed: bool,
    pub power_lock: bool,
    pub power_suspend: bool,
    pub power_logout: bool,
    pub power_reboot: bool,
    pub power_poweroff: bool,
    pub power_compact: bool,
    pub show_osd: bool,
    pub osd_style: String,
    pub notif_click_activate: bool,
    pub island_sudo_prompt: bool,
    pub hide_in_fullscreen: bool,
    pub show_in_browser_fullscreen: bool,
    pub show_cpu: bool,
    pub show_ram: bool,
    pub show_battery: bool,
    pub anim_duration_ms: i32,
    pub progress_effect: String,
    pub progress_edge_effect: String,
    pub progress_color_mode: String,
    pub progress_custom_color: String,
    pub media_effect: String,
    pub dnd_glow_effect: String,
    pub dnd_glow_thickness: i32,
    pub dnd_glow_speed_ms: i32,
    pub media_collapse_ms: i32,
    pub slider_timeout_ms: i32,
    pub notification_timeout_ms: i32,
    pub hover_expand: bool,
    pub expand_on_track_change: bool,
    pub desktop_type_search: bool,
    pub suppress_de_search: bool,
    pub hotkey_search: String,
    pub hotkey_controls: String,
    pub hotkey_calendar: String,
    pub hotkey_tasks: String,
    pub hotkey_apps: String,
    pub hotkey_notifications: String,
    pub media_cc_click_mode: String,
    pub default_cc_tab: String,
    pub reduce_motion: bool,
    pub visualizer_bars: i32,
    pub monitor_follow: String,
    pub bg_color: String,
    pub bg_opacity: f64,
    pub accent_color: String,
    pub text_color: String,
    pub font_size: i32,
    pub clock_font: String,
    pub language: String,
    pub github_repo: String,
    pub auto_update: bool,
    pub update_check_interval_hours: i32,
}

impl Default for DynaisConfig {
    fn default() -> Self {
        Self {
            margin_top: 6,
            idle_mode: "pill".to_string(),
            idle_width: 92,
            idle_height: 24,
            search_width: 260,
            scale_pct: 100,
            clock_24h: true,
            show_shortcut_labels: true,
            show_cc_tile_labels: true,
            cc_close_on_outside_click: true,
            cc_icon_navigation: false,
            cc_btn_anim: "bounce".to_string(),
            cc_btn_anim_speed_ms: 240,
            bt_hide_unnamed: false,
            power_lock: true,
            power_suspend: true,
            power_logout: false,
            power_reboot: true,
            power_poweroff: true,
            power_compact: false,
            show_osd: true,
            osd_style: "classic".to_string(),
            notif_click_activate: true,
            island_sudo_prompt: false,
            hide_in_fullscreen: true,
            show_in_browser_fullscreen: false,
            show_cpu: true,
            show_ram: true,
            show_battery: true,
            anim_duration_ms: 220,
            progress_effect: progress_effect("").to_owned(),
            progress_edge_effect: progress_edge_effect("").to_owned(),
            progress_color_mode: progress_color_mode("").to_owned(),
            progress_custom_color: progress_custom_color("").to_owned(),
            media_effect: DEFAULT_MEDIA_EFFECT.to_string(),
            dnd_glow_effect: "breathe_inner".to_string(),
            dnd_glow_thickness: 3,
            dnd_glow_speed_ms: 2100,
            media_collapse_ms: 2800,
            slider_timeout_ms: 1400,
            notification_timeout_ms: 3200,
            hover_expand: true,
            expand_on_track_change: true,
            desktop_type_search: true,
            suppress_de_search: true,
            hotkey_search: String::new(),
            hotkey_controls: String::new(),
            hotkey_calendar: String::new(),
            hotkey_tasks: String::new(),
            hotkey_apps: String::new(),
            hotkey_notifications: String::new(),
            media_cc_click_mode: "double".to_string(),
            default_cc_tab: "controls".to_string(),
            reduce_motion: false,
            visualizer_bars: 14,
            monitor_follow: "focused".to_string(),
            bg_color: "#0d0e13".to_string(),
            bg_opacity: 0.95,
            accent_color: "#89b4fa".to_string(),
            text_color: "#f8fafc".to_string(),
            font_size: 11,
            clock_font: "original".to_string(),
            language: "tr".to_string(),
            github_repo: DEFAULT_GITHUB_REPO.to_string(),
            auto_update: true,
            update_check_interval_hours: 24,
        }
    }
}

pub fn load_config() -> DynaisConfig {
    if config_dir().join(".restore.pending").exists() {
        let _ = finish_restore();
    }

    read_config_revision(None).unwrap_or_default()
}

fn revision(text: &str) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

// Compare and parse the very same bytes, even across a concurrent atomic rename.
pub fn read_config_revision(expected: Option<&str>) -> Option<DynaisConfig> {
    let text = fs::read_to_string(config_toml_path()).ok()?;
    if expected.is_some_and(|id| id != revision(&text)) {
        return None;
    }
    Some(parse_config(&text))
}

// Flat TOML subset written by save_config_revision. A # inside a quoted
// value (especially a colour) is data, not a comment.
fn config_value(raw: &str) -> Option<&str> {
    let s = raw.trim();
    let Some(quote @ ('\'' | '"')) = s.chars().next() else {
        return Some(s.split('#').next()?.trim_end());
    };
    let mut escaped = false;
    for (i, ch) in s.char_indices().skip(1) {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' && quote == '"' {
            escaped = true;
            continue;
        }
        if ch == quote {
            let suffix = s[i + 1..].trim_start();
            return (suffix.is_empty() || suffix.starts_with('#')).then_some(&s[1..i]);
        }
    }
    None
}

fn parse_config(text: &str) -> DynaisConfig {
    let mut map = serde_json::Map::new();
    for line in text
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
    {
        let Some((key, raw)) = line.split_once('=') else {
            continue;
        };
        if let Some(v) = config_value(raw) {
            map.insert(key.trim().to_string(), Value::String(v.to_owned()));
        }
    }
    validate_and_sanitize_config(&Value::Object(map))
}

// Only the final rename matches the config watcher's exact basename filter.
pub fn replace_config_file(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if crate::boundary::failed() {
        return Err(std::io::Error::other("Refusing to persist invalid state"));
    }
    use std::io::Write;
    let dir = target
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    // Exclusive create_new in the destination directory. Persist only after fsync.
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist(target).map_err(|e| e.error)?;
    fs::File::open(dir)?.sync_all()
}

pub fn save_config(cfg: &DynaisConfig) -> std::io::Result<()> {
    save_config_revision(cfg).map(drop)
}

pub fn save_config_revision(cfg: &DynaisConfig) -> std::io::Result<String> {
    let dir = config_dir();
    fs::create_dir_all(&dir)?;
    let content = format!(
        "# DynaIS Dynamic Island Configuration\n\
margin_top = {}\n\
idle_mode = \"{}\"\n\
idle_width = {}\n\
idle_height = {}\n\
search_width = {}\n\
scale_pct = {}\n\
clock_24h = {}\n\
show_shortcut_labels = {}\n\
show_cc_tile_labels = {}\n\
cc_close_on_outside_click = {}\n\
cc_icon_navigation = {}\n\
cc_btn_anim = \"{}\"\n\
cc_btn_anim_speed_ms = {}\n\
bt_hide_unnamed = {}\n\
power_lock = {}\n\
power_suspend = {}\n\
power_logout = {}\n\
power_reboot = {}\n\
power_poweroff = {}\n\
power_compact = {}\n\
show_osd = {}\n\
osd_style = \"{}\"\n\
notif_click_activate = {}\n\
island_sudo_prompt = {}\n\
hide_in_fullscreen = {}\n\
show_in_browser_fullscreen = {}\n\
show_cpu = {}\n\
show_ram = {}\n\
show_battery = {}\n\
anim_duration_ms = {}\n\
progress_effect = \"{}\"\n\
progress_edge_effect = \"{}\"\n\
progress_color_mode = \"{}\"\n\
progress_custom_color = \"{}\"\n\
media_effect = \"{}\"\n\
dnd_glow_effect = \"{}\"\n\
dnd_glow_thickness = {}\n\
dnd_glow_speed_ms = {}\n\
media_collapse_ms = {}\n\
slider_timeout_ms = {}\n\
notification_timeout_ms = {}\n\
hover_expand = {}\n\
expand_on_track_change = {}\n\
desktop_type_search = {}\n\
suppress_de_search = {}\n\
hotkey_search = \"{}\"\n\
hotkey_controls = \"{}\"\n\
hotkey_calendar = \"{}\"\n\
hotkey_tasks = \"{}\"\n\
hotkey_apps = \"{}\"\n\
hotkey_notifications = \"{}\"\n\
media_cc_click_mode = \"{}\"\n\
default_cc_tab = \"{}\"\n\
reduce_motion = {}\n\
visualizer_bars = {}\n\
monitor_follow = \"{}\"\n\
bg_color = \"{}\"\n\
bg_opacity = {:.2}\n\
accent_color = \"{}\"\n\
text_color = \"{}\"\n\
font_size = {}\n\
clock_font = \"{}\"\n\
language = \"{}\"\n\
github_repo = \"{}\"\n\
auto_update = {}\n\
update_check_interval_hours = {}\n",
        cfg.margin_top,
        sanitize_toml_str(&cfg.idle_mode, 16),
        cfg.idle_width,
        cfg.idle_height,
        cfg.search_width,
        cfg.scale_pct,
        cfg.clock_24h,
        cfg.show_shortcut_labels,
        cfg.show_cc_tile_labels,
        cfg.cc_close_on_outside_click,
        cfg.cc_icon_navigation,
        sanitize_toml_str(&cfg.cc_btn_anim, 20),
        cfg.cc_btn_anim_speed_ms,
        cfg.bt_hide_unnamed,
        cfg.power_lock,
        cfg.power_suspend,
        cfg.power_logout,
        cfg.power_reboot,
        cfg.power_poweroff,
        cfg.power_compact,
        cfg.show_osd,
        if cfg.osd_style == "fill" {
            "fill"
        } else {
            "classic"
        },
        cfg.notif_click_activate,
        cfg.island_sudo_prompt,
        cfg.hide_in_fullscreen,
        cfg.show_in_browser_fullscreen,
        cfg.show_cpu,
        cfg.show_ram,
        cfg.show_battery,
        cfg.anim_duration_ms,
        progress_effect(&cfg.progress_effect),
        progress_edge_effect(&cfg.progress_edge_effect),
        progress_color_mode(&cfg.progress_color_mode),
        progress_custom_color(&cfg.progress_custom_color),
        normalize_media_effect(&cfg.media_effect).unwrap_or(DEFAULT_MEDIA_EFFECT),
        sanitize_toml_str(&cfg.dnd_glow_effect, 24),
        cfg.dnd_glow_thickness,
        cfg.dnd_glow_speed_ms,
        cfg.media_collapse_ms,
        cfg.slider_timeout_ms,
        cfg.notification_timeout_ms,
        cfg.hover_expand,
        cfg.expand_on_track_change,
        cfg.desktop_type_search,
        cfg.suppress_de_search,
        sanitize_toml_str(&cfg.hotkey_search, 48),
        sanitize_toml_str(&cfg.hotkey_controls, 48),
        sanitize_toml_str(&cfg.hotkey_calendar, 48),
        sanitize_toml_str(&cfg.hotkey_tasks, 48),
        sanitize_toml_str(&cfg.hotkey_apps, 48),
        sanitize_toml_str(&cfg.hotkey_notifications, 48),
        sanitize_toml_str(&cfg.media_cc_click_mode, 16),
        sanitize_toml_str(&cfg.default_cc_tab, 24),
        cfg.reduce_motion,
        cfg.visualizer_bars,
        sanitize_toml_str(&cfg.monitor_follow, 24),
        sanitize_toml_str(&cfg.bg_color, 16),
        cfg.bg_opacity,
        sanitize_toml_str(&cfg.accent_color, 16),
        sanitize_toml_str(&cfg.text_color, 16),
        cfg.font_size,
        sanitize_toml_str(&cfg.clock_font, 40),
        sanitize_toml_str(&cfg.language, 12),
        sanitize_toml_str(&cfg.github_repo, 128),
        cfg.auto_update,
        cfg.update_check_interval_hours.clamp(1, 720),
    );
    let target = config_toml_path();
    replace_config_file(&target, content.as_bytes())?;
    Ok(revision(&content))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Shortcut {
    #[serde(default)]
    pub hidden: bool,
    pub name: String,
    pub icon: String,
    pub cmd: String,
}

fn detect_default_cmd(candidates: &[&str], fallback: &str) -> String {
    for &c in candidates {
        if let Some(bin) = c.split_whitespace().next() {
            if which_bin(bin).is_some() {
                return c.to_string();
            }
        }
    }
    fallback.to_string()
}

pub fn default_shortcuts() -> Vec<Shortcut> {
    vec![
        Shortcut {
            hidden: false,
            name: "Tarayıcı".to_string(),
            icon: "web-browser".to_string(),
            cmd: detect_default_cmd(
                &[
                    "google-chrome-stable",
                    "firefox",
                    "brave",
                    "chromium",
                    "xdg-open https://google.com",
                ],
                "xdg-open https://google.com",
            ),
        },
        Shortcut {
            hidden: false,
            name: "Dosyalar".to_string(),
            icon: "system-file-manager".to_string(),
            cmd: detect_default_cmd(
                &["dolphin", "nautilus", "thunar", "nemo", "pcmanfm", "caja"],
                "xdg-open .",
            ),
        },
        Shortcut {
            hidden: false,
            name: "Terminal".to_string(),
            icon: "utilities-terminal".to_string(),
            cmd: detect_default_cmd(
                &[
                    "konsole",
                    "ptyxis",
                    "kgx",
                    "gnome-terminal",
                    "xfce4-terminal",
                    "kitty",
                    "alacritty",
                    "foot",
                    "wezterm",
                    "xterm",
                ],
                "xterm",
            ),
        },
        Shortcut {
            hidden: false,
            name: "Discord".to_string(),
            icon: "discord".to_string(),
            cmd: "discord".to_string(),
        },
        Shortcut {
            hidden: false,
            name: "Steam".to_string(),
            icon: "steam".to_string(),
            cmd: "steam".to_string(),
        },
    ]
}

pub fn load_shortcuts_raw() -> Vec<Shortcut> {
    let path = shortcuts_json_path();
    if let Ok(txt) = fs::read_to_string(&path) {
        if let Ok(arr) = serde_json::from_str::<Vec<Value>>(&txt) {
            let mut out = Vec::new();
            for item in arr {
                let Some(obj) = item.as_object() else {
                    continue;
                };
                let cmd = obj
                    .get("cmd")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if cmd.is_empty() {
                    continue;
                }
                let name = obj
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Uygulama")
                    .to_string();
                let icon = obj
                    .get("icon")
                    .and_then(|v| v.as_str())
                    .unwrap_or("application-x-executable")
                    .to_string();
                let hidden = obj.get("hidden").and_then(Value::as_bool).unwrap_or(false);
                out.push(Shortcut {
                    name,
                    icon,
                    cmd,
                    hidden,
                });
            }
            return out;
        }
    }
    let defs = default_shortcuts();
    let _ = save_shortcuts_raw(&defs);
    defs
}

pub fn save_shortcuts_raw(shortcuts: &[Shortcut]) -> std::io::Result<()> {
    let dir = config_dir();
    fs::create_dir_all(&dir)?;
    let mut txt = serde_json::to_string_pretty(shortcuts).unwrap_or_else(|_| "[]".to_string());
    txt.push('\n');
    let target = shortcuts_json_path();
    replace_config_file(&target, txt.as_bytes())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomTheme {
    pub name: String,
    pub bg: String,
    pub accent: String,
    pub text: String,
    pub opacity: i32,
}

pub const BUILTIN_THEMES: &[(&str, &str, &str, &str, i32)] = &[
    ("OLED Pure Black", "#08090c", "#89b4fa", "#f8fafc", 96),
    ("Catppuccin Mocha", "#1e1e2e", "#cba6f7", "#cdd6f4", 95),
    ("Frosted Glass", "#0f172a", "#38bdf8", "#f1f5f9", 82),
    ("Cyberpunk Neon", "#0d0221", "#ff2a85", "#00f0ff", 94),
    ("Dracula", "#282a36", "#bd93f9", "#f8f8f2", 95),
    ("Nord Aurora", "#2e3440", "#88c0d0", "#eceff4", 94),
    ("Tokyo Night", "#1a1b26", "#7aa2f7", "#c0caf5", 95),
    ("Gruvbox Dark", "#282828", "#fabd2f", "#ebdbb2", 95),
    ("Sunset Rose", "#1f131a", "#fb7185", "#ffe4e6", 93),
];

pub fn load_custom_themes() -> Vec<CustomTheme> {
    let path = custom_themes_json_path();
    let Ok(txt) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<CustomTheme>>(&txt).unwrap_or_default()
}

pub fn save_custom_themes(themes: &[CustomTheme]) -> std::io::Result<()> {
    let dir = config_dir();
    fs::create_dir_all(&dir)?;
    let txt = serde_json::to_string_pretty(themes).unwrap_or_else(|_| "[]".to_string());
    replace_config_file(&custom_themes_json_path(), txt.as_bytes())
}

// --- Control Center Layout Persistence ---

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CcLayout {
    pub tab_order: Vec<String>,
    #[serde(default)]
    pub hidden_tiles: Vec<String>,
    pub controls_tiles: Vec<String>,
    pub apps_tiles: Vec<String>,
    pub controls_tile_style: String,
    pub apps_tile_style: String,
    pub controls_sections: Vec<String>,
    pub controls_hidden: Vec<String>,
    pub apps_sections: Vec<String>,
    pub apps_hidden: Vec<String>,
    pub shortcut_size: String,
}

impl Default for CcLayout {
    fn default() -> Self {
        Self {
            tab_order: vec![
                "calendar".into(),
                "tasks".into(),
                "controls".into(),
                "apps".into(),
                "notifications".into(),
            ],
            hidden_tiles: Vec::new(),
            controls_tiles: vec![
                "wifi".into(),
                "bluetooth".into(),
                "dnd".into(),
                "powerprofile".into(),
            ],
            apps_tiles: vec!["hotspot".into(), "caffeine".into(), "airplane".into()],
            controls_tile_style: "normal".into(),
            apps_tile_style: "normal".into(),
            controls_sections: vec![
                "tiles".into(),
                "volume".into(),
                "brightness".into(),
                "media".into(),
            ],
            controls_hidden: Vec::new(),
            apps_sections: vec!["tiles".into(), "shortcuts".into()],
            apps_hidden: Vec::new(),
            shortcut_size: "normal".into(),
        }
    }
}

pub fn load_cc_layout() -> CcLayout {
    fs::read_to_string(config_dir().join("cc_layout.json"))
        .ok()
        .and_then(|txt| serde_json::from_str(&txt).ok())
        .map(|raw| normalize_layout(&raw))
        .unwrap_or_default()
}

fn normalize_layout(raw: &Value) -> CcLayout {
    let mut base = CcLayout::default();
    let all_tabs = ["calendar", "tasks", "controls", "apps", "notifications"];
    let all_tiles = [
        "wifi",
        "bluetooth",
        "dnd",
        "powerprofile",
        "hotspot",
        "caffeine",
        "airplane",
    ];
    fn map_legacy_tile(s: &str) -> &str {
        match s {
            "nightlight" => "caffeine",
            other => other,
        }
    }
    let ctrl_secs = ["tiles", "volume", "brightness", "media"];
    let apps_secs = ["tiles", "shortcuts"];

    let Some(obj) = raw.as_object() else {
        return base;
    };

    if let Some(arr) = obj.get("tab_order").and_then(|v| v.as_array()) {
        let mut t_ord: Vec<String> = arr
            .iter()
            .filter_map(|v| v.as_str())
            .filter(|s| all_tabs.contains(s))
            .map(String::from)
            .collect();
        for &t in &all_tabs {
            if !t_ord.iter().any(|x| x == t) {
                t_ord.push(t.to_string());
            }
        }
        base.tab_order = t_ord;
    }

    let mut c_tiles = Vec::new();
    if let Some(arr) = obj.get("controls_tiles").and_then(|v| v.as_array()) {
        for raw_s in arr.iter().filter_map(|v| v.as_str()) {
            let s = map_legacy_tile(raw_s);
            if all_tiles.contains(&s) && !c_tiles.iter().any(|x| x == s) {
                c_tiles.push(s.to_string());
            }
        }
    } else {
        c_tiles = base.controls_tiles.clone();
    }

    let mut a_tiles = Vec::new();
    if let Some(arr) = obj.get("apps_tiles").and_then(|v| v.as_array()) {
        for raw_s in arr.iter().filter_map(|v| v.as_str()) {
            let s = map_legacy_tile(raw_s);
            if all_tiles.contains(&s)
                && !c_tiles.iter().any(|x| x == s)
                && !a_tiles.iter().any(|x| x == s)
            {
                a_tiles.push(s.to_string());
            }
        }
    } else {
        for s in &base.apps_tiles {
            if !c_tiles.contains(s) {
                a_tiles.push(s.clone());
            }
        }
    }
    for &t in &all_tiles {
        if !c_tiles.iter().any(|x| x == t) && !a_tiles.iter().any(|x| x == t) {
            a_tiles.push(t.to_string());
        }
    }
    if let Some(arr) = obj.get("hidden_tiles").and_then(Value::as_array) {
        base.hidden_tiles = arr
            .iter()
            .filter_map(Value::as_str)
            .filter(|s| all_tiles.contains(s))
            .map(str::to_owned)
            .collect();
    }
    base.controls_tiles = c_tiles;
    base.apps_tiles = a_tiles;

    for (key, dst) in [
        ("controls_tile_style", &mut base.controls_tile_style),
        ("apps_tile_style", &mut base.apps_tile_style),
        ("shortcut_size", &mut base.shortcut_size),
    ] {
        if let Some(s) = obj.get(key).and_then(|v| v.as_str()) {
            if matches!(s, "compact" | "normal" | "large") {
                *dst = s.to_string();
            }
        }
    }

    if let Some(arr) = obj.get("controls_sections").and_then(|v| v.as_array()) {
        let mut cs: Vec<String> = arr
            .iter()
            .filter_map(|v| v.as_str())
            .filter(|s| ctrl_secs.contains(s))
            .map(String::from)
            .collect();
        for &s in &ctrl_secs {
            if !cs.iter().any(|x| x == s) {
                cs.push(s.to_string());
            }
        }
        base.controls_sections = cs;
    }
    if let Some(arr) = obj.get("controls_hidden").and_then(|v| v.as_array()) {
        base.controls_hidden = arr
            .iter()
            .filter_map(|v| v.as_str())
            .filter(|s| ctrl_secs.contains(s))
            .map(String::from)
            .collect();
    }

    if let Some(arr) = obj.get("apps_sections").and_then(|v| v.as_array()) {
        let mut aps: Vec<String> = arr
            .iter()
            .filter_map(|v| v.as_str())
            .filter(|s| apps_secs.contains(s))
            .map(String::from)
            .collect();
        for &s in &apps_secs {
            if !aps.iter().any(|x| x == s) {
                aps.push(s.to_string());
            }
        }
        base.apps_sections = aps;
    }
    if let Some(arr) = obj.get("apps_hidden").and_then(|v| v.as_array()) {
        base.apps_hidden = arr
            .iter()
            .filter_map(|v| v.as_str())
            .filter(|s| apps_secs.contains(s))
            .map(String::from)
            .collect();
    }

    for list in [
        &mut base.tab_order,
        &mut base.hidden_tiles,
        &mut base.controls_sections,
        &mut base.apps_sections,
        &mut base.controls_hidden,
        &mut base.apps_hidden,
    ] {
        let mut seen = std::collections::HashSet::new();
        list.retain(|s| seen.insert(s.clone()));
    }
    base
}

pub fn save_cc_layout(layout: &CcLayout) {
    let _ = write_layout(layout);
}

fn write_layout(layout: &CcLayout) -> std::io::Result<()> {
    let dir = config_dir();
    fs::create_dir_all(&dir)?;
    replace_config_file(
        &dir.join("cc_layout.json"),
        &serde_json::to_vec_pretty(layout)?,
    )
}

// --- Backup & Restore Validation ---

pub fn validate_and_sanitize_config(raw: &Value) -> DynaisConfig {
    let mut clean = DynaisConfig::default();
    let Some(obj) = raw.as_object() else {
        return clean;
    };

    let get_i32 = |k: &str, lo: i32, hi: i32, fallback: i32| -> i32 {
        obj.get(k)
            .and_then(|v| v.as_i64().or_else(|| v.as_str()?.parse().ok()))
            .map(|n| n.clamp(i64::from(lo), i64::from(hi)) as i32)
            .unwrap_or(fallback)
    };
    let get_bool = |k: &str, fallback: bool| -> bool {
        obj.get(k)
            .and_then(|v| {
                v.as_bool()
                    .or_else(|| Some(v.as_str()?.eq_ignore_ascii_case("true")))
            })
            .unwrap_or(fallback)
    };

    clean.margin_top = get_i32("margin_top", 0, 100, clean.margin_top);
    clean.idle_width = get_i32("idle_width", 50, 300, clean.idle_width);
    clean.idle_height = get_i32("idle_height", 16, 64, clean.idle_height);
    clean.search_width = get_i32("search_width", 120, 600, clean.search_width);
    clean.scale_pct = get_i32("scale_pct", 50, 200, clean.scale_pct);
    clean.anim_duration_ms = get_i32("anim_duration_ms", 40, 1200, clean.anim_duration_ms);
    clean.dnd_glow_thickness = get_i32("dnd_glow_thickness", 1, 10, clean.dnd_glow_thickness);
    clean.dnd_glow_speed_ms = get_i32("dnd_glow_speed_ms", 500, 6000, clean.dnd_glow_speed_ms);
    clean.media_collapse_ms = get_i32("media_collapse_ms", 500, 30000, clean.media_collapse_ms);
    clean.slider_timeout_ms = get_i32("slider_timeout_ms", 400, 15000, clean.slider_timeout_ms);
    clean.notification_timeout_ms = get_i32(
        "notification_timeout_ms",
        500,
        30000,
        clean.notification_timeout_ms,
    );
    clean.visualizer_bars = get_i32("visualizer_bars", 4, 32, clean.visualizer_bars);
    clean.font_size = get_i32("font_size", 8, 24, clean.font_size);

    clean.clock_24h = get_bool("clock_24h", clean.clock_24h);
    clean.show_shortcut_labels = get_bool("show_shortcut_labels", clean.show_shortcut_labels);
    clean.show_cc_tile_labels = get_bool("show_cc_tile_labels", clean.show_cc_tile_labels);
    clean.cc_icon_navigation = get_bool("cc_icon_navigation", clean.cc_icon_navigation);
    clean.cc_close_on_outside_click =
        get_bool("cc_close_on_outside_click", clean.cc_close_on_outside_click);
    clean.cc_btn_anim_speed_ms =
        get_i32("cc_btn_anim_speed_ms", 80, 800, clean.cc_btn_anim_speed_ms);
    if let Some(s) = obj.get("cc_btn_anim").and_then(|v| v.as_str()) {
        if matches!(
            s,
            "bounce" | "pulse" | "flip" | "glow" | "shake" | "press" | "none"
        ) {
            clean.cc_btn_anim = s.to_string();
        }
    }
    clean.bt_hide_unnamed = get_bool("bt_hide_unnamed", clean.bt_hide_unnamed);
    clean.power_lock = get_bool("power_lock", clean.power_lock);
    clean.power_suspend = get_bool("power_suspend", clean.power_suspend);
    clean.power_logout = get_bool("power_logout", clean.power_logout);
    clean.power_reboot = get_bool("power_reboot", clean.power_reboot);
    clean.power_poweroff = get_bool("power_poweroff", clean.power_poweroff);
    clean.power_compact = get_bool("power_compact", clean.power_compact);
    clean.show_osd = get_bool("show_osd", clean.show_osd);
    if let Some(s) = obj.get("osd_style").and_then(|v| v.as_str()) {
        clean.osd_style = if s == "fill" {
            "fill".into()
        } else {
            "classic".into()
        };
    }
    clean.notif_click_activate = get_bool("notif_click_activate", clean.notif_click_activate);
    clean.island_sudo_prompt = get_bool("island_sudo_prompt", clean.island_sudo_prompt);
    clean.hide_in_fullscreen = get_bool("hide_in_fullscreen", clean.hide_in_fullscreen);
    clean.show_in_browser_fullscreen = get_bool(
        "show_in_browser_fullscreen",
        clean.show_in_browser_fullscreen,
    );
    clean.show_cpu = get_bool("show_cpu", clean.show_cpu);
    clean.show_ram = get_bool("show_ram", clean.show_ram);
    clean.show_battery = get_bool("show_battery", clean.show_battery);
    clean.hover_expand = get_bool("hover_expand", clean.hover_expand);
    clean.expand_on_track_change = get_bool("expand_on_track_change", clean.expand_on_track_change);
    clean.desktop_type_search = get_bool("desktop_type_search", clean.desktop_type_search);
    clean.suppress_de_search = get_bool("suppress_de_search", clean.suppress_de_search);
    for (k, dst) in [
        ("hotkey_search", &mut clean.hotkey_search),
        ("hotkey_controls", &mut clean.hotkey_controls),
        ("hotkey_calendar", &mut clean.hotkey_calendar),
        ("hotkey_tasks", &mut clean.hotkey_tasks),
        ("hotkey_apps", &mut clean.hotkey_apps),
        ("hotkey_notifications", &mut clean.hotkey_notifications),
    ] {
        if let Some(s) = obj.get(k).and_then(|v| v.as_str()) {
            *dst = sanitize_toml_str(s, 48);
        }
    }
    if let Some(mode @ ("focused" | "primary")) = obj.get("monitor_follow").and_then(Value::as_str)
    {
        clean.monitor_follow = mode.into();
    }
    clean.reduce_motion = get_bool("reduce_motion", clean.reduce_motion);

    if let Some(op) = obj
        .get("bg_opacity")
        .and_then(|v| v.as_f64().or_else(|| v.as_str()?.parse().ok()))
    {
        if op.is_finite() {
            clean.bg_opacity = op.clamp(0.20, 1.0);
        }
    }

    for (k, dst) in [
        ("bg_color", &mut clean.bg_color),
        ("accent_color", &mut clean.accent_color),
        ("text_color", &mut clean.text_color),
    ] {
        if let Some(s) = obj.get(k).and_then(|v| v.as_str()) {
            let trimmed = s.trim();
            if is_valid_hex_color(trimmed) {
                *dst = trimmed.to_string();
            }
        }
    }

    if let Some(s) = obj.get("idle_mode").and_then(|v| v.as_str()) {
        if matches!(s, "pill" | "hidden") {
            clean.idle_mode = s.to_string();
        }
    }
    if let Some(value) = obj.get("progress_effect").and_then(Value::as_str) {
        clean.progress_effect = progress_effect(value).to_owned();
    }
    if let Some(value) = obj.get("progress_edge_effect").and_then(Value::as_str) {
        clean.progress_edge_effect = progress_edge_effect(value).to_owned();
    }
    if let Some(value) = obj.get("progress_color_mode").and_then(Value::as_str) {
        clean.progress_color_mode = progress_color_mode(value).to_owned();
    }
    if let Some(value) = obj.get("progress_custom_color").and_then(Value::as_str) {
        clean.progress_custom_color = progress_custom_color(value).to_owned();
    }
    if let Some(effect) = obj
        .get("media_effect")
        .and_then(Value::as_str)
        .and_then(normalize_media_effect)
    {
        clean.media_effect = effect.to_string();
    }
    if let Some(s) = obj.get("dnd_glow_effect").and_then(|v| v.as_str()) {
        clean.dnd_glow_effect = match s {
            "pulse" => "breathe_edge".to_string(),
            "sides" | "wave" => "wave_inner".to_string(),
            "shimmer" => "shimmer_edge".to_string(),
            "breathe_inner" | "breathe_edge" | "orbit" | "wave_inner" | "shimmer_inner"
            | "shimmer_edge" | "none" => s.to_string(),
            _ => clean.dnd_glow_effect,
        };
    }
    if let Some(s) = obj.get("media_cc_click_mode").and_then(|v| v.as_str()) {
        if matches!(s, "double" | "single") {
            clean.media_cc_click_mode = s.to_string();
        }
    }
    if let Some(s) = obj.get("default_cc_tab").and_then(|v| v.as_str()) {
        if matches!(
            s,
            "controls" | "calendar" | "tasks" | "apps" | "notifications"
        ) {
            clean.default_cc_tab = s.to_string();
        }
    }
    if let Some(s) = obj.get("clock_font").and_then(|v| v.as_str()) {
        if is_known_clock_font(s) {
            clean.clock_font = s.to_string();
        }
    }
    if let Some(s) = obj.get("language").and_then(|v| v.as_str()) {
        let lang = sanitize_toml_str(s, 12);
        if (2..=8).contains(&lang.len())
            && lang.chars().all(|c| c.is_ascii_alphabetic() || c == '_')
        {
            clean.language = lang;
        }
    }
    if let Some(s) = obj.get("github_repo").and_then(|v| v.as_str()) {
        let repo = sanitize_toml_str(s, 128);
        if repo.is_empty() || is_valid_repo_slug(&repo) {
            clean.github_repo = repo;
        }
    }
    clean.auto_update = get_bool("auto_update", clean.auto_update);
    clean.update_check_interval_hours = get_i32(
        "update_check_interval_hours",
        1,
        720,
        clean.update_check_interval_hours,
    );

    clean
}

pub fn validate_and_sanitize_shortcuts(raw: &Value) -> Vec<Shortcut> {
    let Some(arr) = raw.as_array() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in arr.iter().take(24) {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let name_s = sanitize_toml_str(
            obj.get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("Uygulama"),
            40,
        );
        let icon_s = sanitize_toml_str(
            obj.get("icon")
                .and_then(|v| v.as_str())
                .unwrap_or("application-x-executable"),
            80,
        );
        let cmd_s: String = obj
            .get("cmd")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .chars()
            .filter(|&c| c != '\r' && c != '\n')
            .collect::<String>()
            .trim()
            .chars()
            .take(256)
            .collect();
        if !cmd_s.is_empty() {
            out.push(Shortcut {
                hidden: obj.get("hidden").and_then(Value::as_bool).unwrap_or(false),
                name: if name_s.is_empty() {
                    "Uygulama".into()
                } else {
                    name_s
                },
                icon: if icon_s.is_empty() {
                    "application-x-executable".into()
                } else {
                    icon_s
                },
                cmd: cmd_s,
            });
        }
    }
    out
}

fn backup_payload(cfg: &DynaisConfig, shortcuts: &[Shortcut]) -> Result<Vec<u8>, String> {
    let (y, mo, d, h, mi, s, _) = local_now_parts();
    let created_at = format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", y, mo, d, h, mi, s);
    let payload = serde_json::json!({
        "app": "dynais",
        "format_version": 2,
        "app_version": APP_VERSION,
        "created_at": created_at,
        "config": cfg,
        "shortcuts": shortcuts,
        "custom_themes":load_custom_themes(),
        "cc_layout":load_cc_layout(),
    });
    let mut txt = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
    txt.push('\n');
    if txt.len() > 1024 * 1024 {
        return Err("Backup exceeds 1 MiB".into());
    }
    Ok(txt.into_bytes())
}

pub fn export_backup_to_file(
    dest_path: &Path,
    cfg: &DynaisConfig,
    shortcuts: &[Shortcut],
) -> Result<PathBuf, String> {
    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    replace_config_file(dest_path, &backup_payload(cfg, shortcuts)?).map_err(|e| e.to_string())?;
    Ok(dest_path.to_path_buf())
}

/// Legacy API only imports preferences. Commands require a separate preview and consent.
pub fn import_backup_from_file(path: &Path) -> Result<(DynaisConfig, Vec<Shortcut>), String> {
    Ok((preview_backup(path, &load_config())?.cfg, Vec::new()))
}

#[derive(Serialize, Deserialize)]
pub struct ImportPreview {
    pub custom_themes: Option<Vec<CustomTheme>>,
    pub cc_layout: Option<CcLayout>,
    pub cfg: DynaisConfig,
    pub shortcuts: Option<Vec<Shortcut>>,
}

pub fn preview_backup(src_path: &Path, current: &DynaisConfig) -> Result<ImportPreview, String> {
    use std::os::unix::fs::OpenOptionsExt;
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(src_path)
        .map_err(|e| e.to_string())?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Not a regular backup".into());
    }
    let data: Value = serde_json::from_slice(&crate::security::read_limited(file, 1024 * 1024)?)
        .map_err(|e| e.to_string())?;
    if data["app"] != "dynais"
        || data.get("format_version").is_some_and(|v| v != 1 && v != 2)
        || !data["config"].is_object()
    {
        return Err("Invalid DynaIS backup file format".into());
    }
    let mut cfg = validate_and_sanitize_config(&data["config"]);
    cfg.github_repo = current.github_repo.clone();
    cfg.auto_update = current.auto_update;
    cfg.update_check_interval_hours = current.update_check_interval_hours;
    cfg.island_sudo_prompt = current.island_sudo_prompt;
    if !matches!(
        data["config"]["monitor_follow"].as_str(),
        Some("primary" | "focused")
    ) {
        cfg.monitor_follow = current.monitor_follow.clone();
    }
    let custom_themes = data
        .get("custom_themes")
        .map(|raw| {
            let themes: Vec<CustomTheme> =
                serde_json::from_value(raw.clone()).map_err(|_| "Invalid themes")?;
            for theme in &themes {
                if theme.name.trim().is_empty()
                    || theme.name.chars().any(char::is_control)
                    || [&theme.bg, &theme.accent, &theme.text]
                        .iter()
                        .any(|s| !is_valid_hex_color(s))
                    || !(20..=100).contains(&theme.opacity)
                {
                    return Err("Invalid theme");
                }
            }
            Ok(themes)
        })
        .transpose()?;
    let cc_layout = data
        .get("cc_layout")
        .map(|raw| {
            let layout =
                serde_json::from_value::<CcLayout>(raw.clone()).map_err(|_| "Invalid layout")?;
            if normalize_layout(raw) != layout {
                return Err("Invalid layout entries");
            }
            Ok(layout)
        })
        .transpose()?;
    let shortcuts = if let Some(raw) = data.get("shortcuts") {
        let a = raw.as_array().ok_or("Invalid shortcuts")?;
        if a.len() > 24
            || a.iter().any(|x| {
                x["cmd"].as_str().is_none_or(|c| {
                    c.trim().is_empty()
                        || c.chars().count() > 256
                        || c.chars().any(|ch| {
                            ch.is_control()
                                || matches!(ch,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                        })
                })
            })
        {
            return Err("Invalid shortcut command".into());
        }
        Some(validate_and_sanitize_shortcuts(raw))
    } else {
        None
    };
    Ok(ImportPreview {
        cfg,
        shortcuts,
        custom_themes,
        cc_layout,
    })
}

pub fn create_quick_backup(
    cfg: &DynaisConfig,
    shortcuts: &[Shortcut],
    tag: &str,
) -> Result<PathBuf, String> {
    let dir = backups_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    let safe_tag: String = tag
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(20)
        .collect();
    let tag_final = if safe_tag.is_empty() {
        "snapshot"
    } else {
        &safe_tag
    };
    let (y, mo, d, h, mi, s, _) = local_now_parts();
    // A random, exclusively created name also works across concurrent writers.
    let prefix = format!("dynais_{tag_final}_{y:04}{mo:02}{d:02}_{h:02}{mi:02}{s:02}_");
    let payload = backup_payload(cfg, shortcuts)?;
    let dest = (|| -> std::io::Result<PathBuf> {
        use std::io::Write;
        let mut temp = tempfile::NamedTempFile::new_in(&dir)?;
        temp.write_all(&payload)?;
        temp.as_file().sync_all()?;
        let name = temp.path().file_name().unwrap().to_string_lossy();
        let dest = dir.join(format!("{prefix}{name}.json"));
        if crate::boundary::failed() {
            return Err(std::io::Error::other("Invalid state"));
        }
        temp.persist_noclobber(&dest).map_err(|e| e.error)?;
        fs::File::open(&dir)?.sync_all()?;
        Ok(dest)
    })()
    .map_err(|e| e.to_string())?;

    // Keep the just-created file even on filesystems with coarse timestamp precision.
    if let Ok(rd) = fs::read_dir(&dir) {
        let mut files: Vec<(SystemTime, PathBuf)> = rd
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with("dynais_") && n.ends_with(".json"))
                    .unwrap_or(false)
            })
            .filter_map(|p| {
                let m = p.metadata().ok()?.modified().ok()?;
                Some((m, p))
            })
            .collect();
        files.sort_by_key(|(mtime, path)| (path != &dest, std::cmp::Reverse(*mtime)));
        for (_, old) in files.into_iter().skip(15) {
            let _ = fs::remove_file(old);
        }
    }

    Ok(dest)
}

pub fn get_latest_quick_backup_path() -> Option<PathBuf> {
    let dir = backups_dir();
    let rd = fs::read_dir(&dir).ok()?;
    let mut files: Vec<(SystemTime, PathBuf)> = rd
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with("dynais_") && n.ends_with(".json"))
                .unwrap_or(false)
        })
        .filter_map(|p| {
            let m = p.metadata().ok()?.modified().ok()?;
            Some((m, p))
        })
        .collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files.into_iter().next().map(|(_, p)| p)
}

pub fn translations_to_json(tr: &BTreeMap<String, String>) -> Value {
    let mut map = serde_json::Map::new();
    for (k, v) in tr {
        map.insert(k.clone(), Value::String(v.clone()));
    }
    Value::Object(map)
}

#[test]
fn icon_navigation_is_opt_in_and_survives_backup_import() {
    assert!(!DynaisConfig::default().cc_icon_navigation);
    assert!(!validate_and_sanitize_config(&serde_json::json!({})).cc_icon_navigation);
    assert!(
        validate_and_sanitize_config(&serde_json::json!({"cc_icon_navigation": true}))
            .cc_icon_navigation
    );
}

// The journal is written only after local confirmation. A crash between
// renames is recoverable by replaying the approved snapshot on startup.
fn finish_restore() -> std::io::Result<()> {
    let dir = config_dir();
    let _lock = crate::ipc::lock(&dir.join(".restore.lock"))?;
    let journal = dir.join(".restore.pending");
    let bytes = fs::read(&journal)?;
    let preview = if bytes.first() == Some(&b'[') {
        // Recovery of a P0/P1 journal created before an upgrade.
        let (cfg, shortcuts) = serde_json::from_slice(&bytes)?;
        ImportPreview {
            cfg,
            shortcuts,
            custom_themes: None,
            cc_layout: None,
        }
    } else {
        serde_json::from_slice(&bytes)?
    };
    if let Some(themes) = preview.custom_themes {
        save_custom_themes(&themes)?;
    }
    if let Some(layout) = preview.cc_layout {
        write_layout(&layout)?;
    }
    if let Some(shortcuts) = preview.shortcuts {
        save_shortcuts_raw(&shortcuts)?;
    }
    save_config(&preview.cfg)?;
    fs::remove_file(journal)?;
    fs::File::open(dir)?.sync_all()
}
pub fn commit_restore(cfg: &DynaisConfig, sc: Option<&[Shortcut]>) -> std::io::Result<()> {
    commit_approved(&ImportPreview {
        cfg: cfg.clone(),
        shortcuts: sc.map(<[_]>::to_vec),
        custom_themes: None,
        cc_layout: None,
    })
}

/// The caller must remove every unapproved command before committing.
pub fn commit_approved(preview: &ImportPreview) -> std::io::Result<()> {
    let dir = config_dir();
    fs::create_dir_all(&dir)?;
    let _lock = crate::ipc::lock(&dir.join(".restore.writer"))?;
    replace_config_file(&dir.join(".restore.pending"), &serde_json::to_vec(preview)?)?;
    finish_restore()
}

#[cfg(test)]
mod restore_tests {
    use super::*;
    #[test]
    fn backup_cannot_opt_in_to_updates_or_replace_the_repo() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("backup.json");
        let current = DynaisConfig {
            auto_update: false,
            github_repo: "trusted/local".into(),
            ..Default::default()
        };
        let mut value = serde_json::json!({"app":"dynais","format_version":1,"config":{"auto_update":true,"github_repo":"other/project"},"shortcuts":[]});
        fs::write(&f, value.to_string()).unwrap();
        let preview = preview_backup(&f, &current).unwrap();
        assert!(!preview.cfg.auto_update);
        assert_eq!(preview.cfg.github_repo, "trusted/local");
        assert_eq!(preview.shortcuts, Some(Vec::new()));
        value["shortcuts"] = serde_json::json!([{"cmd":"one\ntwo"}]);
        fs::write(&f, value.to_string()).unwrap();
        assert!(preview_backup(&f, &current).is_err());
        value["shortcuts"] = serde_json::json!([{"cmd":"one"}]);
        fs::write(&f, value.to_string()).unwrap();
        assert!(import_backup_from_file(&f).unwrap().1.is_empty());
    }
}

#[test]
fn atomic_replace_keeps_open_readers_and_does_not_follow_target_symlinks() {
    use std::io::Read;
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("notifications.json");
    let other = dir.path().join("other");
    fs::write(&other, b"preserved").unwrap();
    symlink(&other, &file).unwrap();
    replace_config_file(&file, b"[1]").unwrap();
    let mut old = fs::File::open(&file).unwrap();
    replace_config_file(&file, b"[2]").unwrap();
    let mut contents = String::new();
    old.read_to_string(&mut contents).unwrap();
    assert_eq!(contents, "[1]");
    assert_eq!(fs::read(&file).unwrap(), b"[2]");
    assert_eq!(fs::read(other).unwrap(), b"preserved");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
}

#[test]
fn disk_config_and_backup_share_bounds() {
    let cfg=parse_config("margin_top = -5 # margin\nscale_pct = 9999999999\nvisualizer_bars=55\nbg_color='#010203' # color\naccent_color=\"bad\"\nbg_opacity=nan\nhotkey_tasks=\"Meta+#\" # key\nmonitor_follow='primary'\nupdate_check_interval_hours=999");
    assert_eq!(
        (
            cfg.margin_top,
            cfg.scale_pct,
            cfg.visualizer_bars,
            cfg.update_check_interval_hours
        ),
        (0, 200, 32, 720)
    );
    assert_eq!(cfg.bg_color, "#010203");
    assert_eq!(cfg.hotkey_tasks, "Meta+#");
    assert_eq!(cfg.monitor_follow, "primary");
    assert_eq!(cfg.accent_color, DynaisConfig::default().accent_color);
    assert_eq!(cfg.bg_opacity, DynaisConfig::default().bg_opacity);
}
