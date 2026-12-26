use super::*;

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

pub(super) struct ReplyRoute {
    pub owner: String,
    pub id: String,
    pub action: String,
    pub target: String,
    pub title: String,
    pub body: String,
    pub created: Instant,
    pub history: Option<i64>,
}
pub(super) fn grouped_notifications(history: &[Value], routes: &[ReplyRoute]) -> Value {
    let mut result = Vec::with_capacity(history.len());
    let mut keys = HashSet::new();
    for row in history {
        let key = row["appKey"].as_str().unwrap_or("");
        if !keys.insert(key) {
            continue;
        }
        let start = result.len();
        for mut item in history
            .iter()
            .filter(|x| x["appKey"].as_str().unwrap_or("") == key)
            .cloned()
        {
            if routes
                .iter()
                .any(|r| r.history.is_some() && r.history == item["id"].as_i64())
            {
                item["canReply"] = json!(true);
            }
            result.push(item);
        }
        result[start]["groupSize"] = json!(result.len() - start);
    }
    Value::Array(result)
}

impl DynaisEngine {
    pub fn portal_notification(&self, p: crate::notifications::Portal<'_>) {
        let mut st = self.state.state_guard();
        let previous = st.replies.len();
        st.replies.retain(|r| {
            (r.owner != p.owner || r.id != p.id) && r.created.elapsed() < Duration::from_secs(3600)
        });
        let changed = previous != st.replies.len();
        if let Some([title, body, action, target]) = p.reply {
            if st.replies.len() >= 32 {
                st.replies.remove(0);
            }
            st.replies.push(ReplyRoute {
                owner: p.owner.into(),
                id: p.id.into(),
                title: title.into(),
                body: strip_html_tags(body),
                action: action.into(),
                target: target.into(),
                created: Instant::now(),
                history: None,
            });
        }
        drop(st);
        if changed {
            self.emit_groups(SIG_NOTIF_HISTORY, 0);
        }
    }
    pub(super) fn reply_history(&self, id: i64, text: String) {
        if text.trim().is_empty() || text.len() > 4096 {
            return;
        }
        let mut st = self.state.state_guard();
        let Some(app) = st
            .notif_history
            .iter()
            .find(|x| x["id"] == id)
            .and_then(|x| x["desktopEntry"].as_str())
            .map(str::to_owned)
        else {
            return;
        };
        let Some(index) = st.replies.iter().position(|r| r.history == Some(id)) else {
            return;
        };
        let route = st.replies.remove(index);
        drop(st);
        self.emit_groups(SIG_NOTIF_HISTORY, 0);
        DESKTOP.run(move || {
            if route.created.elapsed() < Duration::from_secs(3600) {
                let args = json!([app, route.owner, route.action, route.target, text]).to_string();
                unsafe {
                    qt_notification_reply(args.as_ptr(), args.len());
                }
            }
        });
    }

    // --- Notifications ---
    pub fn handle_external_notification(&self, mut notification: Notification) {
        // Remote applications do not get to mint calendar actions.
        notification.actions.retain(|a| {
            !a["key"]
                .as_str()
                .is_some_and(|k| k.starts_with("calendar:"))
        });
        self.present_notification(notification);
    }

