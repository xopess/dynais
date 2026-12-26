use super::*;
mod rates;

fn copy_result(value: &str, sub: &str) -> Value {
    json!({"name":format!("= {value}"),"sub":sub,"iconUrl":"","sysIcon":"search",
        "cmd":format!("__copy__:{value}"),"actions":[]})
}

fn zone_time(query: &str, epoch: i64) -> Option<String> {
    if query.len() > 80 {
        return None;
    }
    let lower = query.to_ascii_lowercase();
    if !matches!(lower.as_str(), "utc" | "gmt")
        && !lower.ends_with(" time")
        && !lower.ends_with(" saat")
    {
        return None;
    }
    let query = CString::new(query).ok()?;
    let mut out = [0u8; 128];
    // SAFETY: input is NUL terminated. The synchronous bridge writes at most cap bytes.
    let n = unsafe { qt_zone_time(query.as_ptr(), epoch, out.as_mut_ptr().cast(), out.len()) };
    let time = std::str::from_utf8(out.get(..n)?).ok()?;
    (n > 0).then(|| time.to_owned())
}

#[test]
fn zones_are_offline_and_respect_dst() {
    assert_eq!(zone_time("utc", 0).unwrap(), "1970-01-01 00:00 UTC");
    assert!(zone_time("../etc/passwd time", 0).is_none());
    if std::path::Path::new("/usr/share/zoneinfo/Asia/Tokyo").exists() {
        assert_eq!(
            zone_time("tokyo time", 64800).unwrap(),
            "1970-01-02 03:00 Asia/Tokyo"
        );
        assert!(zone_time("Europe/Berlin time", 1711846800)
            .unwrap()
            .contains("03:00"));
    }
}

