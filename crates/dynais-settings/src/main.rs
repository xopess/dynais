use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::env;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use dynais_core::config::{
    create_quick_backup, default_shortcuts, export_backup_to_file, get_latest_quick_backup_path,
    import_backup_from_file, load_config, load_custom_themes, load_shortcuts_raw,
    normalize_media_effect, progress_effect, progress_edge_effect, progress_color_mode, progress_custom_color,
    save_config, save_custom_themes, save_shortcuts_raw, socket_path, translations_to_json,
    CustomTheme, DynaisConfig, Shortcut, BUILTIN_THEMES,
};
use dynais_core::desktop::{shared_desktop_apps, DesktopApp};
use dynais_core::fonts::{ensure_clock_font_cached, CLOCK_FONTS};
use dynais_core::i18n::{shared_translations, LANGUAGES};
use dynais_core::updater::{check_github_update, install_github_update, ReleaseInfo};
use dynais_core::{APP_VERSION, DEFAULT_GITHUB_REPO};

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
        initial_json_ptr: *const c_char,
        initial_json_len: usize,
        icon_png_ptr: *const u8,
        icon_png_len: usize,
    ) -> c_int;
}

struct SettingsState {
    cfg: DynaisConfig,
    tr: Arc<BTreeMap<String, String>>,
    shortcuts: Vec<Shortcut>,
    installed_apps: Arc<[DesktopApp]>,
    loading_apps: bool,
    custom_themes: Vec<CustomTheme>,
    latest_release: Option<ReleaseInfo>,
    restart_status: &'static str,
    backup_status: String,
    update_status: String,
    update_busy: bool,
    update_available: bool,
}

fn daemon_request(command: &str) -> std::io::Result<String> {
    let mut socket = UnixStream::connect(socket_path())?;
    let timeout = Some(Duration::from_millis(500));
    socket.set_read_timeout(timeout)?;
    socket.set_write_timeout(timeout)?;
    writeln!(socket, "{command}")?;
    let mut response = String::new();
    std::io::BufRead::read_line(&mut std::io::BufReader::new(socket), &mut response)?;
    Ok(response.trim().to_owned())
}

