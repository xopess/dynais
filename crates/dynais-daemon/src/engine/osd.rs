use super::*;

impl DynaisEngine {
    pub fn show_vol_osd(&self, pct: i32, muted: bool, force_even_if_ignoring: bool) {
        let game_cursor_hidden = self.is_fullscreen_cursor_hidden();
        let mut timeout_ms = 0i32;
        let mut use_popup = false;
        let mut mask = SIG_SYSTEM;
        {
            let mut st = self.state.state_guard();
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
                    st.tr
                        .get("silent")
                        .cloned()
                        .unwrap_or_else(|| "Sessiz".into())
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
            let mut st = self.state.state_guard();
            st.bat_pct = p;
            st.bat_charging = charging;
            if !game_cursor_hidden && st.mode != "control_center" && st.cfg.show_osd {
                st.slider_icon = if charging {
                    "charging".into()
                } else {
                    "battery".into()
                };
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
            let mut st = self.state.state_guard();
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
            if !st.ignoring_bri_watch
                && !game_cursor_hidden
                && st.mode != "control_center"
                && st.cfg.show_osd
            {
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
                    let mut st = self.state.state_guard();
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
                    let mut st = self.state.state_guard();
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
                    let mut st = self.state.state_guard();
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
                    let mut st = self.state.state_guard();
                    st.slider_icon = if charging {
                        "charging".into()
                    } else {
                        "battery".into()
                    };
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
                    let mut st = self.state.state_guard();
                    let c1 = if arg1.starts_with('#') && arg1.len() >= 4 {
                        arg1.to_string()
                    } else {
                        st.cfg.active_palette()[1].to_owned()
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
                    let mut st = self.state.state_guard();
                    st.record_notification(HistoryEntry {
                        title: arg1,
                        body: arg2,
                        icon_url: "",
                        dbus_id: 0,
                        actions: &[],
                        desktop_entry: "",
                        app_name: arg1,
                        has_default: false,
                    });
                    let glow = st.cfg.dnd_glow_effect != "none";
                    if glow {
                        st.dnd_glow_color1 = st.cfg.active_palette()[1].to_owned();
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
}
