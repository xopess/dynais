mod widgets;
mod palette;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::env;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use dynais_core::{ipc, boundary::{self, StateLock}};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use dynais_core::config::{
    create_quick_backup, default_shortcuts, export_backup_to_file, get_latest_quick_backup_path,
    preview_backup, ImportPreview, load_config, load_custom_themes, load_shortcuts_raw,
    island_style, spectrum_shape, normalize_media_effect, progress_effect, progress_edge_effect, progress_color_mode, progress_custom_color,
    save_custom_themes, save_shortcuts_raw, socket_path, translations_to_json,
    CustomTheme, DynaisConfig, Shortcut, BUILTIN_THEMES, CcLayout, load_cc_layout_for, update_cc_profile,
};
use dynais_core::desktop::{shared_desktop_apps, DesktopApp};
use dynais_core::fonts::{ensure_clock_font_cached, CLOCK_FONTS};
use dynais_core::i18n::{shared_translations, LANGUAGES};
use dynais_core::updater::{check_github_update, install_github_update, ReleaseInfo};
use dynais_core::{APP_DISPLAY_VERSION, APP_VERSION, DEFAULT_GITHUB_REPO};

const SETTINGS_ICON_PNG: &[u8] = include_bytes!("../assets/dynais-settings.png");

extern "C" {
    fn qt_settings_push_patch(json_ptr: *const c_char, json_len: usize);
    fn qt_settings_apps_ready();
    fn qt_settings_defer_save();
    fn qt_settings_raise_window(token_ptr: *const c_char, token_len: usize);
    fn qt_run_settings_app(
        argc: c_int,
        argv: *mut *mut c_char,
        version_utf8: *const c_char,
        rust_ctx: *mut c_void,
        initial: dynais_core::boundary::InitialJson<'_>,
        icon_png_ptr: *const u8,
        icon_png_len: usize,
        wake: c_int,
    ) -> c_int;
}

fn config_snapshot(cfg:&DynaisConfig, layout:&CcLayout)->Value{
    let mut v=serde_json::to_value(cfg).unwrap_or(json!({}));
    let [bg,accent,text] = cfg.active_palette();
    v["bg_color"]=json!(bg);
    v["accent_color"]=json!(accent);
    v["text_color"]=json!(text);
    v["bg_opacity"]=json!(cfg.active_opacity());
    v["cc_icon_navigation"]=json!(cfg.icon_navigation());
    let hardware = dynais_core::hardware::hardware();
    v["hardware"] = json!(hardware);
    let active = layout.profile(&cfg.island_style);
    v["reserved_commands"] = json!(dynais_core::palette::BUILTINS);
    v["command_limit"] = json!(dynais_core::palette::LIMIT);
    v["show_cc_tile_labels"]=json!(active.show_tile_labels);
    v["show_shortcut_labels"]=json!(active.show_shortcut_labels);
    v["style_layouts"]=json!(["classic","hyper","one","win11","win10"].map(|key|{
        let p=layout.profile(key);
        json!({
            "tiles":p.controls_tiles.iter().filter(|id| hardware.supports(id) && !p.hidden_tiles.contains(id)).collect::<Vec<_>>(),
            "sections":p.controls_sections.iter().filter(|id| hardware.supports(id) && !p.controls_hidden.contains(id)).collect::<Vec<_>>(),
            "size":p.controls_tile_style, "labels":p.show_tile_labels, "nav":cfg.navigation_for(key), "opacity":cfg.opacity_for(key), "tabs":p.tab_order,
        })
    }));
    v["style_palettes"]=json!(["classic","hyper","one","win11","win10"]
        .map(|key| cfg.island_palette(key)));
    v["rtl"]=json!(dynais_core::i18n::is_rtl(&cfg.language));
    v
}

struct SettingsState {
    layout: CcLayout,
    cfg: DynaisConfig,
    tr: Arc<BTreeMap<String, String>>,
    shortcuts: Vec<Shortcut>,
    installed_apps: Arc<[DesktopApp]>,
    loading_apps: bool,
    custom_themes: Vec<CustomTheme>,
    latest_release: Option<ReleaseInfo>,
    restart_status: &'static str,
    backup_status: String,
    pending: Option<(u64, DynaisConfig, Vec<Shortcut>, ImportPreview)>,
    import_seq: u64,
    importing: bool,
    update_status: String,
    update_busy: bool,
    update_available: bool,
}

fn confirmed_shortcuts(entries:Option<Vec<Shortcut>>,checked:Option<&Vec<Value>>,clear:bool)->Option<Vec<Shortcut>>{
    let list=entries?;
    if list.is_empty(){return clear.then(Vec::new);}
    let chosen:Vec<_>=list.into_iter().enumerate()
        .filter(|(i,_)|checked.is_some_and(|items|items.contains(&json!(i))))
        .map(|(_,item)|item).collect();
    (!chosen.is_empty()).then_some(chosen)
}

fn daemon_request(command: &str) -> std::io::Result<String> {
    ipc::request(&socket_path(), command)
}

