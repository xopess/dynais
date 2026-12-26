use super::*;

impl DynaisEngine {
    pub fn refresh_displays(self: &Arc<Self>) {
        {
            let mut st = self.state.state_guard();
            if st.display_scanning || st.display_revert_snap.is_some() {
                return;
            }
            st.display_scanning = true;
        }
        self.emit_groups(SIG_DISPLAY_LIST, 0);
        let eng = Arc::clone(self);
        thread::spawn(move || {
            let outs = crate::display::collect_displays_json();
            let profiles = crate::display::profiles::names();
            {
                let mut st = eng.state.state_guard();
                st.monitor_profiles = profiles;
                st.display_outputs = if st.mode == "control_center" || st.display_confirm_sec > 0 {
                    outs
                } else {
                    Vec::new()
                };
                st.display_scanning = false;
            }
            eng.emit_groups(SIG_DISPLAY_LIST, 0);
        });
    }

    pub(super) fn monitor_profile(self: &Arc<Self>, name: String, remove: bool) {
        {
            let mut st = self.state.state_guard();
            if st.display_scanning
                || st.display_revert_snap.is_some()
                || st.mode != "control_center"
            {
                return;
            }
            st.display_scanning = true;
        }
        self.emit_groups(SIG_DISPLAY_LIST, 0);
        let eng = self.clone();
        DESKTOP.run(move || {
            let outputs = crate::display::collect_displays_json();
            let profiles = crate::display::profiles::save(&name, remove, &outputs);
            let mut st = eng.state.state_guard();
            st.display_change_failed = profiles.is_none();
            if let Some(profiles) = profiles {
                st.monitor_profiles = profiles;
            }
            st.display_scanning = false;
            drop(st);
            eng.emit_groups(SIG_DISPLAY_LIST, 0);
        });
    }

    pub(super) fn apply_display_config(
        self: &Arc<Self>,
        backend: &str,
        output_name: &str,
        res_wh: &str,
        hz: f64,
        mode_id: &str,
        rotation: &str,
    ) {
        let previous = {
            let st = self.state.state_guard();
            let Some(out) = st
                .display_outputs
                .iter()
                .find(|o| o["name"] == output_name && o["backend"] == backend)
            else {
                return;
            };
            if out["enabled"] == false {
                return;
            }
            if out["curModeId"] == mode_id && out["curRot"] == rotation {
                return;
            }
            DisplayChange::Mode {
                backend: backend.into(),
                name: output_name.into(),
                resolution: out["curRes"].as_str().unwrap_or_default().into(),
                hz: out["curHzNum"].as_f64().unwrap_or(60.0),
                mode_id: out["curModeId"].as_str().unwrap_or_default().into(),
                rotation: out["curRot"].as_str().unwrap_or("normal").into(),
            }
        };
        let requested = DisplayChange::Mode {
            backend: backend.into(),
            name: output_name.into(),
            resolution: res_wh.into(),
            hz,
            mode_id: mode_id.into(),
            rotation: rotation.into(),
        };
        self.preview_display_change(move || Some((requested, previous)));
    }

    pub(super) fn preview_display_change(
        self: &Arc<Self>,
        plan: impl FnOnce() -> Option<(DisplayChange, DisplayChange)> + Send + 'static,
    ) {
        {
            let mut st = self.state.state_guard();
            if st.display_scanning || st.display_revert_snap.is_some() {
                return;
            }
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
                let mut st = eng.state.state_guard();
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

    pub(super) fn confirm_display_change(&self) {
        stop_qt_timer(TIMER_DISPLAY_REVERT);
        {
            let mut st = self.state.state_guard();
            st.display_confirm_sec = 0;
            st.display_revert_snap = None;
        }
        self.emit_groups(SIG_DISPLAY_LIST, 0);
    }

    pub(super) fn revert_display_change(self: &Arc<Self>) {
        stop_qt_timer(TIMER_DISPLAY_REVERT);
        let snap = {
            let mut st = self.state.state_guard();
            st.display_confirm_sec = 0;
            if st.display_revert_snap.is_some() {
                st.display_scanning = true;
            }
            st.display_revert_snap.take()
        };
        self.emit_groups(SIG_DISPLAY_LIST, 0);
        if let Some(s) = snap {
            self.revert_display_with_snapshot(s);
        }
    }

    pub(super) fn revert_display_with_snapshot(self: &Arc<Self>, snap: DisplayChange) {
        let eng = Arc::clone(self);
        thread::spawn(move || {
            let ok = snap.apply();
            let outs = crate::display::collect_displays_json();
            {
                let mut st = eng.state.state_guard();
                st.display_scanning = false;
                st.display_change_failed = !ok;
                st.display_outputs = outs;
            }
            eng.emit_groups(SIG_DISPLAY_LIST, 0);
        });
    }
}