    pub(super) fn present_notification(&self, notification: Notification) {
        let Notification {
            dbus_id,
            app_name,
            app_icon,
            title,
            body,
            actions,
            desktop_entry,
            has_default,
        } = notification;
        let game_cursor_hidden = self.is_fullscreen_cursor_hidden();
        let mut mask = 0u32;
        let mut timeout_ms = 0i32;
        {
            let st = self.state.state_guard();
            let clean_title = if !title.trim().is_empty() {
                title.trim().to_string()
            } else if !app_name.trim().is_empty() {
                app_name.trim().to_string()
            } else {
                st.tr
                    .get("notif_default")
                    .cloned()
                    .unwrap_or_else(|| "Bildirim".into())
            };
            let rule = st.get_app_notif_rule(&desktop_entry, &app_name, &clean_title);
            if rule == "blocked" {
                return;
            }
            let mut clean_body = strip_html_tags(&body);
            if let Some(href) = body
                .split_once("href=")
                .and_then(|(_, s)| {
                    let quote = s.chars().next().filter(|ch| matches!(ch, '\'' | '"'))?;
                    s[1..].split_once(quote).map(|(v, _)| v)
                })
                .filter(|v| v.starts_with("https://") || v.starts_with("http://"))
            {
                if !clean_body.contains(href) {
                    clean_body.push(' ');
                    clean_body.push_str(&href.replace("&amp;", "&"));
                }
            }
            if clean_body.is_empty()
                && !app_name.trim().is_empty()
                && !app_name.trim().eq_ignore_ascii_case(&clean_title)
            {
                clean_body = app_name.trim().to_string();
            }
            let glow = (!game_cursor_hidden
                && !(st.cfg.game_mode && st.fullscreen_active)
                && st.cfg.dnd_glow_effect != "none"
                && rule != "silent")
                .then(|| st.cfg.active_palette()[1].to_owned());
            drop(st);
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
            let colors = glow.map(|fallback| extract_colors_cached(&clean_icon, &fallback));
            let clean_actions: Vec<Value> = actions.into_iter().take(3).collect();

            let mut st = self.state.state_guard();
            let rule = st.get_app_notif_rule(&desktop_entry, &app_name, &clean_title);
            if rule == "blocked" {
                return;
            }
            // Bind a portal button to a forwarded notification only while both
            // the desktop ID and the portal sender refer to the same live owner.
            let pending = st
                .replies
                .iter()
                .rev()
                .find(|r| {
                    r.history.is_none()
                        && r.created.elapsed() < Duration::from_secs(10)
                        && r.title == title
                        && r.body == strip_html_tags(&body)
                })
                .map(|r| (r.owner.clone(), r.id.clone()));
            if let Some((owner, id)) = pending {
                drop(st);
                let matched = unsafe {
                    qt_notification_owner(
                        desktop_entry.as_ptr(),
                        desktop_entry.len(),
                        owner.as_ptr(),
                        owner.len(),
                    )
                };
                st = self.state.state_guard();
                if st.get_app_notif_rule(&desktop_entry, &app_name, &clean_title) == "blocked" {
                    return;
                }
                let next = st.notif_seq + 1;
                if let Some(route) = st
                    .replies
                    .iter_mut()
                    .find(|r| r.owner == owner && r.id == id && matched)
                {
                    route.history = Some(next);
                }
            }
            st.record_notification(HistoryEntry {
                title: &clean_title,
                body: &clean_body,
                icon_url: &clean_icon,
                dbus_id,
                actions: &clean_actions,
                desktop_entry: &desktop_entry,
                app_name: &app_name,
                has_default,
            });
            mask |= SIG_NOTIF_HISTORY;
            if let Some((c1, c2)) =
                colors.filter(|_| rule != "silent" && st.cfg.dnd_glow_effect != "none")
            {
                st.dnd_glow_color1 = c1;
                st.dnd_glow_color2 = c2;
                mask |= SIG_STATE | SIG_DND_GLOW;
            }

            if !game_cursor_hidden && st.can_show_notification_popup() && rule != "silent" {
                if st.tools.notice() && !st.dnd_on && !st.vol_muted{tools::effect(920.);}
                st.notif_title = clean_title;
                st.notif_body = clean_body;
                st.notif_icon_url = clean_icon;
                st.notif_dbus_id = dbus_id;
                st.notif_received = Instant::now();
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

    pub(super) fn set_app_notif_rule(
        &self,
        app_key: &str,
        app_label: &str,
        icon_url: &str,
        mode: &str,
    ) {
        let k = notif_app_key(app_key, app_label, "");
        if k.is_empty() {
            return;
        }
        {
            let mut st = self.state.state_guard();
            if matches!(mode, "normal" | "" | "unmute") {
                st.notif_rules.remove(&k);
            } else if matches!(mode, "silent" | "blocked" | "hour") {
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
                        "mode": if mode=="hour" {"silent"} else {mode},
                        "until": (mode=="hour").then(|| notification_now()+3600),
                    }),
                );
                if mode == "blocked" {
                    st.notif_history.retain(|n| {
                        let de = n.get("desktopEntry").and_then(|v| v.as_str()).unwrap_or("");
                        let an = n.get("appName").and_then(|v| v.as_str()).unwrap_or("");
                        let ti = n.get("title").and_then(|v| v.as_str()).unwrap_or("");
                        notif_app_key(de, an, ti) != k
                    });
                    persist(&st.notif_history, |snapshot| save_notif_history(snapshot));
                }
            }
            persist(&st.notif_rules, save_notif_rules);
        }
        crate::update_schedule::changed();
        self.emit_groups(SIG_NOTIF_HISTORY, 0);
    }
}

