use super::*;
pub(super) mod ics;
use dynais_core::calendar::{parse_date, Frequency};

impl DynaisEngine {
    // Runs in the deadline worker, including when no media or panel is open.
    pub(crate) fn calendar_deadline(self: &Arc<Self>, now: i64) -> Option<i64> {
        let mut st = self.state.state_guard();
        let count = st.notif_rules.len();
        st.notif_rules.retain(|_, rule| !rule_expired(rule, now));
        if count != st.notif_rules.len() {
            persist(&st.notif_rules, save_notif_rules);
            drop(st);
            self.emit_groups(SIG_NOTIF_HISTORY, 0);
            st = self.state.state_guard();
        }
        let mut next = st
            .notif_rules
            .values()
            .filter_map(|r| r["until"].as_i64())
            .min();
        let mut fired = Vec::new();
        for ev in &mut st.cal_events {
            let Some((date, when)) = ev.next_reminder(now) else {
                continue;
            };
            let future = if when <= now {
                ev.mark_delivered(&date, now);
                fired.push((
                    ev.id,
                    date,
                    ev.title.clone(),
                    ev.time.clone(),
                    ev.remind_before_min,
                    when,
                ));
                ev.next_reminder(now).map(|(_, t)| t.max(now + 1))
            } else {
                Some(when)
            };
            if let Some(ts) = future {
                next = Some(next.map_or(ts, |x: i64| x.min(ts)));
            }
        }
        if fired.is_empty() {
            return next;
        }
        persist(&st.cal_events, |events| save_cal_events(events));
        let tr = Arc::clone(&st.tr);
        drop(st);
        let eng = Arc::clone(self);
        DESKTOP.run(move || {
            for (id,date,title,time,lead,when) in fired {
                let actual=dynais_core::calendar::event_timestamp_local(&date,&time).unwrap_or(when);
                let body=if actual<=now || actual-when!=i64::from(lead)*60 {
                    format!("{} • {time}",tr["cal_remind_now"])
                } else if lead==60 {
                    format!("{} • {time}",tr["cal_remind_hr_before"])
                } else {
                    format!("{lead} {} • {time}",tr["cal_remind_min_before"])
                };
                eng.present_notification(Notification{
                    dbus_id:0, app_name:"DynaIS".into(),app_icon:"office-calendar".into(),title,body,
                    actions:vec![json!({"key":format!("calendar:{id}:{date}:{now}"),"label":tr["cal_snooze"]})],
                    desktop_entry:"dev.dynais.Overlay".into(), has_default:false
                });
            }
            eng.emit_groups(SIG_CALENDAR,0);
        });
        next
    }

    pub(super) fn snooze_calendar(&self, history: Option<i64>, key: &str) -> bool {
        let mut parts = key.split(':');
        let (Some("calendar"), Some(id), Some(date), Some(issued), None) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            return false;
        };
        let (Ok(id), Ok(issued)) = (id.parse::<i64>(), issued.parse::<i64>()) else {
            return false;
        };
        let mut st = self.state.state_guard();
        let has = |a: &Value| a["key"].as_str() == Some(key);
        let allowed = if let Some(hist_id) = history {
            st.notif_history.iter().any(|h| {
                h["id"] == hist_id && h["actions"].as_array().is_some_and(|a| a.iter().any(has))
            })
        } else {
            st.mode == "notification" && st.notif_dbus_id == 0 && st.notif_actions.iter().any(has)
        };
        let now = unsafe { libc::time(std::ptr::null_mut()) as i64 };
        if !allowed
            || !st
                .cal_events
                .iter_mut()
                .any(|ev| ev.id == id && ev.snooze(date, issued, now))
        {
            return false;
        }
        st.notif_actions.retain(|a| !has(a));
        for h in &mut st.notif_history {
            if let Some(items) = h.get_mut("actions").and_then(Value::as_array_mut) {
                items.retain(|a| !has(a));
            }
        }
        persist(&st.notif_history, |h| save_notif_history(h));
        st.save_calendar();
        drop(st);
        self.emit_groups(SIG_CALENDAR | SIG_NOTIF_HISTORY | SIG_STATE, 0);
        true
    }

    pub(super) fn add_calendar_event(
        &self,
        time: String,
        title: String,
        remind_min: i32,
        repeat: &str,
    ) {
        let Some(repeat) = Frequency::parse(repeat) else {
            return;
        };
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 512 {
            return;
        }
        let mut st = self.state.state_guard();
        let Some(id) = st
            .cal_seq
            .checked_add(1)
            .filter(|id| *id <= i32::MAX as i64)
        else {
            return;
        };
        st.cal_seq = id;
        let time = format_cal_time_input(&time);
        let date = st.cal_selected_date.clone();
        let mut schedule = dynais_core::calendar::Schedule::default();
        schedule.repeat = repeat;
        st.cal_events.push(CalendarEvent {
            id,
            date,
            title: title.to_owned(),
            done: false,
            reminded: false,
            remind_before_min: if time.is_empty() {
                -1
            } else {
                remind_min.clamp(-1, 1440)
            },
            time,
            schedule,
        });
        st.save_calendar();
        drop(st);
        self.emit_groups(SIG_CALENDAR, 0);
    }
}

impl DynaisState {
    pub(super) fn save_calendar(&self) {
        persist(&self.cal_events, |events| save_cal_events(events));
        crate::update_schedule::changed();
    }
    pub(super) fn calendar_rows(&self, query: &str) -> Vec<Value> {
        let query = query.trim().to_lowercase();
        let mut rows = Vec::new();
        let today = today_ymd_string();
        let exact = parse_date(&query).map(|(y, m, d)| format!("{y:04}-{m:02}-{d:02}"));
        for ev in &self.cal_events {
            let date = if query.is_empty() {
                if !ev.occurs(&self.cal_selected_date) {
                    continue;
                }
                self.cal_selected_date.clone()
            } else if let Some(date) = exact.as_ref().filter(|d| ev.occurs(d)) {
                date.clone()
            } else if ev.title.to_lowercase().contains(&query)
                || ev.date.contains(&query)
                || ev.time.contains(&query)
            {
                ev.next_date(&today)
                    .or_else(|| ev.next_date(&ev.date))
                    .unwrap_or_else(|| ev.date.clone())
            } else {
                continue;
            };
            rows.push(json!({"id":ev.id,"title":ev.title,"date":date,"time":ev.time,"done":ev.done_on(&date),
                "remind_before_min":ev.remind_before_min,"repeat":ev.schedule.repeat.key()}));
        }
        rows.sort_by(|a, b| {
            let key = |v: &Value| v["time"] == "";
            a["date"]
                .as_str()
                .cmp(&b["date"].as_str())
                .then_with(|| key(a).cmp(&key(b)))
                .then_with(|| a["time"].as_str().cmp(&b["time"].as_str()))
                .then_with(|| a["id"].as_i64().cmp(&b["id"].as_i64()))
        });
        rows
    }
}
