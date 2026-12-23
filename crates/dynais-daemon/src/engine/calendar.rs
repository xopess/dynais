use super::*;

impl DynaisEngine {
    pub(super) fn check_due_calendar_reminders(&self) {
        let now_epoch = unsafe { libc::time(std::ptr::null_mut()) as i64 };
        let due: Vec<(String, String, i32)> = {
            let mut st = self.state.state_guard();
            let mut fired = Vec::new();
            let mut changed = false;
            for ev in st.cal_events.iter_mut() {
                if is_reminder_due(ev, now_epoch) {
                    ev.reminded = true;
                    changed = true;
                    fired.push((ev.title.clone(), ev.time.clone(), ev.remind_before_min));
                }
            }
            if changed {
                persist(&st.cal_events, |snapshot| save_cal_events(snapshot));
            }
            fired
        };

        if due.is_empty() {
            return;
        }
        let (lbl_now, lbl_min, lbl_hr) = {
            let st = self.state.state_guard();
            (
                st.tr
                    .get("cal_remind_now")
                    .cloned()
                    .unwrap_or_else(|| "Şimdi başlıyor".into()),
                st.tr
                    .get("cal_remind_min_before")
                    .cloned()
                    .unwrap_or_else(|| "dk sonra".into()),
                st.tr
                    .get("cal_remind_hr_before")
                    .cloned()
                    .unwrap_or_else(|| "1 saat sonra".into()),
            )
        };
        for (title, time, lead) in due {
            let body = if lead <= 0 {
                format!("{lbl_now} • {time}")
            } else if lead == 60 {
                format!("{lbl_hr} • {time}")
            } else {
                format!("{lead} {lbl_min} • {time}")
            };
            self.handle_external_notification(Notification {
                dbus_id: 0,
                app_name: "DynaIS".into(),
                app_icon: "office-calendar".into(),
                title,
                body,
                actions: Vec::new(),
                desktop_entry: "dev.dynais.Overlay".into(),
                has_default: false,
            });
        }
        self.emit_groups(SIG_CALENDAR, 0);
    }
}
