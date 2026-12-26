use crate::palette::{self, SlashCommand};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::env;
use std::fmt::Write as _;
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

pub fn spectrum_shape(value: &str) -> &str {
    match value {
        "mirror" | "dots" | "wave" => value,
        _ => "bars",
    }
}

const EXTRA_STYLES: [&str; 4] = ["hyper", "one", "win11", "win10"];

pub fn island_style(value: &str) -> &str {
    if EXTRA_STYLES.contains(&value) { value } else { "classic" }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct StyleOverrides {
    colors: Option<[String; 3]>,
    opacity: Option<f64>,
    icon_navigation: Option<bool>,
}

impl StyleOverrides {
    fn read(raw: &Value, style: &str) -> Self {
        // Backups use structured JSON. The config file uses flat TOML keys.
        let mut prefs = serde_json::from_value::<Self>(raw["style_overrides"][style].clone())
            .unwrap_or_default();
        if let Some(colors) = raw[format!("style_{style}_colors")].as_str() {
            prefs.colors = colors.split(',').map(|s| s.trim().to_owned()).collect::<Vec<_>>().try_into().ok();
        }
        if let Some(opacity) = raw[format!("style_{style}_opacity")].as_str() {
            prefs.opacity = opacity.parse().ok();
        }
        if let Some(nav) = raw[format!("style_{style}_icon_navigation")].as_str() {
            prefs.icon_navigation = nav.parse().ok();
        }
        prefs.colors = prefs.colors.filter(|colors| colors.iter().all(|c| c.len() == 7 && is_valid_hex_color(c)));
        prefs.opacity = prefs.opacity.filter(|v| v.is_finite()).map(|v| v.clamp(0.2, 1.0));
        prefs
    }

    fn append_toml(&self, style: &str, out: &mut String) {
        if let Some(colors) = &self.colors {
            writeln!(out, "style_{style}_colors = \"{}\"", colors.join(",")).unwrap();
        }
        if let Some(opacity) = self.opacity {
            writeln!(out, "style_{style}_opacity = {opacity}").unwrap();
        }
        if let Some(nav) = self.icon_navigation {
            writeln!(out, "style_{style}_icon_navigation = {nav}").unwrap();
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DynaisConfig {
    pub margin_top: i32,
    pub idle_mode: String,
    pub idle_width: i32,
    pub idle_height: i32,
    pub search_width: i32,
    pub slash_commands: Vec<SlashCommand>,
    pub confirm_power_commands: bool,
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
    #[serde(default)]
    pub auto_theme: bool,
    #[serde(default)]
    pub liquid_glass: bool,
    #[serde(default)]
    pub game_mode: bool,
    #[serde(default)]
    pub exchange_rates: bool,
    pub reduce_motion: bool,
    #[serde(default)]
    pub timer_centiseconds: bool,
    #[serde(default)]
    pub timer_sound: bool,
    #[serde(default)]
    pub synced_lyrics: bool,
    #[serde(default)]
    pub clipboard_history: bool,
    #[serde(default)]
    pub clipboard_persist: bool,
    pub visualizer_bars: i32,
    pub spectrum_shape: String,
    pub spectrum_height: i32,
    pub spectrum_width: i32,
    pub spectrum_gain: i32,
    pub fullscreen_peek_ms: i32,
    pub hover_type_search: bool,
    pub island_style: String,
    pub style_overrides: BTreeMap<String, StyleOverrides>,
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

impl DynaisConfig {
    /// Resolve a style for rendering only. Switching back restores the user's palette.
    pub fn island_palette(&self, style: &str) -> [&str; 3] {
        if let Some([bg, accent, text]) = self.style_overrides.get(style).and_then(|p| p.colors.as_ref()) {
            return [bg, accent, text];
        }
        self.original_palette(style)
    }

    pub fn original_palette(&self, style: &str) -> [&str; 3] {
        match style {
            "hyper" => ["#14171f", "#3b82f6", "#ffffff"],
            "one" => ["#111216", "#3e91ff", "#ffffff"],
            "win11" => ["#202020", "#60cdff", "#ffffff"],
            "win10" => ["#1f1f1f", "#0078d4", "#ffffff"],
            _ => [&self.bg_color, &self.accent_color, &self.text_color],
        }
    }

    pub fn active_palette(&self) -> [&str; 3] {
        self.island_palette(&self.island_style)
    }

    pub fn set_palette(&mut self, colors: [String; 3]) {
        if !colors.iter().all(|c| c.len() == 7 && is_valid_hex_color(c)) {
            return;
        }
        if self.island_style == "classic" {
            [self.bg_color, self.accent_color, self.text_color] = colors;
        } else {
            self.style_overrides.entry(self.island_style.clone()).or_default().colors = Some(colors);
        }
    }

    pub fn reset_palette(&mut self) {
        if self.island_style == "classic" {
            let defaults = Self::default();
            self.bg_color = defaults.bg_color;
            self.accent_color = defaults.accent_color;
            self.text_color = defaults.text_color;
            self.bg_opacity = defaults.bg_opacity;
        }
        if let Some(prefs) = self.style_overrides.get_mut(&self.island_style) {
            prefs.colors = None;
            prefs.opacity = None;
            if *prefs == StyleOverrides::default() {
                self.style_overrides.remove(&self.island_style);
            }
        }
    }

    pub fn active_opacity(&self) -> f64 {
        self.opacity_for(&self.island_style)
    }

    pub fn opacity_for(&self, style: &str) -> f64 {
        self.style_overrides.get(style).and_then(|p| p.opacity).unwrap_or(match style {
            "hyper" => 0.94,
            "one" | "win10" | "win11" => 1.0,
            _ => self.bg_opacity,
        })
    }

    pub fn set_active_opacity(&mut self, value: f64) {
        if !value.is_finite() { return; }
        let value = value.clamp(0.20, 1.0);
        if self.island_style == "classic" {
            self.bg_opacity = value;
        } else {
            self.style_overrides.entry(self.island_style.clone()).or_default().opacity = Some(value);
        }
    }

    pub fn icon_navigation(&self) -> bool {
        self.navigation_for(&self.island_style)
    }

    pub fn navigation_for(&self, style: &str) -> bool {
        self.style_overrides.get(style).and_then(|p| p.icon_navigation)
            .unwrap_or(if style == "classic" { self.cc_icon_navigation } else { matches!(style, "hyper" | "win11") })
    }

    pub fn set_icon_navigation(&mut self, enabled: bool) {
        if self.island_style == "classic" {
            self.cc_icon_navigation = enabled;
        } else {
            self.style_overrides.entry(self.island_style.clone()).or_default().icon_navigation = Some(enabled);
        }
    }
}

impl Default for DynaisConfig {
    fn default() -> Self {
        Self {
            margin_top: 6,
            idle_mode: "pill".to_string(),
            idle_width: 92,
            idle_height: 24,
            search_width: 260,
            slash_commands: Vec::new(),
            confirm_power_commands: true,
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
            auto_theme: false,
            liquid_glass: false,
            game_mode: false,
            exchange_rates: false,
            reduce_motion: false,
            timer_centiseconds: false,
            timer_sound: false,
            synced_lyrics: false,
            clipboard_history: false,
            clipboard_persist: false,
            visualizer_bars: 14,
            spectrum_shape: "bars".into(),
            spectrum_height: 100,
            spectrum_width: 66,
            spectrum_gain: 100,
            fullscreen_peek_ms: 500,
            hover_type_search: true,
            island_style: "classic".into(),
            style_overrides: BTreeMap::new(),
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
        // The flat TOML file stores the array as one escaped basic string.
        // Decode only this key so existing legacy fields keep their semantics.
        if key.trim() == "slash_commands" {
            if let Some(value) = config_value(raw).and_then(|s| {
                let text: String = serde_json::from_str(&format!("\"{s}\"")).ok()?;
                serde_json::from_str::<Value>(&text).ok()
            }) {
                map.insert("slash_commands".into(), value);
            }
            continue;
        }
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
    use std::os::unix::fs::PermissionsExt;
    temp.as_file().set_permissions(fs::Permissions::from_mode(0o600))?;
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
    let mut content = format!(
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
auto_theme = {}\n\
liquid_glass = {}\n\
game_mode = {}\n\
exchange_rates = {}\n\
reduce_motion = {}\n\
timer_centiseconds = {}\n\
timer_sound = {}\n\
synced_lyrics = {}\n\
clipboard_history = {}\n\
clipboard_persist = {}\n\
visualizer_bars = {}\n\
spectrum_shape = \"{}\"\n\
spectrum_height = {}\n\
spectrum_width = {}\n\
spectrum_gain = {}\n\
fullscreen_peek_ms = {}\n\
hover_type_search = {}\n\
island_style = \"{}\"\n\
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
        cfg.auto_theme,
        cfg.liquid_glass,
        cfg.game_mode,
        cfg.exchange_rates,
        cfg.reduce_motion,
        cfg.timer_centiseconds,
        cfg.timer_sound,
        cfg.synced_lyrics,
        cfg.clipboard_history,
        cfg.clipboard_persist,
        cfg.visualizer_bars,
        spectrum_shape(&cfg.spectrum_shape),
        cfg.spectrum_height,
        cfg.spectrum_width,
        cfg.spectrum_gain,
        cfg.fullscreen_peek_ms,
        cfg.hover_type_search,
        island_style(&cfg.island_style),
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
    for style in EXTRA_STYLES {
        if let Some(prefs) = cfg.style_overrides.get(style) {
            prefs.append_toml(style, &mut content);
        }
    }
    if !palette::validate(&cfg.slash_commands) {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "Invalid slash commands"));
    }
    let commands = serde_json::to_string(&cfg.slash_commands)?;
    content.push_str(&format!("confirm_power_commands = {}\nslash_commands = {}\n",
        cfg.confirm_power_commands, serde_json::to_string(&commands)?));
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

// Classic stays at the root so existing layout files and v2 readers retain their fields.
// Profiles never hold commands. Shortcut presentation refers to the configured list.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CcLayout {
    #[serde(flatten)]
    pub classic: CcProfile,
    #[serde(default)]
    profiles: BTreeMap<String, CcProfile>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CcProfile {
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
    #[serde(default = "labels_on")]
    pub show_tile_labels: bool,
    #[serde(default = "labels_on")]
    pub show_shortcut_labels: bool,
    #[serde(default)]
    pub shortcut_order: Vec<usize>,
    #[serde(default)]
    pub shortcut_toggles: Vec<usize>,
}

fn labels_on() -> bool { true }

impl std::ops::Deref for CcLayout {
    type Target = CcProfile;
    fn deref(&self) -> &Self::Target { &self.classic }
}
impl std::ops::DerefMut for CcLayout {
    fn deref_mut(&mut self) -> &mut Self::Target { &mut self.classic }
}

impl CcProfile {
    pub fn for_style(style: &str) -> Self {
        let mut profile = Self::default();
        if !EXTRA_STYLES.contains(&style) { return profile; }
        let extra = if style == "win10" { 4 } else { 2 };
        profile.controls_tiles.extend(profile.apps_tiles.drain(..extra));
        let size = match style {
            "hyper" => "large",
            "win10" => "compact",
            _ => "normal",
        };
        profile.controls_tile_style = size.into();
        profile.apps_tile_style = size.into();
        profile.show_tile_labels = style != "hyper";
        if style == "win11" { profile.controls_sections.rotate_right(1); }
        profile
    }

    pub fn shortcut_indices(&self, len: usize) -> Vec<usize> {
        let mut indices: Vec<_> = self.shortcut_order.iter().copied().filter(|&n| n < len).collect();
        for i in 0..len {
            if !indices.contains(&i) { indices.push(i); }
        }
        indices
    }
}

impl Default for CcLayout {
    fn default() -> Self {
        Self {
            classic: CcProfile::default(),
            profiles: EXTRA_STYLES.into_iter().map(|s| (s.into(), CcProfile::for_style(s))).collect(),
        }
    }
}

impl CcLayout {
    pub fn profile(&self, style: &str) -> &CcProfile {
        self.profiles.get(style).unwrap_or(&self.classic)
    }
    pub fn profile_mut(&mut self, style: &str) -> &mut CcProfile {
        if !EXTRA_STYLES.contains(&style) { return &mut self.classic; }
        self.profiles.entry(style.into()).or_insert_with(|| CcProfile::for_style(style))
    }
    pub fn tile_sizes(&self, style: &str) -> (&str, &str) {
        let p = self.profile(style);
        (&p.controls_tile_style, &p.apps_tile_style)
    }
    pub fn set_tile_size(&mut self, style: &str, page: &str, value: String) {
        if !matches!(value.as_str(), "compact" | "normal" | "large") { return; }
        match page {
            "controls" => self.profile_mut(style).controls_tile_style = value,
            "apps" => self.profile_mut(style).apps_tile_style = value,
            _ => (),
        }
    }
    pub fn reset_for_style(&mut self, style: &str) {
        *self.profile_mut(style) = CcProfile::for_style(style);
    }
}

impl Default for CcProfile {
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
            apps_tiles: vec![
                "hotspot".into(), "caffeine".into(), "airplane".into(), "timer".into(),
                "clipboard".into(), "vpn".into(), "kdeconnect".into(),
            ],
            controls_tile_style: "normal".into(),
            apps_tile_style: "normal".into(),
            show_tile_labels: true,
            show_shortcut_labels: true,
            shortcut_order: Vec::new(),
            shortcut_toggles: Vec::new(),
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
    load_cc_layout_for(&load_config())
}

pub fn load_cc_layout_for(cfg: &DynaisConfig) -> CcLayout {
    let raw = fs::read_to_string(config_dir().join("cc_layout.json"))
        .ok().and_then(|txt| serde_json::from_str(&txt).ok()).unwrap_or(Value::Null);
    normalize_layout(&raw, cfg)
}

fn normalize_layout(raw: &Value, cfg: &DynaisConfig) -> CcLayout {
    let mut layout = CcLayout { classic: normalize_profile(raw, "classic"), ..Default::default() };
    let legacy = raw.get("profiles").is_none();
    if legacy {
        layout.show_tile_labels = raw["show_tile_labels"].as_bool().unwrap_or(cfg.show_cc_tile_labels);
        layout.show_shortcut_labels = raw["show_shortcut_labels"].as_bool().unwrap_or(cfg.show_shortcut_labels);
    }
    for style in EXTRA_STYLES {
        if let Some(entry) = raw["profiles"].get(style) {
            layout.profiles.insert(style.into(), normalize_profile(entry, style));
        } else if legacy {
            // Only carry over customized legacy groups. Untouched installations
            // get the new style's default grid, hero slots and section order.
            let old = &layout.classic;
            let standard = CcProfile::default();
            let mut p = CcProfile::for_style(style);
            if old.controls_tiles != standard.controls_tiles || old.apps_tiles != standard.apps_tiles {
                p.controls_tiles.clone_from(&old.controls_tiles);
                p.apps_tiles.clone_from(&old.apps_tiles);
            }
            if old.controls_sections != standard.controls_sections {
                p.controls_sections.clone_from(&old.controls_sections);
            }
            p.tab_order.clone_from(&old.tab_order);
            p.apps_sections.clone_from(&old.apps_sections);
            p.hidden_tiles.clone_from(&old.hidden_tiles);
            p.controls_hidden.clone_from(&old.controls_hidden);
            p.apps_hidden.clone_from(&old.apps_hidden);
            p.shortcut_size.clone_from(&old.shortcut_size);
            p.shortcut_order.clone_from(&old.shortcut_order);
            p.shortcut_toggles.clone_from(&old.shortcut_toggles);
            p.show_tile_labels &= old.show_tile_labels;
            p.show_shortcut_labels = old.show_shortcut_labels;
            layout.profiles.insert(style.into(), p);
            for page in ["controls","apps"] {
                if let Some(size) = raw["style_tile_sizes"][style][page].as_str() {
                    layout.set_tile_size(style, page, size.to_owned());
                }
            }
        }
    }
    layout
}

fn normalize_profile(raw: &Value, style: &str) -> CcProfile {
    let mut base = CcProfile::for_style(style);
    let all_tabs = ["calendar", "tasks", "controls", "apps", "notifications"];
    let all_tiles = [
        "wifi",
        "bluetooth",
        "dnd",
        "powerprofile",
        "hotspot",
        "caffeine",
        "airplane",
        "timer",
        "clipboard",
        "vpn",
        "kdeconnect",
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

    base.show_tile_labels = raw["show_tile_labels"].as_bool().unwrap_or(base.show_tile_labels);
    base.show_shortcut_labels = raw["show_shortcut_labels"].as_bool().unwrap_or(base.show_shortcut_labels);
    for (key, list) in [("shortcut_order", &mut base.shortcut_order), ("shortcut_toggles", &mut base.shortcut_toggles)] {
        if let Some(entries) = raw[key].as_array() {
            for n in entries.iter().filter_map(Value::as_u64).filter(|n| *n < 24) {
                if !list.contains(&(n as usize)) { list.push(n as usize); }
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

// Both the editor and the settings process update this file. Merge only the
// intended profile under the same lock, including after a rapid style switch.
pub fn update_cc_profile(cfg: &DynaisConfig, update: impl FnOnce(&mut CcProfile)) -> std::io::Result<()> {
    let dir = config_dir();
    fs::create_dir_all(&dir)?;
    let lock = dir.join(".cc-layout.lock");
    let mut retries = 20;
    let _guard = loop {
        match crate::ipc::lock(&lock) {
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && retries > 0 => {
                retries -= 1;
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            result => break result?,
        }
    };
    let mut layout = load_cc_layout_for(cfg);
    update(layout.profile_mut(&cfg.island_style));
    write_layout(&layout)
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
    clean.timer_centiseconds = get_bool("timer_centiseconds", clean.timer_centiseconds);
    clean.timer_sound = get_bool("timer_sound", clean.timer_sound);
    clean.synced_lyrics = get_bool("synced_lyrics", false);
    clean.clipboard_history = get_bool("clipboard_history", false);
    clean.clipboard_persist = clean.clipboard_history && get_bool("clipboard_persist", false);
    clean.visualizer_bars = get_i32("visualizer_bars", 4, 32, clean.visualizer_bars);
    clean.spectrum_shape = spectrum_shape(raw.get("spectrum_shape").and_then(Value::as_str).unwrap_or_default()).to_owned();
    clean.spectrum_height = get_i32("spectrum_height", 25, 100, clean.spectrum_height);
    clean.spectrum_width = get_i32("spectrum_width", 15, 95, clean.spectrum_width);
    clean.spectrum_gain = get_i32("spectrum_gain", 30, 200, clean.spectrum_gain);
    clean.fullscreen_peek_ms = get_i32("fullscreen_peek_ms", 0, 3000, clean.fullscreen_peek_ms);
    clean.confirm_power_commands = get_bool("confirm_power_commands", clean.confirm_power_commands);
    if let Some(raw) = raw.get("slash_commands") {
        if let Ok(list) = serde_json::from_value::<Vec<SlashCommand>>(raw.clone()) {
            if palette::validate(&list) { clean.slash_commands = list; }
        }
    }
    clean.hover_type_search = get_bool("hover_type_search", clean.hover_type_search);
    for style in EXTRA_STYLES {
        let prefs = StyleOverrides::read(raw, style);
        if prefs != StyleOverrides::default() {
            clean.style_overrides.insert(style.into(), prefs);
        }
    }
    clean.island_style = island_style(raw.get("island_style").and_then(Value::as_str).unwrap_or_default()).to_owned();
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
    clean.auto_theme = get_bool("auto_theme", clean.auto_theme);
    clean.liquid_glass = get_bool("liquid_glass", clean.liquid_glass);
    clean.game_mode = get_bool("game_mode", clean.game_mode);
    clean.exchange_rates = get_bool("exchange_rates", clean.exchange_rates);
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

pub fn safe_field(value: &str, max: usize) -> bool {
    value.chars().count() <= max && !value.chars().any(|c| c.is_control() ||
        matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
}

pub fn valid_shortcut(name: &str, icon: &str, cmd: &str) -> bool {
    safe_field(name, 40) && safe_field(icon, 80) && safe_field(cmd, 256) && !cmd.trim().is_empty()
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
        if !valid_shortcut(item["name"].as_str().unwrap_or_default(),
            item["icon"].as_str().unwrap_or_default(), item["cmd"].as_str().unwrap_or_default()) {
            continue;
        }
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
        "cc_layout":load_cc_layout_for(cfg),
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
    // Untrusted candidates are never part of the recovery journal.
    #[serde(skip)]
    pub pending_commands: Option<Vec<SlashCommand>>,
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
    // Even the legacy API and a direct commit of this preview must preserve
    // local commands and consent. Only Settings may promote checked candidates.
    cfg.slash_commands.clone_from(&current.slash_commands);
    cfg.confirm_power_commands = current.confirm_power_commands;
    let pending_commands = if data["format_version"] == 2 {
        data["config"].get("slash_commands").map(|raw| {
            let mut list: Vec<SlashCommand> = serde_json::from_value(raw.clone())
                .map_err(|_| "Invalid slash commands")?;
            if !palette::validate(&list) { return Err("Invalid slash commands"); }
            for entry in &mut list { entry.confirm = true; }
            Ok(list)
        }).transpose()?
    } else { None };
    cfg.github_repo = current.github_repo.clone();
    cfg.auto_update = current.auto_update;
    cfg.exchange_rates = current.exchange_rates;
    cfg.update_check_interval_hours = current.update_check_interval_hours;
    cfg.island_sudo_prompt = current.island_sudo_prompt;
    // Backup imports cannot grant capture, storage or network consent.
    cfg.synced_lyrics = current.synced_lyrics;
    cfg.clipboard_history = current.clipboard_history;
    cfg.clipboard_persist = current.clipboard_persist;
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
                    || !safe_field(&theme.name, 64)
                    || [&theme.bg, &theme.accent, &theme.text]
                        .iter()
                        .any(|s| s.len() != 7 || !is_valid_hex_color(s))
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
            let mut layout =
                serde_json::from_value::<CcLayout>(raw.clone()).map_err(|_| "Invalid layout")?;
            // Widgets moved from the editable grids to contextual navigation.
            for profile in std::iter::once(&mut layout.classic).chain(layout.profiles.values_mut()) {
                profile.controls_tiles.retain(|id| id != "widgets");
                profile.apps_tiles.retain(|id| id != "widgets");
                profile.hidden_tiles.retain(|id| id != "widgets");
                for tile in ["timer", "clipboard", "vpn", "kdeconnect"] {
                    if !profile.controls_tiles.iter().chain(&profile.apps_tiles).any(|id| id == tile) {
                        profile.apps_tiles.push(tile.into());
                    }
                }
            }
            let normalized = normalize_layout(raw, &cfg);
            if raw.get("profiles").is_none() {
                layout.show_tile_labels = normalized.show_tile_labels;
                layout.show_shortcut_labels = normalized.show_shortcut_labels;
                layout.profiles.clone_from(&normalized.profiles);
                if let Some(sizes) = raw.get("style_tile_sizes") {
                    for (style, pair) in sizes.as_object().ok_or("Invalid style sizes")? {
                        if !EXTRA_STYLES.contains(&style.as_str()) || !["controls", "apps"].iter()
                            .all(|key| matches!(pair[key].as_str(), Some("normal" | "compact" | "large"))) {
                            return Err("Invalid style sizes");
                        }
                    }
                }
            }
            if normalized != layout { return Err("Invalid layout entries"); }
            Ok(normalized)
        })
        .transpose()?;
    let shortcuts = if let Some(raw) = data.get("shortcuts") {
        let a = raw.as_array().ok_or("Invalid shortcuts")?;
        if a.len() > 24
            || a.iter().any(|x| !valid_shortcut(x["name"].as_str().unwrap_or_default(),
                x["icon"].as_str().unwrap_or_default(), x["cmd"].as_str().unwrap_or_default()))
        {
            return Err("Invalid shortcut command".into());
        }
        Some(validate_and_sanitize_shortcuts(raw))
    } else {
        None
    };
    Ok(ImportPreview {
        pending_commands,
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
            pending_commands: None,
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
        pending_commands: None,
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
    fn lyrics_consent_stays_local_on_v2_import() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("backup.json");
        assert!(!DynaisConfig::default().synced_lyrics);
        for enabled in [true, false] {
            let current = parse_config(&format!("synced_lyrics = {enabled}"));
            assert_eq!(current.synced_lyrics, enabled);
            let value = serde_json::json!({"app":"dynais","format_version":2,
                "config":{"synced_lyrics":!enabled},"shortcuts":[]});
            fs::write(&f,value.to_string()).unwrap();
            assert_eq!(preview_backup(&f,&current).unwrap().cfg.synced_lyrics, enabled);
        }
    }

    #[test]
    fn backup_cannot_opt_in_to_updates_or_replace_the_repo() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("backup.json");
        let current = DynaisConfig {
            auto_update: false,
            github_repo: "trusted/local".into(),
            ..Default::default()
        };
        let mut value = serde_json::json!({"app":"dynais","format_version":1,"config":{"auto_update":true,"github_repo":"other/project","synced_lyrics":true},"shortcuts":[]});
        fs::write(&f, value.to_string()).unwrap();
        let preview = preview_backup(&f, &current).unwrap();
        assert!(!preview.cfg.auto_update);
        assert!(!preview.cfg.synced_lyrics);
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
    assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    let mut contents = String::new();
    old.read_to_string(&mut contents).unwrap();
    assert_eq!(contents, "[1]");
    assert_eq!(fs::read(&file).unwrap(), b"[2]");
    assert_eq!(fs::read(other).unwrap(), b"preserved");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
}

#[test]
fn style_overrides_are_independent_and_round_trip() {
    let mut cfg = DynaisConfig::default();
    let original = cfg.active_palette().map(str::to_owned);
    let mut toml = String::new();
    for (i, style) in EXTRA_STYLES.iter().enumerate() {
        cfg.island_style = style.to_string();
        let colors = [format!("#11223{i}"), "#99BBee".into(), "#fefefe".into()];
        cfg.set_palette(colors.clone());
        cfg.set_active_opacity(0.75);
        cfg.set_icon_navigation(false);
        assert_eq!(cfg.active_palette(), colors);
        cfg.style_overrides[*style].append_toml(style, &mut toml);
    }
    let disk = parse_config(&toml);
    assert_eq!(disk.style_overrides, cfg.style_overrides);
    assert_eq!(disk.active_palette(), original);
    let json = serde_json::to_value(&cfg).unwrap();
    assert_eq!(validate_and_sanitize_config(&json), cfg);
    assert!(!cfg.icon_navigation());
    cfg.reset_palette();
    assert_eq!(cfg.active_palette(), cfg.original_palette("win10"));
    assert_eq!(cfg.island_palette("hyper")[0], "#112230");
    let bad = parse_config("style_one_colors='bad,#010203,#123456'\nstyle_one_opacity=nan");
    assert!(bad.style_overrides.is_empty());
}

#[test]
fn cc_editor_round_trips_sizes_by_style_and_page() {
    let mut layout = CcLayout::default();
    assert_eq!(layout.tile_sizes("hyper"), ("large", "large"));
    assert_eq!(layout.tile_sizes("win10"), ("compact", "compact"));
    layout.set_tile_size("classic", "controls", "compact".into());
    layout.set_tile_size("one", "apps", "large".into());
    layout.set_tile_size("hyper", "controls", "normal".into());
    layout.set_tile_size("hyper", "apps", "bad".into());
    assert_eq!(layout.tile_sizes("hyper"), ("normal", "large"));
    assert_eq!(normalize_layout(&serde_json::to_value(&layout).unwrap(), &DynaisConfig::default()), layout);
    layout.reset_for_style("hyper");
    assert_eq!(layout.tile_sizes("hyper"), ("large", "large"));
    assert_eq!(layout.tile_sizes("one"), ("normal", "large"));
    assert_eq!(layout.tile_sizes("classic"), ("compact", "normal"));
}

#[test]
fn horizon_defaults_and_preferences(){
    let initial=DynaisConfig::default();
    assert!(!initial.exchange_rates && !initial.auto_theme && !initial.game_mode);
    let cfg=validate_and_sanitize_config(&serde_json::json!({"auto_theme":true,"game_mode":true,"exchange_rates":true}));
    assert!(cfg.auto_theme && cfg.game_mode && cfg.exchange_rates);
}
#[test]
fn appearance_defaults_limits_and_palette_restore() {
    let old = parse_config("idle_width = 150");
    assert!(old.hover_type_search);
    assert_eq!(old.fullscreen_peek_ms, 500);
    assert_eq!(old.island_style, "classic");
    let cfg = parse_config(
        "spectrum_shape='wave'\nspectrum_width=0\nspectrum_height=500\nspectrum_gain=201\n\
         fullscreen_peek_ms=9000\nhover_type_search=false\nisland_style='hyper'\nbg_color='#112233'",
    );
    assert!(!cfg.hover_type_search);
    assert_eq!(cfg.spectrum_shape, "wave");
    assert_eq!((cfg.spectrum_width, cfg.spectrum_height, cfg.spectrum_gain), (15, 100, 200));
    assert_eq!(cfg.fullscreen_peek_ms, 3000);
    assert_eq!(cfg.island_palette(&cfg.island_style)[0], "#14171f");
    assert_eq!(cfg.island_palette("classic")[0], "#112233");
    let backup = serde_json::to_value(&cfg).unwrap();
    assert_eq!(validate_and_sanitize_config(&backup), cfg);
    let invalid = parse_config("spectrum_shape='other'\nisland_style='other'\nfullscreen_peek_ms=-3");
    assert_eq!(invalid.spectrum_shape, "bars");
    assert_eq!(invalid.island_style, "classic");
    assert_eq!(invalid.fullscreen_peek_ms, 0);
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

#[test]
fn glass_is_opt_in_and_preserves_retired_palette() {
    let old = parse_config("bg_color='#0f172a'\naccent_color='#38bdf8'\ntext_color='#f1f5f9'\nbg_opacity=0.82");
    assert!(!old.liquid_glass);
    assert_eq!(old.active_palette(), ["#0f172a", "#38bdf8", "#f1f5f9"]);
    assert!((old.active_opacity() - 0.82).abs() < 0.001);
    let enabled = parse_config("liquid_glass=true");
    assert!(enabled.liquid_glass);
    let config = serde_json::to_value(enabled).unwrap();
    assert!(validate_and_sanitize_config(&config).liquid_glass);
    assert!(!parse_config("liquid_glass='bad'").liquid_glass);
}
