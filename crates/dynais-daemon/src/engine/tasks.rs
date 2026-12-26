use super::*;

impl DynaisEngine {
    // --- Task Manager ---
    pub(super) fn set_task_manager_active(self: &Arc<Self>, active: bool) {
        let should_clear = {
            let mut st = self.state.state_guard();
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
                let changed = !st.task_list.is_empty() || !st.gpu_text.is_empty() || st.net_total_text != "—";
                st.tm_pending = false;
                st.task_list = Vec::new();
                st.task_query.clear();
                st.gpu_text.clear();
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

    pub(super) fn poll_task_manager_if_active(self: &Arc<Self>) {
        let active = {
            let st = self.state.state_guard();
            st.tm_active && st.mode == "control_center"
        };
        if active {
            self.poll_task_manager_async();
        }
    }

    pub(super) fn poll_task_manager_async(self: &Arc<Self>) {
        let (sort_key, session, lang, query) = {
            let mut st = self.state.state_guard();
            if !st.tm_active || st.mode != "control_center" {
                return;
            }
            if st.tm_busy {
                st.tm_pending = true;
                return;
            }
            st.tm_busy = true;
            st.tm_pending = false;
            (
                st.task_sort.clone(),
                st.tm_session,
                st.cfg.language.clone(),
                st.task_query.clone(),
            )
        };
        let eng = Arc::clone(self);
        DESKTOP.run(move || {
            let (mut rows, net_str, gpu) = {
                let mut sampler = eng.tm_sampler.state_guard();
                let current = || {
                    let st = eng.state.state_guard();
                    st.tm_active && st.tm_session == session
                };
                if current() {
                    sampler.begin_session(session);
                    let result = sampler.sample(&sort_key, &lang, &query);
                    if !current() {
                        *sampler = TaskManagerSampler::default();
                    }
                    result
                } else {
                    *sampler = TaskManagerSampler::default();
                    (Vec::new(), String::new(), String::new())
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
            let (changed, repoll) = {
                let mut st = eng.state.state_guard();
                st.tm_busy = false;
                let stale = st.task_sort != sort_key || st.task_query != query || st.cfg.language != lang;
                let repoll = st.tm_active
                    && st.mode == "control_center"
                    && st.tm_session == session
                    && (std::mem::take(&mut st.tm_pending) || stale);
                let changed = if !st.tm_active
                    || st.tm_session != session
                    || stale
                    || (st.gpu_text == gpu && st.task_list == rows && st.net_total_text == net_str)
                {
                    false
                } else {
                    st.task_list = rows;
                    st.gpu_text = gpu;
                    st.net_total_text = net_str;
                    true
                };
                (changed, repoll)
            };
            if changed {
                eng.emit_groups(SIG_TASK_LIST, 0);
            }
            if repoll {
                eng.poll_task_manager_async();
            }
        });
    }
}