impl DynaisEngine {
    pub(super) fn show_internal_distro_notif(&self, title: &str, body: &str) {
        self.handle_external_notification(Notification {
            dbus_id: 0,
            app_name: "DynaIS".into(),
            app_icon: "system-software-update".into(),
            title: title.to_owned(),
            body: body.to_owned(),
            actions: Vec::new(),
            desktop_entry: "dev.dynais.Overlay".into(),
            has_default: false,
        });
    }

    pub fn open_sudo_update_prompt(self: &Arc<Self>) -> &'static str {
        if !self.state.state_guard().cfg.island_sudo_prompt {
            return "ERR";
        }
        let Some(plan) = crate::distro_update::detect_distro_update_plan() else {
            let (t, b) = {
                let st = self.state.state_guard();
                (
                    st.tr
                        .get("sudo_prompt_title")
                        .cloned()
                        .unwrap_or_else(|| "Sistem Güncellemesi".into()),
                    st.tr
                        .get("distro_upd_fail_title")
                        .cloned()
                        .unwrap_or_else(|| "Güncelleme Başarısız".into()),
                )
            };
            self.show_internal_distro_notif(&t, &b);
            return "ERR";
        };
        self.begin_distro_update_plan(plan);
        "OK"
    }

    fn begin_distro_update_plan(self: &Arc<Self>, plan: crate::distro_update::DistroUpdatePlan) {
        stop_qt_timer(TIMER_COLLAPSE);
        stop_qt_timer(TIMER_CC_LEAVE);

        let already_running = self.state.state_guard().distro_update_running;
        if already_running {
            let (t, b) = {
                let st = self.state.state_guard();
                (
                    st.tr
                        .get("sudo_prompt_title")
                        .cloned()
                        .unwrap_or_else(|| "Sistem Güncellemesi".into()),
                    st.tr
                        .get("distro_upd_running")
                        .cloned()
                        .unwrap_or_else(|| "Sistem güncellemesi zaten sürüyor.".into()),
                )
            };
            self.on_collapse_timeout();
            self.show_internal_distro_notif(&t, &b);
            return;
        }

        if !plan.needs_sudo || crate::distro_update::passwordless_sudo_ready() {
            self.spawn_distro_update_worker(plan, zeroize::Zeroizing::new(String::new()));
            return;
        }

        {
            let mut st = self.state.state_guard();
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
    }

    fn spawn_distro_update_worker(
        self: &Arc<Self>,
        plan: crate::distro_update::DistroUpdatePlan,
        password: zeroize::Zeroizing<String>,
    ) {
        let (started_msg, generation) = {
            let mut st = self.state.state_guard();
            if st.distro_update_running || !st.cfg.island_sudo_prompt {
                return;
            }
            st.distro_update_running = true;
            st.distro_generation = st.distro_generation.wrapping_add(1);
            st.sudo_prompt_busy = false;
            st.sudo_prompt_error.clear();
            st.pending_distro_plan = None;
            (
                st.tr
                    .get("distro_upd_started")
                    .cloned()
                    .unwrap_or_else(|| "Sistem güncellemesi arkaplanda başlatıldı.".into()),
                st.distro_generation,
            )
        };
        self.on_collapse_timeout();
        self.show_internal_distro_notif(&plan.distro_label, &started_msg);

        let eng = Arc::clone(self);
        thread::spawn(move || {
            use crate::{
                distro_update::Outcome,
                progress::{Action, Job},
            };
            let mut job = Job::new("update");
            let res = crate::distro_update::run_background_update(&plan, &password, &mut job);
            drop(password);
            let restart_offer = matches!(res, Ok(Outcome::Completed(true)));
            job.task.rate = None;
            job.task.eta = None;
            job.task.manager = Some(plan.manager.into());
            let (title, body) = {
                let mut st = eng.state.state_guard();
                st.distro_update_running = false;
                match res {
                    Ok(Outcome::Cancelled) => (
                        plan.distro_label.clone(),
                        st.tr
                            .get(if plan.manager == "pacman" {
                                "progress_arch_cancel"
                            } else {
                                "progress_cancelled"
                            })
                            .cloned()
                            .unwrap_or_default(),
                    ),
                    Ok(Outcome::Completed(restart)) => (
                        st.tr
                            .get("distro_upd_done_title")
                            .cloned()
                            .unwrap_or_else(|| "Sistem Güncellendi".into()),
                        st.tr
                            .get(if restart {
                                "update_restart"
                            } else {
                                "distro_upd_done_body"
                            })
                            .cloned()
                            .unwrap_or_else(|| "Paketler güncellendi.".into()),
                    ),
                    Err(ref err) => (
                        st.tr
                            .get("distro_upd_fail_title")
                            .cloned()
                            .unwrap_or_else(|| "Güncelleme Başarısız".into()),
                        err.clone(),
                    ),
                }
            };
            eng.emit_groups(SIG_STATE, 0);
            if restart_offer {
                job.task.percent = Some(100.);
                job.stage("completed", "restart");
                {
                    let mut st = eng.state.state_guard();
                    st.primary_task_key = job.task.key.clone();
                    st.expanded_show_clock = false;
                    st.mode = "media_expanded".into();
                    st.collapse_timer_running = false;
                    st.update_secondary_bubble_info();
                }
                stop_qt_timer(TIMER_COLLAPSE);
                eng.emit_groups(SIG_STATE | SIG_MEDIA, 0);
                if job.wait(Duration::from_secs(60)) == Some(Action::Restart) {
                    job.stage("completed", "confirm");
                    if job.wait(Duration::from_secs(12)) == Some(Action::Confirm) {
                        let st = eng.state.state_guard();
                        if st.distro_generation == generation && !st.distro_update_running {
                            drop(st);
                            eng.power_action("reboot");
                        }
                    }
                }
                job.finish("ended");
            } else {
                eng.show_internal_distro_notif(&title, &body);
                job.finish(match res {
                    Ok(Outcome::Completed(_)) => "completed",
                    Ok(Outcome::Cancelled) => "cancelled",
                    Err(_) => "failed",
                });
            }
        });
    }

    pub(super) fn submit_sudo_password(self: &Arc<Self>, password: String) {
        let password = zeroize::Zeroizing::new(password);
        if password.is_empty() {
            return;
        }
        let plan = {
            let mut st = self.state.state_guard();
            if !st.cfg.island_sudo_prompt || st.sudo_prompt_busy || st.mode != "sudo_prompt" {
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
        thread::spawn(
            move || match crate::distro_update::verify_sudo_password(&password) {
                Ok(()) => {
                    eng.spawn_distro_update_worker(plan, password);
                }
                Err(err_key) => {
                    drop(password);
                    {
                        let mut st = eng.state.state_guard();
                        st.sudo_prompt_busy = false;
                        st.sudo_prompt_error = st
                            .tr
                            .get(err_key)
                            .cloned()
                            .unwrap_or_else(|| "Hatalı şifre, tekrar deneyin".into());
                    }
                    eng.emit_groups(SIG_STATE, 0);
                }
            },
        );
    }

    pub(super) fn cancel_sudo_prompt(&self) {
        {
            let mut st = self.state.state_guard();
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

    pub(super) fn invoke_current_notif_action(self: &Arc<Self>, key: &str) {
        if key.starts_with("calendar:") {
            if self.snooze_calendar(None, key) {
                stop_qt_timer(TIMER_COLLAPSE);
                self.on_collapse_timeout();
            }
            return;
        }
        let (id, intercept_plan) = {
            let mut st = self.state.state_guard();
            let allowed = if key == "default" {
                st.notif_has_default
            } else {
                st.notif_actions
                    .iter()
                    .any(|a| a["key"].as_str() == Some(key))
            };
            let action_label = st
                .notif_actions
                .iter()
                .find(|a| a["key"].as_str() == Some(key))
                .and_then(|a| a["label"].as_str())
                .unwrap_or("")
                .to_string();
            let intercept = if st.cfg.island_sudo_prompt
                && st.mode == "notification"
                && crate::distro_update::is_system_update_notification(
                    &st.notif_app_name,
                    &st.notif_desktop_entry,
                    &st.notif_title,
                    &st.notif_body,
                )
                && crate::distro_update::is_update_action(key, &action_label)
            {
                crate::distro_update::detect_distro_update_plan()
            } else {
                None
            };
            let id = if intercept.is_none()
                && st.mode == "notification"
                && allowed
                && st.notif_received.elapsed() < Duration::from_secs(60)
            {
                std::mem::take(&mut st.notif_dbus_id)
            } else {
                0
            };
            (id, intercept)
        };
        if let Some(plan) = intercept_plan {
            self.begin_distro_update_plan(plan);
            return;
        }
        if id != 0 {
            if let Ok(k) = CString::new(key) {
                unsafe {
                    qt_kde_invoke_notif_action(id, k.as_ptr());
                }
            }
        }
        stop_qt_timer(TIMER_COLLAPSE);
        self.on_collapse_timeout();
    }

    pub(super) fn activate_current_notif(self: &Arc<Self>) {
        let click_act = self.state.state_guard().cfg.notif_click_activate;
        if !click_act {
            return;
        }
        self.invoke_current_notif_action("default");
    }

    pub(super) fn invoke_history_notif_action(self: &Arc<Self>, hist_id: i64, key: &str) {
        if key.starts_with("calendar:") {
            self.snooze_calendar(Some(hist_id), key);
            return;
        }
        // Persisted IDs belong to an earlier notification lifetime. No launch authority.
        stop_qt_timer(TIMER_CC_LEAVE);
        self.on_collapse_timeout();
    }

    pub(super) fn activate_history_notif(self: &Arc<Self>, hist_id: i64) {
        if !self.state.state_guard().cfg.notif_click_activate {
            return;
        }
        self.invoke_history_notif_action(hist_id, "default");
    }
}

impl DynaisState {
    fn get_app_notif_rule(&self, desktop_entry: &str, app_name: &str, title: &str) -> String {
        for cand in [desktop_entry, app_name, title] {
            let k = notif_app_key(cand, "", "");
            if !k.is_empty() {
                if let Some(info) = self.notif_rules.get(&k) {
                    if rule_expired(info, notification_now()) {
                        continue;
                    }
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

    pub(super) fn record_notification(&mut self, entry: HistoryEntry<'_>) {
        let HistoryEntry {
            title,
            body,
            icon_url,
            dbus_id,
            actions,
            desktop_entry,
            app_name,
            has_default,
        } = entry;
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
        self.replies.retain(|r| {
            r.history
                .is_none_or(|id| self.notif_history.iter().any(|row| row["id"] == id))
        });
        persist(&self.notif_history, |snapshot| save_notif_history(snapshot));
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

pub(super) fn load_notif_rules() -> BTreeMap<String, Value> {
    let p = config_dir().join("notif_rules.json");
    let Ok(txt) = fs::read_to_string(p) else {
        return BTreeMap::new();
    };
    serde_json::from_str(&txt).unwrap_or_default()
}

pub(super) fn notification_now() -> i64 {
    unsafe { libc::time(std::ptr::null_mut()) as i64 }
}
pub(super) fn rule_expired(rule: &Value, now: i64) -> bool {
    rule["until"].as_i64().is_some_and(|t| t <= now)
}
pub(super) fn save_notif_rules(rules: &BTreeMap<String, Value>) {
    let dir = config_dir();
    let _ = fs::create_dir_all(&dir);
    if let Ok(txt) = serde_json::to_string_pretty(rules) {
        let _ =
            dynais_core::config::replace_config_file(&dir.join("notif_rules.json"), txt.as_bytes());
    }
}

pub(super) fn load_notif_history() -> Vec<Value> {
    let p = config_dir().join("notifications.json");
    let Ok(txt) = fs::read_to_string(p) else {
        return Vec::new();
    };
    let mut v: Vec<Value> = serde_json::from_str(&txt).unwrap_or_default();
    v.truncate(30);
    v
}

pub(super) fn save_notif_history(hist: &[Value]) {
    let dir = config_dir();
    let _ = fs::create_dir_all(&dir);
    let slice = &hist[..hist.len().min(30)];
    if let Ok(txt) = serde_json::to_string_pretty(slice) {
        let _ = dynais_core::config::replace_config_file(
            &dir.join("notifications.json"),
            txt.as_bytes(),
        );
    }
}

#[test]
fn grouping_does_not_modify_action_history_and_expiry_is_exact() {
    let history = vec![
        json!({"id":3,"appKey":"a"}),
        json!({"id":2,"appKey":"b"}),
        json!({"id":1,"appKey":"a"}),
    ];
    let ui = grouped_notifications(&history, &[]);
    assert_eq!(
        (ui[0]["groupSize"].as_i64(), ui[1]["id"].as_i64()),
        (Some(2), Some(1))
    );
    assert_eq!(history[1]["id"], 2);
    let rule = json!({"until":3700});
    assert!(!rule_expired(&rule, 3699));
    assert!(rule_expired(&rule, 3700));
    assert!(!rule_expired(&json!({"mode":"silent"}), 3701));
}
