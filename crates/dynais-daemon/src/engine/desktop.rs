use super::*;

impl DynaisEngine {
    pub fn on_qt_ready(self: &Arc<Self>) {
        arm_qt_timer(TIMER_INIT, 80, true);

        let eng = self.clone();
        thread::spawn(move || {
            if eng.current_desktop.contains("kde") || eng.current_desktop.contains("plasma") {
                if let Some(on) = crate::desktop_actions::read_night_light() {
                    let mut st = eng.state.state_guard();
                    if st.nightlight_generation == 0 {
                        st.nightlight_on = on;
                        drop(st);
                        eng.emit_groups(SIG_SYSTEM, 0);
                    }
                }
            }
            if eng.reload_kwin_watcher() {
                eng.state.state_guard().kwin_cursor_active = true;
            } else {
                eng.start_fullscreen_watcher();
            }
        });
        self.sync_krunner_takeover();
    }

    pub fn sync_krunner_takeover(&self) {
        let de = self.current_desktop.clone();
        if !(de.contains("kde") || de.contains("plasma")) {
            return;
        }
        let takeover = {
            let st = self.state.state_guard();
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
            let st = self.state.state_guard();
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
            let st = self.state.state_guard();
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
}

impl DynaisEngine {
    pub fn reload_config_from_disk(self: &Arc<Self>) {
        self.reload_revision(None);
    }

    pub fn reload_revision(self: &Arc<Self>, revision: Option<&str>) -> bool {
        static RELOAD: Mutex<()> = Mutex::new(());
        let _reload = RELOAD.state_guard();
        let new_cfg = match revision {
            None => load_config(),
            Some(id) => match dynais_core::config::read_config_revision(Some(id)) {
                Some(cfg) => cfg,
                None => return false,
            },
        };
        let mut new_sc = load_shortcuts_raw();
        DynaisState::normalize_shortcuts(&mut new_sc);
        let layout = load_cc_layout_for(&new_cfg);
        let changed = {
            let st = self.state.state_guard();
            st.shortcuts_raw != new_sc
                || (st.shortcuts_ready && st.cfg.language != new_cfg.language)
        };
        let values = changed.then(|| DynaisState::shortcut_values(&new_sc, &new_cfg.language));
        let mut mask = SIG_CONFIG | SIG_SHORTCUTS | SIG_SYSTEM | SIG_BT_LIST | SIG_STATE;
        let (kwin_needs_reload, search_changed, font_changed, hotkeys_changed) = {
            let mut st = self.state.state_guard();
            if st.cfg == new_cfg && st.shortcuts_raw == new_sc && st.cc_layout == layout {
                return true;
            }
            if (
                st.cfg.auto_update,
                &st.cfg.github_repo,
                st.cfg.update_check_interval_hours,
            ) != (
                new_cfg.auto_update,
                &new_cfg.github_repo,
                new_cfg.update_check_interval_hours,
            ) {
                crate::update_schedule::changed();
            }
            let font_changed = st.cfg.clock_font != new_cfg.clock_font;
            let hotkeys_changed = st.cfg.language != new_cfg.language
                || st.cfg.hotkey_search != new_cfg.hotkey_search
                || st.cfg.hotkey_controls != new_cfg.hotkey_controls
                || st.cfg.hotkey_calendar != new_cfg.hotkey_calendar
                || st.cfg.hotkey_tasks != new_cfg.hotkey_tasks
                || st.cfg.hotkey_apps != new_cfg.hotkey_apps
                || st.cfg.hotkey_notifications != new_cfg.hotkey_notifications;
            let prev_sup = st.cfg.desktop_type_search && st.cfg.suppress_de_search;
            let next_sup = new_cfg.desktop_type_search && new_cfg.suppress_de_search;
            let was_fs_hidden = st.is_effectively_fs_hidden();
            let changed_style = new_cfg.island_style != st.cfg.island_style;
            if changed_style {
                st.cc_edit_snapshot = None;
                st.cc_edit_active = false;
            }
            if !st.cc_edit_active && st.cc_edit_snapshot.is_none() {
                st.cc_layout = layout;
            }
            if palette::is_query(st.search_query.trim())
                && (st.cfg.slash_commands != new_cfg.slash_commands
                    || st.cfg.confirm_power_commands != new_cfg.confirm_power_commands)
            {
                st.clear_search_results();
                mask |= SIG_SEARCH;
            }
            if st.cfg.language != new_cfg.language {
                st.clear_search_results();
                mask |= SIG_SEARCH;
                st.tr = translations::for_daemon(&new_cfg.language);
                mask |= SIG_LANGUAGE | SIG_CALENDAR;
            }
            let delay_changed = st.cfg.fullscreen_peek_ms != new_cfg.fullscreen_peek_ms;
            st.cfg = new_cfg;
            let fs_hidden = st.is_effectively_fs_hidden();
            if fs_hidden != was_fs_hidden {
                st.cursor_peek = false;
                if !st.compositor_cursor_active() {
                    st.cursor_zone_since = None;
                }
                st.update_fullscreen_cursor_timer();
            } else if delay_changed && st.cursor_zone_since.is_some() && !st.cursor_peek {
                st.update_fullscreen_cursor_timer();
            }
            if let Some(values) = values {
                st.shortcuts_raw = new_sc;
                st.shortcuts_val = values;
                st.shortcuts_ready = true;
            }
            if st.mode == "idle" || st.mode == "hidden" {
                let target = st.resting_mode();
                if st.mode != target {
                    st.mode = target;
                    mask |= SIG_STATE;
                }
            }
            (
                st.kwin_cursor_active && prev_sup != next_sup,
                prev_sup != next_sup,
                font_changed,
                hotkeys_changed,
            )
        };
        if kwin_needs_reload {
            let eng = self.clone();
            DESKTOP.run(move || {
                eng.reload_kwin_watcher();
            });
        }
        if search_changed {
            self.sync_krunner_takeover();
        }
        if font_changed {
            self.refresh_clock_font_async();
        }
        if hotkeys_changed {
            self.sync_global_hotkeys();
        }
        self.emit_groups(mask, 0);
        true
    }

    fn qt_shortcut_to_gtk(sc: &str) -> Option<String> {
        let trimmed = sc.trim();
        if trimmed.is_empty() {
            return None;
        }
        let mut mods = String::new();
        let mut key = String::new();
        for part in trimmed
            .split('+')
            .map(|p| p.trim())
            .filter(|p| !p.is_empty())
        {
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
                        key = format!(
                            "{}{}",
                            f.to_ascii_uppercase(),
                            c.as_str().to_ascii_lowercase()
                        );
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
            .args([
                "get",
                "org.gnome.settings-daemon.plugins.media-keys",
                "custom-keybindings",
            ])
            .output()
        {
            let raw = String::from_utf8_lossy(&out.stdout);
            for seg in raw.split('\'') {
                if seg.starts_with('/') && !seg.contains("/dynais-") {
                    preserved.push(seg.to_string());
                }
            }
        }

        let base_prefix =
            "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/dynais-";
        let mut active_paths: Vec<String> = preserved;
        for (id, label, shortcut, ctl_args) in items {
            let binding = match Self::qt_shortcut_to_gtk(shortcut) {
                Some(b) => b,
                None => continue,
            };
            let path = format!("{base_prefix}{id}/");
            let schema_path =
                format!("org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:{path}");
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
            let st = self.state.state_guard();
            let tr_or = |k: &str, def: &str| st.tr.get(k).cloned().unwrap_or_else(|| def.into());
            let items = vec![
                (
                    "open_search",
                    tr_or("hk_search", "Arama Kısmını Aç"),
                    st.cfg.hotkey_search.clone(),
                    "search",
                ),
                (
                    "open_controls",
                    tr_or("hk_controls", "Kontrol Merkezi"),
                    st.cfg.hotkey_controls.clone(),
                    "open controls",
                ),
                (
                    "open_calendar",
                    tr_or("hk_calendar", "Takvim & Planlar"),
                    st.cfg.hotkey_calendar.clone(),
                    "open calendar",
                ),
                (
                    "open_tasks",
                    tr_or("hk_tasks", "Görev Yöneticisi"),
                    st.cfg.hotkey_tasks.clone(),
                    "open tasks",
                ),
                (
                    "open_apps",
                    tr_or("hk_apps", "Uygulamalar & Ek Kontroller"),
                    st.cfg.hotkey_apps.clone(),
                    "open apps",
                ),
                (
                    "open_notifications",
                    tr_or("hk_notifications", "Bildirimler"),
                    st.cfg.hotkey_notifications.clone(),
                    "open notifications",
                ),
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
}

impl DynaisEngine {
    pub fn refresh_clock_font_async(self: &Arc<Self>) {
        let fid = self.state.state_guard().cfg.clock_font.trim().to_string();
        if fid.is_empty() || fid == "original" {
            let changed = {
                let mut st = self.state.state_guard();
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
                let mut st = self.state.state_guard();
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
                let mut st = eng.state.state_guard();
                st.clock_font_url = u;
                st.clock_font_family = f;
            }
            eng.emit_groups(SIG_CONFIG, 0);
        });
    }
}