fn restart_service() -> bool {
    use std::process::Command;
    let systemctl = |action: &str| Command::new("systemctl")
        .args(["--user", "--no-ask-password", action, "dynais.service"])
        .output().is_ok_and(|out| out.status.success());
    if systemctl("is-active") || daemon_request("PING").as_deref().ok() != Some("PONG") {
        if !systemctl("restart") { return false; }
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

struct SettingsApp {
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
            state: Mutex::new(SettingsState {
                cfg,
                tr,
                shortcuts,
                installed_apps: Arc::from([]),
                loading_apps: false,
                custom_themes,
                latest_release: None,
                restart_status: "",
                backup_status: String::new(),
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
        let st = self.state.lock().unwrap();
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
        let cur_bg = st.cfg.bg_color.to_lowercase();
        let cur_acc = st.cfg.accent_color.to_lowercase();
        let cur_txt = st.cfg.text_color.to_lowercase();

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

        let mut map = serde_json::Map::new();
        map.insert("cfg".into(), serde_json::to_value(&st.cfg).unwrap_or(json!({})));
        if include_static_lists { map.insert("tr".into(), translations_to_json(&st.tr)); }
        map.insert("shortcuts".into(), serde_json::to_value(&st.shortcuts).unwrap_or(json!([])));
        map.insert("clockFonts".into(), json!(clock_fonts));
        map.insert("themes".into(), json!(themes));
        map.insert("selectedThemeIdx".into(), json!(sel_theme_idx));
        map.insert("appVersion".into(), json!(APP_VERSION));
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
        let patch = json!({"cfg": &self.state.lock().unwrap().cfg}).to_string();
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
        let s0 = || args.first().and_then(|v| v.as_str()).unwrap_or("").to_string();
        let s1 = || args.get(1).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let s2 = || args.get(2).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let s3 = || args.get(3).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let i0 = || args.first().and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let i1 = || args.get(1).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let b1 = || args.get(1).and_then(|v| v.as_bool()).unwrap_or(false);

        match method {
            "loadInstalledApps" => {
                let mut st = self.state.lock().unwrap();
                if st.loading_apps { return; }
                st.loading_apps = true;
                drop(st);
                let app = Arc::clone(self);
                thread::spawn(move || {
                    let apps = shared_desktop_apps();
                    let mut st = app.state.lock().unwrap();
                    st.loading_apps = false;
                    if Arc::ptr_eq(&st.installed_apps, &apps) { return; }
                    st.installed_apps = apps;
                    drop(st);
                    unsafe { qt_settings_apps_ready(); }
                });
            }
            "publishInstalledApps" => {
                let patch = json!({"installedApps": Self::installed_apps_json(&self.state.lock().unwrap())}).to_string();
                unsafe { qt_settings_push_patch(patch.as_ptr().cast(), patch.len()); }
            }
            "flushConfig" => { let _ = save_config(&self.state.lock().unwrap().cfg); }
            "setIntKey" => {
                let (k, v) = (s0(), i1());
                {
                    let mut st = self.state.lock().unwrap();
                    let (field, value) = match k.as_str() {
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
            "setBoolKey" => {
                let (k, v) = (s0(), b1());
                {
                    let mut st = self.state.lock().unwrap();
                    match k.as_str() {
                        "clock_24h" => st.cfg.clock_24h = v,
                        "show_shortcut_labels" => st.cfg.show_shortcut_labels = v,
                        "show_cc_tile_labels" => st.cfg.show_cc_tile_labels = v,
                        "cc_close_on_outside_click" => st.cfg.cc_close_on_outside_click = v,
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
                        "hover_expand" => st.cfg.hover_expand = v,
                        "expand_on_track_change" => st.cfg.expand_on_track_change = v,
                        "desktop_type_search" => st.cfg.desktop_type_search = v,
                        "suppress_de_search" => st.cfg.suppress_de_search = v,
                        "reduce_motion" => st.cfg.reduce_motion = v,
                        "auto_update" => st.cfg.auto_update = v,
                        _ => {}
                    }
                    let _ = save_config(&st.cfg);
                }
                self.push(false);
            }
            "setStrKey" => {
                let (k, v) = (s0(), s1());
                {
                    let mut st = self.state.lock().unwrap();
                    match k.as_str() {
                        "idle_mode" => st.cfg.idle_mode = v,
                        "progress_edge_effect" => st.cfg.progress_edge_effect = progress_edge_effect(&v).to_owned(),
                        "progress_effect" => st.cfg.progress_effect = progress_effect(&v).to_owned(),
                        "progress_color_mode" => st.cfg.progress_color_mode = progress_color_mode(&v).to_owned(),
                        "progress_custom_color" => st.cfg.progress_custom_color = progress_custom_color(&v).to_owned(),
                        "media_effect" => {
                            if let Some(effect) = normalize_media_effect(&v) {
                                st.cfg.media_effect = effect.to_string();
                            }
                        }
                        "dnd_glow_effect" => st.cfg.dnd_glow_effect = v,
                        "osd_style" => st.cfg.osd_style = if v == "fill" { "fill".into() } else { "classic".into() },
                        "cc_btn_anim" => st.cfg.cc_btn_anim = v,
                        "hotkey_search" => st.cfg.hotkey_search = v,
                        "hotkey_controls" => st.cfg.hotkey_controls = v,
                        "hotkey_calendar" => st.cfg.hotkey_calendar = v,
                        "hotkey_tasks" => st.cfg.hotkey_tasks = v,
                        "hotkey_apps" => st.cfg.hotkey_apps = v,
                        "hotkey_notifications" => st.cfg.hotkey_notifications = v,
                        "media_cc_click_mode" => st.cfg.media_cc_click_mode = v,
                        "default_cc_tab" => st.cfg.default_cc_tab = v,
                        "bg_color" => st.cfg.bg_color = v,
                        "accent_color" => st.cfg.accent_color = v,
                        "text_color" => st.cfg.text_color = v,
                        "update_check_interval_hours" => {
                            if let Ok(n) = v.parse::<i32>() {
                                st.cfg.update_check_interval_hours = n.clamp(1, 720);
                            }
                        }
                        _ => {}
                    }
                    let _ = save_config(&st.cfg);
                }
                self.push(false);
            }
            "setOpacityPct" => {
                let pct = i0().clamp(30, 100);
                {
                    let mut st = self.state.lock().unwrap();
                    let value = f64::from(pct) / 100.0;
                    if st.cfg.bg_opacity == value { return; }
                    st.cfg.bg_opacity = value;
                }
                self.push_slider_config();
            }
            "selectClockFont" => {
                let fid = s0();
                {
                    let mut st = self.state.lock().unwrap();
                    st.cfg.clock_font = fid.clone();
                    let _ = save_config(&st.cfg);
                }
                self.push(false);
                if fid != "original" && !fid.is_empty() {
                    thread::spawn(move || { ensure_clock_font_cached(&fid, true); });
                }
            }
            "selectLanguage" => {
                let code = s0();
                {
                    let mut st = self.state.lock().unwrap();
                    if st.cfg.language == code {
                        return;
                    }
                    st.cfg.language = code.clone();
                    st.tr = shared_translations(&code);
                    st.update_status = st.tr.get("upd_status_idle").cloned().unwrap_or_default();
                    let _ = save_config(&st.cfg);
                }
                self.push(true);
            }
            "selectTheme" => {
                let idx = i0() as usize;
                {
                    let mut st = self.state.lock().unwrap();
                    let builtin_len = BUILTIN_THEMES.len();
                    if idx < builtin_len {
                        let (_, bg, acc, txt, op) = BUILTIN_THEMES[idx];
                        st.cfg.bg_color = bg.to_string();
                        st.cfg.accent_color = acc.to_string();
                        st.cfg.text_color = txt.to_string();
                        st.cfg.bg_opacity = (op as f64) / 100.0;
                        let _ = save_config(&st.cfg);
                    } else if idx - builtin_len < st.custom_themes.len() {
                        let ct = st.custom_themes[idx - builtin_len].clone();
                        st.cfg.bg_color = ct.bg;
                        st.cfg.accent_color = ct.accent;
                        st.cfg.text_color = ct.text;
                        st.cfg.bg_opacity = (ct.opacity.clamp(30, 100) as f64) / 100.0;
                        let _ = save_config(&st.cfg);
                    }
                }
                self.push(false);
            }
            "saveCustomTheme" => {
                let (name, bg, acc, txt) = (s0(), s1(), s2(), s3());
                {
                    let mut st = self.state.lock().unwrap();
                    st.cfg.bg_color = bg.clone();
                    st.cfg.accent_color = acc.clone();
                    st.cfg.text_color = txt.clone();
                    let op = (st.cfg.bg_opacity * 100.0).round() as i32;
                    st.custom_themes.retain(|c| c.name != name);
                    st.custom_themes.push(CustomTheme {
                        name,
                        bg,
                        accent: acc,
                        text: txt,
                        opacity: op,
                    });
                    let _ = save_custom_themes(&st.custom_themes);
                    let _ = save_config(&st.cfg);
                }
                self.push(false);
            }
            "applyCustomColors" => {
                let (bg, acc, txt) = (s0(), s1(), s2());
                {
                    let mut st = self.state.lock().unwrap();
                    st.cfg.bg_color = bg;
                    st.cfg.accent_color = acc;
                    st.cfg.text_color = txt;
                    let _ = save_config(&st.cfg);
                }
                self.push(false);
            }
            "addShortcut" => {
                let (nm, ic, cm) = (s0(), s1(), s2());
                if !cm.trim().is_empty() {
                    let mut st = self.state.lock().unwrap();
                    st.shortcuts.push(Shortcut {
                        hidden: false,
                        name: if nm.trim().is_empty() { "Uygulama".into() } else { nm.trim().into() },
                        icon: if ic.trim().is_empty() { "application-x-executable".into() } else { ic.trim().into() },
                        cmd: cm.trim().into(),
                    });
                    let _ = save_shortcuts_raw(&st.shortcuts);
                }
                self.push(false);
            }
            "updateShortcut" => {
                let row = i0();
                let nm = args.get(1).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                let ic = args.get(2).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                let cm = args.get(3).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                if !cm.is_empty() {
                    let mut st = self.state.lock().unwrap();
                    if row >= 0 && (row as usize) < st.shortcuts.len() {
                        st.shortcuts[row as usize] = Shortcut {
                            hidden: st.shortcuts[row as usize].hidden,
                            name: if nm.is_empty() { "Uygulama".into() } else { nm },
                            icon: if ic.is_empty() { "application-x-executable".into() } else { ic },
                            cmd: cm,
                        };
                        let _ = save_shortcuts_raw(&st.shortcuts);
                    }
                }
                self.push(false);
            }
            "deleteShortcut" => {
                let row = i0();
                {
                    let mut st = self.state.lock().unwrap();
                    if row >= 0 && (row as usize) < st.shortcuts.len() {
                        st.shortcuts.remove(row as usize);
                        let _ = save_shortcuts_raw(&st.shortcuts);
                    }
                }
                self.push(false);
            }
            "moveShortcut" => {
                let (row, delta) = (i0(), i1());
                {
                    let mut st = self.state.lock().unwrap();
                    let nr = row + delta;
                    let len = st.shortcuts.len() as i32;
                    if row >= 0 && row < len && nr >= 0 && nr < len {
                        st.shortcuts.swap(row as usize, nr as usize);
                        let _ = save_shortcuts_raw(&st.shortcuts);
                    }
                }
                self.push(false);
            }
            "resetShortcuts" => {
                {
                    let mut st = self.state.lock().unwrap();
                    st.shortcuts = default_shortcuts();
                    let _ = save_shortcuts_raw(&st.shortcuts);
                }
                self.push(false);
            }
            "exportBackup" => {
                let dest = s0();
                {
                    let mut st = self.state.lock().unwrap();
                    match export_backup_to_file(Path::new(&dest), &st.cfg, &st.shortcuts) {
                        Ok(saved) => {
                            let msg = st.tr.get("backup_saved_msg").cloned().unwrap_or_else(|| "Kaydedildi:".into());
                            st.backup_status = format!("{} {}", msg, saved.display());
                        }
                        Err(e) => {
                            let msg = st.tr.get("backup_err_msg").cloned().unwrap_or_else(|| "Hata:".into());
                            st.backup_status = format!("{} {}", msg, e);
                        }
                    }
                }
                self.push(false);
            }
            "importBackup" => {
                let src = s0();
                let mut lang_changed = false;
                {
                    let mut st = self.state.lock().unwrap();
                    match import_backup_from_file(Path::new(&src)) {
                        Ok((new_cfg, new_sc)) => {
                            lang_changed = new_cfg.language != st.cfg.language;
                            st.tr = shared_translations(&new_cfg.language);
                            st.cfg = new_cfg;
                            if !new_sc.is_empty() {
                                st.shortcuts = new_sc;
                                let _ = save_shortcuts_raw(&st.shortcuts);
                            }
                            let _ = save_config(&st.cfg);
                            st.backup_status = st.tr.get("backup_restored_msg").cloned().unwrap_or_else(|| "Geri yüklendi.".into());
                        }
                        Err(e) => {
                            let msg = st.tr.get("backup_err_msg").cloned().unwrap_or_else(|| "Hata:".into());
                            st.backup_status = format!("{} {}", msg, e);
                        }
                    }
                }
                self.push(lang_changed);
            }
            "createQuickSnapshot" => {
                {
                    let mut st = self.state.lock().unwrap();
                    match create_quick_backup(&st.cfg, &st.shortcuts, "snapshot") {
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
                }
                self.push(false);
            }
            "restoreLatestSnapshot" => {
                let mut lang_changed = false;
                {
                    let mut st = self.state.lock().unwrap();
                    if let Some(latest) = get_latest_quick_backup_path() {
                        match import_backup_from_file(&latest) {
                            Ok((new_cfg, new_sc)) => {
                                lang_changed = new_cfg.language != st.cfg.language;
                                st.tr = shared_translations(&new_cfg.language);
                                st.cfg = new_cfg;
                                if !new_sc.is_empty() {
                                    st.shortcuts = new_sc;
                                    let _ = save_shortcuts_raw(&st.shortcuts);
                                }
                                let _ = save_config(&st.cfg);
                                let ok_msg = st.tr.get("backup_restored_msg").cloned().unwrap_or_else(|| "Geri yüklendi.".into());
                                let fname = latest.file_name().and_then(|s| s.to_str()).unwrap_or("");
                                st.backup_status = format!("{} — {}", ok_msg, fname);
                            }
                            Err(e) => {
                                let msg = st.tr.get("backup_err_msg").cloned().unwrap_or_else(|| "Hata:".into());
                                st.backup_status = format!("{} {}", msg, e);
                            }
                        }
                    } else {
                        let msg = st.tr.get("backup_err_msg").cloned().unwrap_or_else(|| "Hata:".into());
                        st.backup_status = format!("{} Yedek bulunamadı", msg);
                    }
                }
                self.push(lang_changed);
            }
            "checkUpdate" => {
                let repo = {
                    let mut st = self.state.lock().unwrap();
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
                        let mut st = app.state.lock().unwrap();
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
                                    st.update_available = true;
                                } else {
                                    let up = st.tr.get("upd_status_uptodate").cloned().unwrap_or_else(|| "Güncel".into());
                                    st.update_status = format!("{} — v{}", up, APP_VERSION);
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
            "installUpdate" => {
                let job = {
                    let mut st = self.state.lock().unwrap();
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
                    let res = install_github_update(&job.0, &job.1, &job.2);
                    {
                        let mut st = app.state.lock().unwrap();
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
            "restartService" => {
                {
                    let mut st = self.state.lock().unwrap();
                    if st.restart_status == "service_restarting" { return; }
                    st.restart_status = "service_restarting";
                }
                self.push(false);
                let app = Arc::clone(self);
                thread::spawn(move || {
                    let status = if restart_service() { "service_restarted" } else { "service_restart_failed" };
                    app.state.lock().unwrap().restart_status = status;
                    app.push(false);
                });
            }
            "sendPreviewCmd" => {
                let (cmd, a1, a2) = (s0(), s1(), s2());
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
                if let Ok(mut stream) = UnixStream::connect(socket_path()) {
                    let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));
                    let _ = stream.write_all(line.as_bytes());
                }
            }
            _ => {}
        }
    }
}

#[no_mangle]
pub extern "C" fn rust_settings_on_slot(
    rust_ctx: *mut c_void,
    method_utf8: *const c_char,
    args_json_utf8: *const c_char,
) {
    if rust_ctx.is_null() || method_utf8.is_null() {
        return;
    }
    let app = unsafe { &*(rust_ctx as *const Arc<SettingsApp>) };
    let method = unsafe { CStr::from_ptr(method_utf8) }.to_string_lossy();
    let args: Vec<Value> = if !args_json_utf8.is_null() {
        let s = unsafe { CStr::from_ptr(args_json_utf8) }.to_string_lossy();
        serde_json::from_str(&s).unwrap_or_default()
    } else {
        Vec::new()
    };
    app.handle_slot(&method, &args);
}

fn settings_socket_path() -> PathBuf {
    if let Some(rt) = env::var_os("XDG_RUNTIME_DIR") {
        PathBuf::from(rt).join("dynais-settings.sock")
    } else {
        let u = env::var("USER").unwrap_or_else(|_| "user".into());
        PathBuf::from(format!("/tmp/dynais-settings-{u}.sock"))
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--version" || a == "-v") {
        println!("dynais-settings v{} (Rust Material 3 GUI)", APP_VERSION);
        return;
    }

    // Single-instance check: if already open, raise existing window and exit immediately
    let sock_path = settings_socket_path();
    if let Ok(mut stream) = UnixStream::connect(&sock_path) {
        let tok = env::var("XDG_ACTIVATION_TOKEN")
            .or_else(|_| env::var("DESKTOP_STARTUP_ID"))
            .unwrap_or_default();
        let line = format!("RAISE:{}\n", tok.trim());
        let _ = stream.write_all(line.as_bytes());
        let _ = stream.flush();
        return;
    }
    let _ = std::fs::remove_file(&sock_path);
    if let Ok(listener) = UnixListener::bind(&sock_path) {
        thread::spawn(move || {
            for conn in listener.incoming().flatten() {
                let mut s = conn;
                let _ = s.set_read_timeout(Some(Duration::from_millis(200)));
                let mut buf = [0u8; 512];
                let n = s.read(&mut buf).unwrap_or(0);
                let msg = String::from_utf8_lossy(&buf[..n]);
                if msg.starts_with("RAISE") || n == 0 {
                    let tok = msg
                        .trim()
                        .strip_prefix("RAISE:")
                        .unwrap_or("")
                        .trim()
                        .as_bytes();
                    unsafe {
                        qt_settings_raise_window(
                            tok.as_ptr() as *const c_char,
                            tok.len(),
                        );
                    }
                }
            }
        });
    }

    // Standard xdg-shell Wayland window with native window decorations (never inherit XCB from daemon)
    env::remove_var("QT_WAYLAND_SHELL_INTEGRATION");
    if env::var_os("WAYLAND_DISPLAY").is_some() {
        env::remove_var("QT_QPA_PLATFORM");
    }

    let settings_app = SettingsApp::new();
    let init_json = settings_app.build_snapshot(true);

    let c_args: Vec<CString> = args
        .iter()
        .filter_map(|a| CString::new(a.as_str()).ok())
        .collect();
    let mut c_argv: Vec<*mut c_char> = c_args.iter().map(|s| s.as_ptr() as *mut c_char).collect();
    let argc = c_argv.len() as c_int;
    let ver_c = CString::new(APP_VERSION).unwrap();

    let boxed = Box::new(settings_app);
    let ctx_ptr = Box::into_raw(boxed) as *mut c_void;

    let code = unsafe {
        qt_run_settings_app(
            argc,
            c_argv.as_mut_ptr(),
            ver_c.as_ptr(),
            ctx_ptr,
            init_json.as_ptr() as *const c_char,
            init_json.len(),
            SETTINGS_ICON_PNG.as_ptr(),
            SETTINGS_ICON_PNG.len(),
        )
    };
    let _ = std::fs::remove_file(&sock_path);
    std::process::exit(code);
}