fn restart_service() -> bool {
    use std::process::Command;
    let systemctl = |action: &str| Command::new("systemctl")
        .args(["--user", "--no-ask-password", action, "dynais.service"])
        .output().is_ok_and(|out| out.status.success());
    if systemctl("is-active") || daemon_request("PING").as_deref().ok() != Some("PONG") {
        if !systemctl("restart") && daemon_request("RESTART").as_deref().ok() != Some("OK") {
            return false;
        }
    } else if daemon_request("RESTART").as_deref().ok() != Some("OK") {
        return false;
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(8);
    while std::time::Instant::now() < deadline {
        if daemon_request("PING").as_deref().ok() == Some("PONG") { return true; }
        thread::sleep(Duration::from_millis(100));
    }
    false
}

mod command;
use command::Slot;
mod writer;

struct SettingsApp {
    writer: writer::Writer,
    state: Mutex<SettingsState>,
}

impl SettingsApp {
    fn new() -> Arc<Self> {
        let cfg = load_config();
        let tr = shared_translations(&cfg.language);
        let shortcuts = load_shortcuts_raw();
        let custom_themes = load_custom_themes();
        let update_status = tr
            .get("upd_status_idle")
            .cloned()
            .unwrap_or_else(|| "GitHub sürüm kontrolü için hazır".into());

        Arc::new(Self {
            writer: writer::Writer::new(),
            state: Mutex::new(SettingsState {
                layout: load_cc_layout_for(&cfg),
                cfg,
                tr,
                shortcuts,
                installed_apps: Arc::from([]),
                loading_apps: false,
                custom_themes,
                latest_release: None,
                restart_status: "",
                backup_status: String::new(),
                pending: None,
                import_seq: 0,
                importing: false,
                update_status,
                update_busy: false,
                update_available: false,
            }),
        })
    }

    fn installed_apps_json(st: &SettingsState) -> Value {
        let pick_ph = st
            .tr
            .get("sc_pick_placeholder")
            .cloned()
            .unwrap_or_else(|| "— Yüklü Uygulamalardan Seçin —".into());
        let mut apps_list = Vec::with_capacity(st.installed_apps.len() + 1);
        apps_list.push(json!({"label": pick_ph, "name": "", "icon": "", "cmd": ""}));
        for app in st.installed_apps.iter() {
            let short_cmd: String = if app.cmd.chars().count() <= 32 {
                app.cmd.clone()
            } else {
                format!("{}...", app.cmd.chars().take(29).collect::<String>())
            };
            apps_list.push(json!({
                "label": format!("{} — {}", app.name, short_cmd),
                "name": app.name,
                "icon": app.icon,
                "cmd": app.cmd,
            }));
        }
        json!(apps_list)
    }

    fn build_snapshot(&self, include_static_lists: bool) -> String {
        let st = self.state.state_guard();
        let font_orig = st
            .tr
            .get("font_original")
            .cloned()
            .unwrap_or_else(|| "Orijinal".into());

        let clock_fonts: Vec<Value> = CLOCK_FONTS
            .iter()
            .map(|&(id, fam, _)| {
                json!({
                    "label": if id == "original" { font_orig.as_str() } else { fam },
                    "value": id,
                })
            })
            .collect();

        let mut themes: Vec<Value> = Vec::new();
        let mut sel_theme_idx: i32 = -1;
        let [cur_bg, cur_acc, cur_txt] = st.cfg.active_palette().map(str::to_lowercase);

        for &(name, bg, acc, txt, op) in BUILTIN_THEMES {
            let idx = themes.len() as i32;
            if sel_theme_idx == -1
                && bg.to_lowercase() == cur_bg
                && acc.to_lowercase() == cur_acc
                && txt.to_lowercase() == cur_txt
            {
                sel_theme_idx = idx;
            }
            themes.push(json!({"label": name, "bg": bg, "accent": acc, "text": txt, "opacity": op}));
        }
        for ct in &st.custom_themes {
            let idx = themes.len() as i32;
            if sel_theme_idx == -1
                && ct.bg.to_lowercase() == cur_bg
                && ct.accent.to_lowercase() == cur_acc
                && ct.text.to_lowercase() == cur_txt
            {
                sel_theme_idx = idx;
            }
            themes.push(json!({
                "label": ct.name,
                "bg": ct.bg,
                "accent": ct.accent,
                "text": ct.text,
                "opacity": ct.opacity,
            }));
        }

        let style = st.cfg.island_style.as_str();
        if style != "classic" {
            let name = match style {
                "hyper" => "HyperOS 4",
                "one" => "One UI",
                "win11" => "Windows 11",
                _ => "Windows 10",
            };
            let colors = st.cfg.original_palette(style);
            if sel_theme_idx == -1 && colors == st.cfg.active_palette() {
                sel_theme_idx = themes.len() as i32;
            }
            themes.push(json!({"label":name, "bg":colors[0], "accent":colors[1], "text":colors[2]}));
        }
        let mut map = serde_json::Map::new();
        map.insert("cfg".into(), config_snapshot(&st.cfg, &st.layout));
        if include_static_lists { map.insert("tr".into(), translations_to_json(&st.tr)); }
        map.insert("shortcuts".into(), serde_json::to_value(&st.shortcuts).unwrap_or(json!([])));
        map.insert("clockFonts".into(), json!(clock_fonts));
        map.insert("themes".into(), json!(themes));
        map.insert("selectedThemeIdx".into(), json!(sel_theme_idx));
        map.insert("appVersion".into(), json!(APP_DISPLAY_VERSION));
        map.insert("backupStatus".into(), json!(st.backup_status));
        map.insert("updateStatus".into(), json!(st.update_status));
        map.insert("restartStatus".into(), json!(st.restart_status));
        map.insert("updateBusy".into(), json!(st.update_busy));
        map.insert("updateAvailable".into(), json!(st.update_available));

        if include_static_lists {
            let langs: Vec<Value> = LANGUAGES
                .iter()
                .map(|&(code, lbl)| json!({"label": lbl, "value": code}))
                .collect();
            map.insert("installedApps".into(), Self::installed_apps_json(&st));
            map.insert("languages".into(), json!(langs));
        }

        serde_json::to_string(&Value::Object(map)).unwrap_or_else(|_| "{}".to_string())
    }

    fn push_slider_config(&self) {
        let patch = {
            let st = self.state.state_guard();
            json!({"cfg":config_snapshot(&st.cfg, &st.layout)}).to_string()
        };
        unsafe {
            qt_settings_push_patch(patch.as_ptr().cast(), patch.len());
            qt_settings_defer_save();
        }
    }

    fn push(&self, include_static: bool) {
        let s = self.build_snapshot(include_static);
        unsafe {
            qt_settings_push_patch(s.as_ptr() as *const c_char, s.len());
        }
    }

    fn handle_slot(self: &Arc<Self>, method: &str, args: &[Value]) {
        if boundary::failed() || self.state.state_guard().importing {return;}
        let Some(command) = Slot::decode(method,args) else {return};
        match command {
            Slot::EditSlash { original, entry } => {
                let mut st = self.state.state_guard();
                if palette::edit(&mut st.cfg.slash_commands, &original, entry) {
                    self.writer.save(&st.cfg, None);
                    drop(st);
                    self.push(false);
                }
            }
            Slot::WidgetCommand {op,first,second,digest} => widgets::run(op,first,second,digest),
            Slot::LoadInstalledApps {} => {
                let mut st = self.state.state_guard();
                if st.loading_apps { return; }
                st.loading_apps = true;
                let lang=st.cfg.language.clone();
                drop(st);
                let app = Arc::clone(self);
                thread::spawn(move || {
                    let apps = shared_desktop_apps(&lang);
                    let mut st = app.state.state_guard();
                    st.loading_apps = false;
                    if st.cfg.language!=lang {
                        drop(st);
                        app.handle_slot("loadInstalledApps",&[]);
                        return;
                    }
                    if Arc::ptr_eq(&st.installed_apps, &apps) { return; }
                    st.installed_apps = apps;
                    drop(st);
                    unsafe { qt_settings_apps_ready(); }
                });
            }
            Slot::PublishInstalledApps {} => {
                let patch =
                    json!({"installedApps": Self::installed_apps_json(&self.state.state_guard())})
                        .to_string();
                unsafe {
                    qt_settings_push_patch(patch.as_ptr().cast(), patch.len());
                }
            }
            Slot::FlushConfig {} => {
                self.writer.save(&self.state.state_guard().cfg, None);
            }
            Slot::SetIntKey {key, value} => {
                let (k, v) = (key, value);
                {
                    let mut st = self.state.state_guard();
                    let (field, value) = match k.as_str() {
                        "visualizer_bars" => (&mut st.cfg.visualizer_bars, v.clamp(4,32)),
                        "spectrum_height" => (&mut st.cfg.spectrum_height, v.clamp(25,100)),
                        "spectrum_width" => (&mut st.cfg.spectrum_width, v.clamp(15,95)),
                        "spectrum_gain" => (&mut st.cfg.spectrum_gain, v.clamp(30,200)),
                        "fullscreen_peek_ms" => (&mut st.cfg.fullscreen_peek_ms, v.clamp(0,3000)),
                        "scale_pct" => (&mut st.cfg.scale_pct, v.clamp(60, 150)),
                        "idle_width" => (&mut st.cfg.idle_width, v.clamp(64, 180)),
                        "idle_height" => (&mut st.cfg.idle_height, v.clamp(18, 42)),
                        "search_width" => (&mut st.cfg.search_width, v.clamp(140, 460)),
                        "margin_top" => (&mut st.cfg.margin_top, v.clamp(0, 50)),
                        "font_size" => (&mut st.cfg.font_size, v.clamp(9, 18)),
                        "anim_duration_ms" => (&mut st.cfg.anim_duration_ms, v.clamp(60, 600)),
                        "cc_btn_anim_speed_ms" => (&mut st.cfg.cc_btn_anim_speed_ms, v.clamp(80, 800)),
                        "dnd_glow_thickness" => (&mut st.cfg.dnd_glow_thickness, v.clamp(1, 10)),
                        "dnd_glow_speed_ms" => (&mut st.cfg.dnd_glow_speed_ms, v.clamp(500, 6000)),
                        "slider_timeout_ms" => (&mut st.cfg.slider_timeout_ms, v.clamp(600, 6000)),
                        "notification_timeout_ms" => (&mut st.cfg.notification_timeout_ms, v.clamp(1000, 15000)),
                        "media_collapse_ms" => (&mut st.cfg.media_collapse_ms, v.clamp(1000, 15000)),
                        _ => return,
                    };
                    if *field == value { return; }
                    *field = value;
                }
                self.push_slider_config();
            }
            Slot::RefreshLayout {} => {
                let app = self.clone();
                self.writer.after_saves(move || {
                    let cfg = app.state.state_guard().cfg.clone();
                    let layout = load_cc_layout_for(&cfg);
                    let mut st = app.state.state_guard();
                    if layout == st.layout { return; }
                    st.layout = layout;
                    drop(st);
                    app.push(false);
                });
            }
            Slot::SetBoolKey {key, value} if matches!(key.as_str(), "show_shortcut_labels" | "show_cc_tile_labels") => {
                let mut st = self.state.state_guard();
                let cfg = st.cfg.clone();
                let apply = move |p:&mut dynais_core::config::CcProfile| {
                    if key == "show_shortcut_labels" { p.show_shortcut_labels = value; }
                    else { p.show_tile_labels = value; }
                };
                apply(st.layout.profile_mut(&cfg.island_style));
                self.writer.after_saves(move || {
                    if let Err(e) = update_cc_profile(&cfg, apply) { eprintln!("DynaIS layout save failed: {e}"); }
                });
                drop(st);
                self.push(false);
            }
            Slot::SetBoolKey {key, value} => {
                let (k, v) = (key, value);
                {
                    let mut st = self.state.state_guard();
                    match k.as_str() {
                        "clock_24h" => st.cfg.clock_24h = v,
                        "cc_close_on_outside_click" => st.cfg.cc_close_on_outside_click = v,
                        "cc_icon_navigation" => st.cfg.set_icon_navigation(v),
                        "bt_hide_unnamed" => st.cfg.bt_hide_unnamed = v,
                        "power_lock" => st.cfg.power_lock = v,
                        "power_suspend" => st.cfg.power_suspend = v,
                        "power_logout" => st.cfg.power_logout = v,
                        "power_reboot" => st.cfg.power_reboot = v,
                        "power_poweroff" => st.cfg.power_poweroff = v,
                        "power_compact" => st.cfg.power_compact = v,
                        "show_battery" => st.cfg.show_battery = v,
                        "show_cpu" => st.cfg.show_cpu = v,
                        "show_ram" => st.cfg.show_ram = v,
                        "hide_in_fullscreen" => st.cfg.hide_in_fullscreen = v,
                        "show_in_browser_fullscreen" => st.cfg.show_in_browser_fullscreen = v,
                        "show_osd" => st.cfg.show_osd = v,
                        "notif_click_activate" => st.cfg.notif_click_activate = v,
                        "island_sudo_prompt" => st.cfg.island_sudo_prompt = v,
                        "timer_centiseconds" => st.cfg.timer_centiseconds = v,
                        "timer_sound" => st.cfg.timer_sound = v,
                        "synced_lyrics" => st.cfg.synced_lyrics = v,
                        "clipboard_history" => {
                            st.cfg.clipboard_history = v;
                            if !v { st.cfg.clipboard_persist = false; }
                        }
                        "clipboard_persist" => st.cfg.clipboard_persist = v && st.cfg.clipboard_history,
                        "hover_expand" => st.cfg.hover_expand = v,
                        "confirm_power_commands" => st.cfg.confirm_power_commands = v,
                        "hover_type_search" => st.cfg.hover_type_search = v,
                        "expand_on_track_change" => st.cfg.expand_on_track_change = v,
                        "desktop_type_search" => st.cfg.desktop_type_search = v,
                        "suppress_de_search" => st.cfg.suppress_de_search = v,
                        "auto_theme" => st.cfg.auto_theme = v,
                        "liquid_glass" => st.cfg.liquid_glass = v,
                        "game_mode" => st.cfg.game_mode = v,
                        "exchange_rates" => st.cfg.exchange_rates = v,
                        "reduce_motion" => st.cfg.reduce_motion = v,
                        "auto_update" => st.cfg.auto_update = v,
                        _ => {}
                    }
                    self.writer.save(&st.cfg, None);
                }
                self.push(false);
            }
            Slot::SetStrKey {key, value} => {
                let (k, v) = (key, value);
                if k.starts_with("hotkey_") && (!dynais_core::config::safe_field(&v, 48)
                    || v.contains(['"', '\\'])) { return; }
                {
                    let mut st = self.state.state_guard();
                    match k.as_str() {
                        "monitor_follow" if matches!(v.as_str(),"primary"|"focused")=>st.cfg.monitor_follow=v,
                        "idle_mode" if matches!(v.as_str(), "pill" | "hidden") => st.cfg.idle_mode = v,
                        "progress_edge_effect" => st.cfg.progress_edge_effect = progress_edge_effect(&v).to_owned(),
                        "progress_effect" => st.cfg.progress_effect = progress_effect(&v).to_owned(),
                        "progress_color_mode" => st.cfg.progress_color_mode = progress_color_mode(&v).to_owned(),
                        "progress_custom_color" => st.cfg.progress_custom_color = progress_custom_color(&v).to_owned(),
                        "spectrum_shape" => st.cfg.spectrum_shape = spectrum_shape(&v).to_owned(),
                        "island_style" => st.cfg.island_style = island_style(&v).to_owned(),
                        "media_effect" => {
                            if let Some(effect) = normalize_media_effect(&v) {
                                st.cfg.media_effect = effect.to_string();
                            }
                        }
                        "dnd_glow_effect" if matches!(v.as_str(), "breathe_inner" | "breathe_edge" | "orbit" | "wave_inner" | "shimmer_inner" | "shimmer_edge" | "none") => st.cfg.dnd_glow_effect = v,
                        "osd_style" => st.cfg.osd_style = if v == "fill" { "fill".into() } else { "classic".into() },
                        "cc_btn_anim" if matches!(v.as_str(), "bounce" | "pulse" | "flip" | "glow" | "shake" | "press" | "none") => st.cfg.cc_btn_anim = v,
                        "hotkey_search" => st.cfg.hotkey_search = v,
                        "hotkey_controls" => st.cfg.hotkey_controls = v,
                        "hotkey_calendar" => st.cfg.hotkey_calendar = v,
                        "hotkey_tasks" => st.cfg.hotkey_tasks = v,
                        "hotkey_apps" => st.cfg.hotkey_apps = v,
                        "hotkey_notifications" => st.cfg.hotkey_notifications = v,
                        "media_cc_click_mode" if matches!(v.as_str(), "single" | "double") => st.cfg.media_cc_click_mode = v,
                        "default_cc_tab" if matches!(v.as_str(), "controls" | "calendar" | "tasks" | "apps" | "notifications") => st.cfg.default_cc_tab = v,
                        "bg_color" | "accent_color" | "text_color" => {
                            let mut colors = st.cfg.active_palette().map(str::to_owned);
                            let index = match k.as_str() { "bg_color" => 0, "accent_color" => 1, _ => 2 };
                            colors[index] = v;
                            st.cfg.auto_theme = false;
                            st.cfg.set_palette(colors);
                        }
                        "update_check_interval_hours" => {
                            if let Ok(n) = v.parse::<i32>() {
                                st.cfg.update_check_interval_hours = n.clamp(1, 720);
                            }
                        }
                        _ => {}
                    }
                    self.writer.save(&st.cfg, None);
                }
                self.push(false);
            }
            Slot::SetOpacityPct {percent} => {
                let pct = percent.clamp(30, 100);
                {
                    let mut st = self.state.state_guard();
                    let value = f64::from(pct) / 100.0;
                    if st.cfg.active_opacity() == value { return; }
                    st.cfg.set_active_opacity(value);
                }
                self.push_slider_config();
            }
            Slot::SelectClockFont {font_id} => {
                let fid = font_id;
                if !fid.is_empty() && fid != "original" && !dynais_core::fonts::is_known_clock_font(&fid) { return; }
                {
                    let mut st = self.state.state_guard();
                    st.cfg.clock_font = fid.clone();
                    self.writer.save(&st.cfg, None);
                }
                self.push(false);
                if fid != "original" && !fid.is_empty() {
                    thread::spawn(move || { ensure_clock_font_cached(&fid, true); });
                }
            }
            Slot::SelectLanguage {language} => {
                let code = language;
                if !LANGUAGES.iter().any(|&(id, _)| id == code) { return; }
                {
                    let mut st = self.state.state_guard();
                    if st.cfg.language == code {
                        return;
                    }
                    st.installed_apps=Arc::from([]);
                    st.cfg.language = code.clone();
                    st.tr = shared_translations(&code);
                    st.update_status = st.tr.get("upd_status_idle").cloned().unwrap_or_default();
                    self.writer.save(&st.cfg, None);
                }
                self.push(true);
                self.handle_slot("loadInstalledApps",&[]);
            }
            Slot::SelectTheme {index} => {
                let idx = index as usize;
                {
                    let mut st = self.state.state_guard();
                    let builtin_len = BUILTIN_THEMES.len();
                    if idx < builtin_len {
                        let (_, bg, acc, txt, op) = BUILTIN_THEMES[idx];
                        st.cfg.auto_theme = false;
                        st.cfg.set_palette([bg, acc, txt].map(str::to_owned));
                        st.cfg.set_active_opacity(f64::from(op) / 100.0);
                    } else if idx - builtin_len < st.custom_themes.len() {
                        let ct = st.custom_themes[idx - builtin_len].clone();
                        st.cfg.auto_theme = false;
                        st.cfg.set_palette([ct.bg, ct.accent, ct.text]);
                        st.cfg.set_active_opacity(f64::from(ct.opacity.clamp(30, 100)) / 100.0);
                    } else if idx == builtin_len + st.custom_themes.len() && st.cfg.island_style != "classic" {
                        st.cfg.auto_theme = false;
                        st.cfg.reset_palette();
                    } else {
                        return;
                    }
                    self.writer.save(&st.cfg, None);
                }
                self.push(false);
            }
            Slot::SaveCustomTheme {name, background, accent, text} => {
                let (name, bg, acc, txt) = (name.trim().to_owned(), background, accent, text);
                if name.is_empty() || !dynais_core::config::safe_field(&name, 64)
                    || [&bg, &acc, &txt].iter().any(|v| v.len() != 7 || !dynais_core::security::is_valid_hex_color(v)) {
                    return;
                }
                {
                    let mut st = self.state.state_guard();
                    st.cfg.auto_theme = false;
                    st.cfg.set_palette([bg.clone(), acc.clone(), txt.clone()]);
                    let op = (st.cfg.active_opacity() * 100.0).round() as i32;
                    st.custom_themes.retain(|c| c.name != name);
                    st.custom_themes.push(CustomTheme {
                        name,
                        bg,
                        accent: acc,
                        text: txt,
                        opacity: op,
                    });
                    let snapshot = st.custom_themes.clone();
                    self.writer.after_saves(move || {
                        if let Err(e) = save_custom_themes(&snapshot) { eprintln!("DynaIS settings write failed: {e}"); }
                    });
                    self.writer.save(&st.cfg, None);
                }
                self.push(false);
            }
            Slot::ApplyCustomColors {background, accent, text} => {
                let (bg, acc, txt) = (background, accent, text);
                {
                    let mut st = self.state.state_guard();
                    st.cfg.auto_theme = false;
                    st.cfg.set_palette([bg, acc, txt]);
                    self.writer.save(&st.cfg, None);
                }
                self.push(false);
            }
            Slot::AddShortcut {name, icon, command} => {
                if !dynais_core::config::valid_shortcut(&name, &icon, &command) { return; }
                let (nm, ic, cm) = (name, icon, command);
                if !cm.trim().is_empty() {
                    let mut st = self.state.state_guard();
                    if st.shortcuts.len() >= 24 { return; }
                    st.shortcuts.push(Shortcut {
                        hidden: false,
                        name: if nm.trim().is_empty() { "Uygulama".into() } else { nm.trim().into() },
                        icon: if ic.trim().is_empty() { "application-x-executable".into() } else { ic.trim().into() },
                        cmd: cm.trim().into(),
                    });
                    let snapshot = st.shortcuts.clone();
                    self.writer.after_saves(move || {
                        if let Err(e) = save_shortcuts_raw(&snapshot) { eprintln!("DynaIS settings write failed: {e}"); }
                    });
                }
                self.push(false);
            }
            Slot::UpdateShortcut {row, name, icon, command} => {
                if !dynais_core::config::valid_shortcut(&name, &icon, &command) { return; }
                let nm = name.trim().to_string();
                let ic = icon.trim().to_string();
                let cm = command.trim().to_string();
                if !cm.is_empty() {
                    let mut st = self.state.state_guard();
                    if row >= 0 && (row as usize) < st.shortcuts.len() {
                        st.shortcuts[row as usize] = Shortcut {
                            hidden: st.shortcuts[row as usize].hidden,
                            name: if nm.is_empty() { "Uygulama".into() } else { nm },
                            icon: if ic.is_empty() { "application-x-executable".into() } else { ic },
                            cmd: cm,
                        };
                        let snapshot = st.shortcuts.clone();
                    self.writer.after_saves(move || {
                        if let Err(e) = save_shortcuts_raw(&snapshot) { eprintln!("DynaIS settings write failed: {e}"); }
                    });
                    }
                }
                self.push(false);
            }
            Slot::DeleteShortcut {row} => {
                {
                    let mut st = self.state.state_guard();
                    if row >= 0 && (row as usize) < st.shortcuts.len() {
                        st.shortcuts.remove(row as usize);
                        let snapshot = st.shortcuts.clone();
                    self.writer.after_saves(move || {
                        if let Err(e) = save_shortcuts_raw(&snapshot) { eprintln!("DynaIS settings write failed: {e}"); }
                    });
                    }
                }
                self.push(false);
            }
            Slot::MoveShortcut {row, delta} => {
                {
                    let mut st = self.state.state_guard();
                    let nr = row + delta;
                    let len = st.shortcuts.len() as i32;
                    if row >= 0 && row < len && nr >= 0 && nr < len {
                        st.shortcuts.swap(row as usize, nr as usize);
                        let snapshot = st.shortcuts.clone();
                    self.writer.after_saves(move || {
                        if let Err(e) = save_shortcuts_raw(&snapshot) { eprintln!("DynaIS settings write failed: {e}"); }
                    });
                    }
                }
                self.push(false);
            }
            Slot::ResetShortcuts {} => {
                {
                    let mut st = self.state.state_guard();
                    st.shortcuts = default_shortcuts();
                    let snapshot = st.shortcuts.clone();
                    self.writer.after_saves(move || {
                        if let Err(e) = save_shortcuts_raw(&snapshot) { eprintln!("DynaIS settings write failed: {e}"); }
                    });
                }
                self.push(false);
            }
            Slot::ExportBackup {destination} => {
                let dest = destination;
                let (cfg, shortcuts) = {
                    let st = self.state.state_guard();
                    (st.cfg.clone(), st.shortcuts.clone())
                };
                let app = self.clone();
                self.writer.after_saves(move || {
                    let result = export_backup_to_file(Path::new(&dest), &cfg, &shortcuts);
                    let mut st = app.state.state_guard();
                    match result {
                        Ok(saved) => {
                            let msg = st.tr.get("backup_saved_msg").cloned().unwrap_or_else(|| "Kaydedildi:".into());
                            st.backup_status = format!("{} {}", msg, saved.display());
                        }
                        Err(e) => {
                            let msg = st.tr.get("backup_err_msg").cloned().unwrap_or_else(|| "Hata:".into());
                            st.backup_status = format!("{} {}", msg, e);
                        }
                    }
                    drop(st);
                    app.push(false);
                });
            }
            Slot::ImportBackup {source} => self.preview_import(Some(PathBuf::from(source))),
            Slot::RestoreLatestSnapshot {} => self.preview_import(None),
            Slot::ConfirmRestore {revision, accepted, selection, clear} =>{
                let mut st=self.state.state_guard();
                let Some((seq,base,old,mut preview))=st.pending.take() else{return;};
                if revision!=seq || !accepted{return;}
                if st.cfg!=base || st.shortcuts!=old {st.backup_status="Ayarlar değişti. Yedeği yeniden açın.".into();drop(st);self.push(false);return;}
                let checked=Some(&selection);
                if let Some(commands) = palette::confirmed(preview.pending_commands.take(), &selection) {
                    preview.cfg.slash_commands = commands;
                }
                preview.shortcuts=confirmed_shortcuts(preview.shortcuts,checked,clear);
                st.importing=true;drop(st);
                let app=self.clone();
                self.writer.after_saves(move||{
                    let result=dynais_core::config::commit_approved(&preview);
                    let mut st=app.state.state_guard();
                    st.importing=false;
                    match result{
                        Ok(())=>{st.tr=shared_translations(&preview.cfg.language);st.cfg=preview.cfg;
                            if let Some(v)=preview.cc_layout{st.layout=v;}
                            if let Some(v)=preview.shortcuts{st.shortcuts=v;}
                            if let Some(themes)=preview.custom_themes {st.custom_themes=themes;}
                            st.installed_apps=Arc::from([]);
                            st.backup_status=st.tr.get("backup_restored_msg").cloned().unwrap_or_else(||"Geri yüklendi.".into());}
                        Err(e)=>st.backup_status=e.to_string(),
                    }
                    drop(st);
                    app.push(true);
                });
            }
            Slot::CreateQuickSnapshot {} => {
                let (cfg, shortcuts) = {
                    let st = self.state.state_guard();
                    (st.cfg.clone(), st.shortcuts.clone())
                };
                let app = self.clone();
                self.writer.after_saves(move || {
                    let result = create_quick_backup(&cfg, &shortcuts, "snapshot");
                    let mut st = app.state.state_guard();
                    match result {
                        Ok(saved) => {
                            let msg = st.tr.get("backup_saved_msg").cloned().unwrap_or_else(|| "Kaydedildi:".into());
                            let fname = saved.file_name().and_then(|s| s.to_str()).unwrap_or("");
                            st.backup_status = format!("{} {}", msg, fname);
                        }
                        Err(e) => {
                            let msg = st.tr.get("backup_err_msg").cloned().unwrap_or_else(|| "Hata:".into());
                            st.backup_status = format!("{} {}", msg, e);
                        }
                    }
                    drop(st);
                    app.push(false);
                });
            }
            Slot::SystemUpdate {} =>{
                let use_island = self.state.state_guard().cfg.island_sudo_prompt;
                let app=self.clone();
                thread::spawn(move||{
                    if use_island && matches!(ipc::request(&socket_path(), "OPEN_SUDO_UPDATE").as_deref(), Ok("OK")) {
                        return;
                    }
                    let Some(daemon)=env::current_exe().ok().map(|x|x.with_file_name("dynais")) else{return};
                    for (term,flag) in [("konsole","-e"),("gnome-terminal","--"),("xfce4-terminal","-x"),("foot","-e"),("kitty","-e"),("alacritty","-e"),("xterm","-e")] {
                        let terminal=Path::new("/usr/bin").join(term);
                        let terminal=if terminal.is_file(){terminal}else{Path::new("/run/current-system/sw/bin").join(term)};
                        if let Ok(mut child)=std::process::Command::new(terminal).arg(flag).arg(&daemon).arg("--system-update").spawn(){
                            let _=child.wait();return;
                        }
                    }
                    app.state.state_guard().update_status =
                        "Terminalde çalıştırın / Run in a terminal: dynais --system-update".into();
                    app.push(false);
                });
            }
            Slot::CheckUpdate {} => {
                let repo = {
                    let mut st = self.state.state_guard();
                    if st.update_busy {
                        return;
                    }
                    st.update_busy = true;
                    st.update_available = false;
                    st.update_status = st.tr.get("upd_status_checking").cloned().unwrap_or_else(|| "Kontrol ediliyor...".into());
                    if st.cfg.github_repo.trim().is_empty() {
                        DEFAULT_GITHUB_REPO.to_string()
                    } else {
                        st.cfg.github_repo.clone()
                    }
                };
                self.push(false);
                let app = Arc::clone(self);
                thread::spawn(move || {
                    let res = check_github_update(&repo, APP_VERSION);
                    {
                        let mut st = app.state.state_guard();
                        st.update_busy = false;
                        match res {
                            Ok(info) => {
                                if info.has_update {
                                    let av = st.tr.get("upd_status_available").cloned().unwrap_or_else(|| "Yeni sürüm:".into());
                                    let notes: String = info.body.chars().take(240).collect();
                                    st.update_status = if notes.is_empty() {
                                        format!("{} {}", av, info.tag_name)
                                    } else {
                                        format!("{} {}\n{}", av, info.tag_name, notes)
                                    };
                                    match dynais_core::updater::installation_policy(&info) {
                                        Ok(()) => st.update_available = true,
                                        Err(e) => {
                                            st.update_status = e;
                                            st.update_available = false;
                                        }
                                    }
                                } else {
                                    let up = st.tr.get("upd_status_uptodate").cloned().unwrap_or_else(|| "Güncel".into());
                                    st.update_status = format!("{} — {}", up, APP_DISPLAY_VERSION);
                                    st.update_available = false;
                                }
                                st.latest_release = Some(info);
                            }
                            Err(e) => {
                                let er = st.tr.get("upd_status_error").cloned().unwrap_or_else(|| "Hata:".into());
                                st.update_status = format!("{} {}", er, e);
                                st.latest_release = None;
                            }
                        }
                    }
                    app.push(false);
                });
            }
            Slot::InstallUpdate {} => {
                let job = {
                    let mut st = self.state.state_guard();
                    if st.update_busy {
                        return;
                    }
                    let Some(rel) = st.latest_release.clone() else { return };
                    st.update_busy = true;
                    st.update_available = false;
                    st.update_status = st.tr.get("upd_status_downloading").cloned().unwrap_or_else(|| "İndiriliyor...".into());
                    (rel, st.cfg.clone(), st.shortcuts.clone())
                };
                self.push(false);
                let app = Arc::clone(self);
                thread::spawn(move || {
                    let res = install_github_update(&job.0, &job.1, &job.2, false);
                    {
                        let mut st = app.state.state_guard();
                        st.update_busy = false;
                        match res {
                            Ok(_) => {
                                st.update_status = st.tr.get("upd_status_done").cloned().unwrap_or_else(|| "Güncelleme tamamlandı!".into());
                            }
                            Err(e) => {
                                st.update_available = true;
                                let er = st.tr.get("upd_install_error").cloned().unwrap_or_else(|| "Hata:".into());
                                st.update_status = format!("{} {}", er, e);
                            }
                        }
                    }
                    app.push(false);
                });
            }
            Slot::RestartService {} => {
                {
                    let mut st = self.state.state_guard();
                    if st.restart_status == "service_restarting" { return; }
                    st.restart_status = "service_restarting";
                }
                self.push(false);
                let app = Arc::clone(self);
                self.writer.after_saves(move || {
                    let status = if restart_service() { "service_restarted" } else { "service_restart_failed" };
                    app.state.state_guard().restart_status = status;
                    app.push(false);
                });
            }
            Slot::SendPreviewCmd {command, first, second} => {
                let (cmd, a1, a2) = (command, first, second);
                if !ipc::field_ok(&a1) || !ipc::field_ok(&a2) {
                    return;
                }
                let line = match cmd.as_str() {
                    "toggle" => "TOGGLE\n".to_string(),
                    "notify" => format!("NOTIFY\t{}\t{}\n", a1, a2),
                    "volume" => format!("VOLUME\t{}\n", a1),
                    "brightness" => format!("BRIGHTNESS\t{}\n", a1),
                    "battery" => format!("BATTERY\t{}\t{}\n", a1, a2),
                    "PROGRESS_PREVIEW" => "PROGRESS_PREVIEW\n".to_owned(),
                    "dnd_glow" | "DND_GLOW" => format!("DND_GLOW\t{}\t{}\n", a1, a2),
                    _ => return,
                };
                self.writer.save(&self.state.state_guard().cfg, Some(line));
            }
        }
    }
    fn preview_import(self:&Arc<Self>, path:Option<PathBuf>) {
                let (seq,base,old)={
                    let mut st=self.state.state_guard();
                    st.pending=None;
                    st.import_seq=st.import_seq.wrapping_add(1);
                    (st.import_seq,st.cfg.clone(),st.shortcuts.clone())
                };
                let app=self.clone();
                self.writer.after_saves(move||{
                    let result=path.or_else(get_latest_quick_backup_path).ok_or("Yedek bulunamadı".into()).and_then(|p|preview_backup(&p,&base));
                    let mut st=app.state.state_guard();
                    if seq!=st.import_seq{return;}
                    match result{
                        Ok(preview)=>{
                            let msg=json!({"restorePreview":{"id":seq,"shortcuts":preview.shortcuts,"commands":preview.pending_commands,"themes":preview.custom_themes.is_some(),"layout":preview.cc_layout.is_some()}});
                            st.pending=Some((seq,base,old,preview));
                            drop(st);
                            let data = msg.to_string();
                            unsafe {
                                qt_settings_push_patch(data.as_ptr().cast(), data.len());
                            }
                        }
                        Err(e) => {
                            st.backup_status = e;
                            drop(st);
                            app.push(false);
                        }
                    }
                });
            }

}

#[no_mangle]
/// # Safety
/// Non-null pointers must be live for this call. Text arguments are NUL-terminated.
/// The context, if present, is borrowed from the matching boxed Arc in main.
pub unsafe extern "C" fn rust_settings_on_slot(
    rust_ctx: *mut c_void,
    method_utf8: *const c_char,
    args_json_utf8: *const c_char,
) {
    boundary::callback(|| {
        if rust_ctx.is_null() || method_utf8.is_null() {
            return;
        }
        let app = unsafe { &*(rust_ctx as *const Arc<SettingsApp>) };
        let method = unsafe { CStr::from_ptr(method_utf8) }.to_string_lossy();
        let args: Vec<Value> = if !args_json_utf8.is_null() {
            let s = unsafe { CStr::from_ptr(args_json_utf8) }.to_string_lossy();
            match serde_json::from_str(&s) { Ok(v)=>v,Err(_)=>return }
        } else {
            Vec::new()
        };
        app.handle_slot(&method, &args);
    });
}

fn main() {
    let args: Vec<String> = env::args_os()
        .map(|v| v.to_string_lossy().into_owned())
        .collect();
    if args.iter().any(|a| a == "--version" || a == "-v") {
        println!("dynais-settings {} (Rust Material 3 GUI)", APP_DISPLAY_VERSION);
        return;
    }

    // Standard xdg-shell Wayland window with native window decorations (never inherit XCB from daemon)
    env::remove_var("QT_WAYLAND_SHELL_INTEGRATION");
    if env::var_os("WAYLAND_DISPLAY").is_some() {
        env::remove_var("QT_QPA_PLATFORM");
    }

    let Ok(dir) = ipc::runtime() else {
        eprintln!("No private runtime directory");
        return;
    };
    let sock_path = dir.join("dynais-settings.sock");
    let _lock = match ipc::lock(&dir.join("dynais-settings.lock")) {
        Ok(f) => f,
        Err(_) => {
            let token = env::var("XDG_ACTIVATION_TOKEN")
                .or_else(|_| env::var("DESKTOP_STARTUP_ID"))
                .unwrap_or_default();
            if token.len() <= 512 && ipc::field_ok(&token) {
                let _ = ipc::request(&sock_path, &format!("RAISE:{token}"));
            }
            return;
        }
    };
    let Ok(listener)=ipc::bind(&sock_path) else{return;};
    let Ok(wake)=boundary::shutdown_fd() else{return;};
    let server=thread::spawn(move||ipc::serve(listener,|line|{
        let token=line.strip_prefix("RAISE:")?;
        if token.len()>512 || !ipc::field_ok(token){return None;}
        unsafe{qt_settings_raise_window(token.as_ptr().cast(),token.len());}
        Some("OK".into())
    },||{}));
    dynais_core::hardware::hardware();
    let settings_app = SettingsApp::new();
    let mut init_json = settings_app.build_snapshot(true);

    let Ok(mut qt_args) = boundary::QtArgs::new() else {
        return;
    };
    let ver_c = CString::new(APP_DISPLAY_VERSION).unwrap();

    let mut boxed = Box::new(settings_app);
    let ctx_ptr = std::ptr::from_mut(&mut *boxed).cast::<c_void>();
    let code = unsafe {
        qt_run_settings_app(
            qt_args.argc,
            qt_args.argv.as_mut_ptr(),
            ver_c.as_ptr(),
            ctx_ptr,
            boundary::InitialJson::borrow(&mut init_json),
            SETTINGS_ICON_PNG.as_ptr(),
            SETTINGS_ICON_PNG.len(),
            wake,
        )
    };
    boundary::request_shutdown();
    let _ = server.join();
    boxed.writer.finish();
    drop(boxed);
    let _ = std::fs::remove_file(&sock_path);
    std::process::exit(if boundary::failed() { 1 } else { code });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restore_commands_and_empty_lists_require_explicit_consent(){
        let shortcut=Shortcut{hidden:false,name:"entry".into(),icon:"app".into(),cmd:"example".into()};
        let items=Some(vec![shortcut.clone()]);
        assert_eq!(confirmed_shortcuts(items.clone(),None,true),None);
        assert_eq!(confirmed_shortcuts(items.clone(),Some(&vec![json!(1)]),false),None);
        assert_eq!(confirmed_shortcuts(items,Some(&vec![json!(0)]),false),Some(vec![shortcut]));
        assert_eq!(confirmed_shortcuts(None,None,true),None);
        assert_eq!(confirmed_shortcuts(Some(vec![]),None,false),None);
        assert_eq!(confirmed_shortcuts(Some(vec![]),None,true),Some(vec![]));
    }
}

#[test]
fn language_and_visualizer_propagate_through_settings_snapshots(){
    for &(lang,_) in LANGUAGES{
        let cfg=DynaisConfig{language:lang.into(),monitor_follow:"primary".into(),visualizer_bars:31,..Default::default()};
        let view=config_snapshot(&cfg, &CcLayout::default());
        assert_eq!(view["rtl"],matches!(lang,"ar"|"he"|"ur"|"fa"));
        assert_eq!(view["monitor_follow"],"primary");
        assert_eq!(view["visualizer_bars"],31);
    }
}
#[test]
fn settings_rejects_wrong_parameter_types(){
    assert!(Slot::decode("setIntKey",&[json!("visualizer_bars"),json!("8")]).is_none());
    assert!(Slot::decode("setIntKey",&[json!("visualizer_bars"),json!(8)]).is_some());
    assert!(Slot::decode("confirmRestore",&[json!(5),json!(true),json!([])]).is_none());
    assert!(Slot::decode("confirmRestore",&[json!(5),json!(true),json!([]),json!(false)]).is_some());
}