impl DynaisEngine {
    pub(super) fn set_desktop_focused(&self, focused: bool) {
        let (changed, should_close_search) = {
            let mut st = self.state.state_guard();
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

    pub(super) fn on_desktop_search_typed(self: &Arc<Self>, term: &str) {
        let enabled = self.state.state_guard().cfg.desktop_type_search;
        if !enabled {
            return;
        }
        if term.is_empty() {
            self.state.state_guard().external_search = true;
            self.open_search_popup("");
            return;
        }
        stop_qt_timer(TIMER_COLLAPSE);
        stop_qt_timer(TIMER_CC_LEAVE);
        let next_q = {
            let mut st = self.state.state_guard();
            st.collapse_timer_running = false;
            if st.mode == "control_center" || st.mode == "hidden" {
                st.cc_sub_menu.clear();
                st.wifi_password_ssid.clear();
                st.mode = st.resting_mode();
            }
            st.external_search = true;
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

    pub fn open_search_popup(self: &Arc<Self>, initial_query: &str) {
        if !initial_query.is_empty() {
            self.state.state_guard().external_search = true;
        }
        stop_qt_timer(TIMER_COLLAPSE);
        stop_qt_timer(TIMER_CC_LEAVE);
        self.suppress_builtin_de_search();
        let toggle_off = {
            let st = self.state.state_guard();
            initial_query.is_empty() && st.search_forced && st.mode != "control_center"
        };
        if toggle_off {
            self.clear_search();
            return;
        }
        {
            let mut st = self.state.state_guard();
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
}

impl DynaisEngine {
    // --- Search ---
    pub(super) fn update_search_query(self: &Arc<Self>, query: Option<&str>) {
        let mut st = self.state.state_guard();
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
        st.search_generation = st.search_generation.wrapping_add(1);
        st.search_query = q.to_string();
        let q_clean = q.trim().to_string();

        if q_clean.is_empty() {
            st.search_results.clear();
            let patch = st.build_patch(mask);
            drop(st);
            push_patch_to_qt(mask, 0, &patch);
            return;
        }

        let conversion = dynais_core::convert::convert(&q_clean);

        if conversion.is_none() && st.cfg.exchange_rates && !st.external_search {
            if let Some(query)=rates::Query::parse(&q_clean){
                st.search_results=vec![query.preview(&st)];
                let patch=st.build_patch(mask);
                drop(st);
                push_patch_to_qt(mask,0,&patch);
                return;
            }
        }

        if palette::is_query(&q_clean) {
            st.search_results = palette::results(&st);
            let patch = st.build_patch(mask);
            drop(st);
            push_patch_to_qt(mask, 0, &patch);
            return;
        }

        let mut results: Vec<Value> = Vec::new();
        if let Some(value) = &conversion {
            results.push(copy_result(value, &st.tr.get("calc_sub").cloned().unwrap_or_default()));
        }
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

        // Publish input and calculator answers immediately. Old commands must
        // no longer be executable while the desktop lookup is in flight.
        st.search_results = results.clone();
        let generation = st.search_generation;
        let external = st.external_search;
        let tr = st.tr.clone();
        let lang = st.cfg.language.clone();
        let patch = st.build_patch(mask);
        drop(st);
        push_patch_to_qt(mask, 0, &patch);
        let eng = self.clone();
        let query = q.to_owned();
        SEARCH.run(move || {
            let current = |st: &DynaisState| {
                st.search_generation == generation
                    && st.search_query == query
                    && st.external_search == external
                    && st.cfg.language == lang
            };
            if !current(&eng.state.state_guard()) {
                return;
            }
            let zone = zone_time(
                &q_clean,
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs() as i64,
            );
            if let Some(value) = &zone {
                results.insert(0, copy_result(value, &tr["calc_sub"]));
            }
            // A complete conversion has no need for desktop enumeration,
            // icon discovery or a command / web fallback.
            if zone.is_some() || conversion.is_some() {
                let mut st = eng.state.state_guard();
                if !current(&st) {
                    return;
                }
                st.search_results = results;
                let patch = json!({"searchGeneration":generation, "searchResults":st.search_results});
                drop(st);
                push_patch_to_qt(SIG_SEARCH, 0, &patch);
                return;
            }
            let apps = shared_desktop_apps(&lang);
            let q_low = q_clean.to_lowercase();
            let word = format!(" {q_low}");
            let mut scored: Vec<(i32, &DesktopApp)> = Vec::new();
            for app in apps.iter() {
                let n_low = &app.name_low;
                let score = if n_low == &q_low {
                    120
                } else if n_low.starts_with(&q_low) {
                    100
                } else if n_low.contains(&word) {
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

            if !external && results.len() < 5 {
                let explicit_cmd = q_clean
                    .strip_prefix('>')
                    .or_else(|| q_clean.strip_prefix('$'))
                    .map(|s| s.trim());
                let run_cand = explicit_cmd.unwrap_or(&q_clean);
                let executable = dynais_core::desktop::executable_path(run_cand);
                let first_tok = executable.as_deref().unwrap_or("");
                let is_path_exec = first_tok.starts_with('/')
                    || first_tok.starts_with("./")
                    || first_tok.starts_with("~/");
                let is_valid_cmd = explicit_cmd.is_some()
                    || is_path_exec
                    || (!first_tok.is_empty() && which_bin(first_tok).is_some())
                    || is_interactive_cli_cmd(run_cand);

                if is_valid_cmd && !run_cand.is_empty() {
                    let run_lbl = tr
                        .get("run_cmd")
                        .cloned()
                        .unwrap_or_else(|| "Komut Çalıştır".into());
                    let run_sub = tr
                        .get("run_cmd_sub")
                        .cloned()
                        .unwrap_or_else(|| "Terminal / Sistem Komutu".into());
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
                    let web_lbl = tr
                        .get("web_search")
                        .cloned()
                        .unwrap_or_else(|| "Web'de Ara".into());
                    let web_sub = tr
                        .get("web_search_sub")
                        .cloned()
                        .unwrap_or_else(|| "Varsayılan Tarayıcıda Aç".into());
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
            let mut st = eng.state.state_guard();
            if !current(&st) {
                return;
            }
            st.search_results = results;
            let patch = json!({"searchGeneration":generation, "searchResults":st.search_results});
            drop(st);
            push_patch_to_qt(SIG_SEARCH, 0, &patch);
        });
    }

    pub(super) fn clear_search(&self) {
        let changed = {
            let mut st = self.state.state_guard();
            if !st.search_query.is_empty() || !st.search_results.is_empty() || st.search_forced {
                st.clear_search_results();
                st.search_forced = false;
                st.external_search = false;
                true
            } else {
                false
            }
        };
        if changed {
            self.emit_groups(SIG_SEARCH | SIG_STATE, 0);
        }
    }

    pub(super) fn execute_search_result(self: &Arc<Self>, cmd: &str) {
        if cmd.starts_with("__slash__:") {
            self.execute_palette(cmd);
            return;
        }
        {
            let st = self.state.state_guard();
            if palette::is_query(st.search_query.trim())
                || (st.external_search && cmd.starts_with("__run__:"))
                || !st.search_results.iter().any(|r| {
                    r["cmd"].as_str() == Some(cmd)
                        || r["actions"]
                            .as_array()
                            .is_some_and(|a| a.iter().any(|x| x["cmd"].as_str() == Some(cmd)))
                })
            {
                return;
            }
        }
        if cmd=="__exchange__" {
            self.request_rate();
            return;
        }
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
}

impl DynaisState {
    pub(super) fn clear_search_results(&mut self) {
        self.search_generation = self.search_generation.wrapping_add(1);
        self.search_query.clear();
        self.search_results.clear();
    }

    pub(super) fn rebuild_shortcuts_val(&mut self) {
        // Purely reorder/hide existing records during interactive edits.
        self.shortcuts_val = self.shortcuts_raw.iter().map(|entry| {
            let existing = self.shortcuts_val.iter().find(|v| {
                v["cmd"] == entry.cmd && v["name"] == entry.name && v["icon"] == entry.icon
            });
            let mut value = existing.cloned().unwrap_or_else(|| json!({
                "name": entry.name, "cmd": entry.cmd, "icon": entry.icon, "actions": [], "iconUrl": ""
            }));
            value["hidden"] = json!(entry.hidden);
            value
        }).collect();
    }

    pub(super) fn normalize_shortcuts(entries: &mut [Shortcut]) {
        for s in entries {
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
                    dynais_core::desktop::application_id(&s.cmd)
                        .unwrap_or_else(|| "application-x-executable".to_owned())
                });
            }
        }
    }

    pub(super) fn shortcut_values(entries: &[Shortcut], lang: &str) -> Vec<Value> {
        let mut out = Vec::with_capacity(entries.len());
        for s in entries {
            let icon_url = resolve_icon_to_url(&s.icon, &s.cmd, &s.name);
            let actions = get_app_context_actions(&s.name, &s.cmd, &s.icon, lang);
            out.push(json!({
                "name": s.name,
                "hidden": s.hidden,
                "icon": s.icon,
                "iconUrl": icon_url,
                "cmd": s.cmd,
                "actions": actions,
            }));
        }
        out
    }
}

#[test]
fn pending_search_cannot_restore_dismissed_results() {
    use std::sync::mpsc;
    let eng = DynaisEngine::new();
    let (release, waiting) = mpsc::channel();
    SEARCH.run(move || {
        let _ = waiting.recv();
    });
    eng.update_search_query(Some(">echo test"));
    eng.clear_search();
    let (done, barrier) = mpsc::channel();
    SEARCH.run(move || {
        let _ = done.send(());
    });
    release.send(()).unwrap();
    barrier.recv_timeout(Duration::from_secs(5)).unwrap();
    let st = eng.state.state_guard();
    assert!(st.search_query.is_empty());
    assert!(st.search_results.is_empty());
}
