//! Only transitions cross the bridge. Display time is derived from the same
//! Linux boot clock on the GUI side, never incremented by counting frames.
use super::*;
mod sound;
mod store;
const MINUTE: u64 = 60_000;
pub(super) const KEYS: [&str; 3] = ["live_timer", "live_pomo", "live_watch"];

#[derive(Clone, Default, Serialize, Deserialize)]
struct Counter {
    start: Option<u64>,
    elapsed: u64,
    duration: u64,
    finished: bool,
}
impl Counter {
    fn elapsed_at(&self, now: u64) -> u64 {
        self.elapsed + self.start.map_or(0, |t| now.saturating_sub(t))
    }
    fn deadline(&self) -> Option<u64> {
        self.start
            .filter(|_| self.duration > 0)
            .map(|t| t + self.duration.saturating_sub(self.elapsed))
    }
    fn active(&self) -> bool {
        self.start.is_some() || self.elapsed > 0 && !self.finished
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Timing {
    selected: usize,
    counters: [Counter; 3],
    laps: Vec<(u64, u64, u64)>,
    round: u32,
    #[serde(skip)]
    wav: bool,
    #[serde(skip)]
    wav_error: bool,
    rest: bool,
    #[serde(skip_deserializing)]
    revision: u64,
}
impl Default for Timing {
    fn default() -> Self {
        Self {
            selected: 0,
            counters: [
                Counter {
                    duration: 5 * MINUTE,
                    ..Default::default()
                },
                Counter {
                    duration: 25 * MINUTE,
                    ..Default::default()
                },
                Counter::default(),
            ],
            laps: vec![],
            round: 0,
            wav: false,
            wav_error: false,
            rest: false,
            revision: 0,
        }
    }
}
impl Timing {
    pub(super) fn keys(&self) -> impl Iterator<Item = &'static str> + '_ {
        KEYS.into_iter()
            .zip(&self.counters)
            .filter_map(|(key, c)| c.active().then_some(key))
    }
    fn expire(&mut self, now: u64) -> Vec<usize> {
        let mut done = Vec::new();
        for i in 0..2 {
            let c = &mut self.counters[i];
            if c.deadline().is_some_and(|t| now >= t) {
                c.start = None;
                c.finished = true;
                c.elapsed = c.duration;
                if i == 1 {
                    self.rest = !self.rest;
                    if self.rest {
                        self.round = self.round.saturating_add(1);
                    }
                    c.duration = if !self.rest {
                        25
                    } else if self.round.is_multiple_of(4) {
                        15
                    } else {
                        5
                    } * MINUTE;
                    c.elapsed = 0;
                }
                done.push(i);
            }
        }
        done
    }
    fn action(&mut self, action: &str, value: i32, now: u64) -> Option<&'static str> {
        let i = self.selected;
        let c = &mut self.counters[i];
        match action {
            "countdown" if (1..=86400).contains(&value) => {
                self.selected = 0;
                self.counters[0] = Counter {
                    start: Some(now),
                    duration: value as u64 * 1000,
                    ..Default::default()
                };
                return Some(KEYS[0]);
            }
            "startTab" if (1..=2).contains(&value) => {
                self.selected = value as usize;
                let c = &mut self.counters[self.selected];
                c.start.get_or_insert(now);
                c.finished = false;
                return Some(KEYS[self.selected]);
            }
            "tab" if (0..3).contains(&value) => self.selected = value as usize,
            "toggle" => {
                if c.start.is_some() {
                    c.elapsed = c.elapsed_at(now);
                    c.start = None;
                } else {
                    if c.finished {
                        c.elapsed = 0;
                    }
                    c.start = Some(now);
                    c.finished = false;
                    return Some(KEYS[i]);
                }
            }
            "reset" => {
                match i {
                    1 => {
                        self.rest = false;
                        self.round = 0;
                        c.duration = 25 * MINUTE;
                    }
                    2 => self.laps.clear(),
                    _ => {}
                }
                *c = Counter {
                    duration: c.duration,
                    ..Default::default()
                };
            }
            "duration" if i == 0 && c.start.is_none() && (1..=86400).contains(&value) => {
                *c = Counter {
                    duration: value as u64 * 1000,
                    ..Default::default()
                };
            }
            "lap" if i == 2 && c.start.is_some() => {
                let total = c.elapsed_at(now);
                let (seq, prev, _) = self.laps.last().copied().unwrap_or_default();
                if total > prev {
                    if self.laps.len() == 100 {
                        self.laps.remove(0);
                    }
                    self.laps.push((seq + 1, total, total - prev));
                }
            }
            _ => {}
        }
        None
    }
    pub(super) fn view(&self) -> Value {
        let mut result = json!(self);
        result["wav"] = json!(self.wav);
        result["wavError"] = json!(self.wav_error);
        result["deadline"] = json!(self
            .counters
            .iter()
            .filter_map(Counter::deadline)
            .min()
            .unwrap_or(0));
        result
    }
}
impl DynaisState {
    pub(super) fn front_timer(&self) -> bool {
        KEYS.contains(&self.primary_task_key.as_str())
    }
    pub(super) fn has_activity(&self) -> bool {
        !self.progress_tasks.is_empty() || self.timing.keys().next().is_some()
    }
}
fn boot_ms() -> u64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: writable timespec, same clock used by the Qt deadline fd.
    unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut ts) };
    ts.tv_sec as u64 * 1000 + ts.tv_nsec as u64 / 1_000_000
}

impl DynaisEngine {
    pub(super) fn timer_action(self: &Arc<Self>, action: &str, value: i32) {
        let now = boot_ms();
        let (done, sound) = {
            let mut st = self.state.state_guard();
            let done = st.timing.expire(now);
            let was_timer = st.front_timer();
            match action {
                "sound" | "cs" => {
                    if action == "sound" {
                        st.cfg.timer_sound = value == 1;
                    } else {
                        st.cfg.timer_centiseconds = value == 1;
                    }
                    persist(&st.cfg, |cfg| {
                        let _ = save_config(cfg);
                    });
                }
                "open"
                    if was_timer
                        && done.is_empty()
                        && matches!(st.mode.as_str(), "media_compact" | "media_expanded") =>
                {
                    let idx = KEYS
                        .iter()
                        .position(|k| *k == st.primary_task_key)
                        .unwrap_or(0);
                    st.timing.selected = idx;
                    drop(st);
                    self.open_cc_tab("apps");
                    self.handle_slot("openSubMenu", &[json!("timer")]);
                    self.emit_groups(SIG_TIMING, 0);
                    return;
                }
                _ => {
                    if let Some(key) = st.timing.action(action, value, now) {
                        st.primary_task_key = key.into();
                        st.expanded_show_clock = false;
                    }
                }
            }
            st.timing.revision = st.timing.revision.wrapping_add(1);
            if !done.is_empty() || matches!(action, "countdown" | "startTab" | "toggle" | "reset" | "duration" | "lap") {
                store::queue(&st.timing, now);
            }
            if matches!(st.mode.as_str(), "idle" | "hidden" | "media_compact")
                || (was_timer
                    && st.mode == "media_expanded"
                    && !st.timing.keys().any(|k| k == st.primary_task_key))
            {
                st.mode = st.resting_mode();
            }
            st.update_secondary_bubble_info();
            let sound = st.cfg.timer_sound && !st.dnd_on;
            let titles = done
                .into_iter()
                .map(|i| st.tr.get(KEYS[i]).cloned().unwrap_or_default())
                .collect::<Vec<_>>();
            ((titles, st.tr.get("live_done").cloned().unwrap_or_default()), sound)
        };
        self.emit_groups(
            SIG_TIMING
                | SIG_MEDIA
                | SIG_STATE
                | if matches!(action, "cs" | "sound") {
                    SIG_CONFIG
                } else {
                    0
                },
            0,
        );
        if !done.0.is_empty() {
            let eng = Arc::clone(self);
            DESKTOP.run(move || {
                eng.handle_external_notification(Notification {
                    dbus_id: 0,
                    app_name: "DynaIS".into(),
                    app_icon: "alarm-symbolic".into(),
                    title: done.0.join(" · "),
                    body: done.1,
                    actions: vec![],
                    desktop_entry: "dev.dynais.Overlay".into(),
                    has_default: false,
                });
                // A stalled audio service must not delay notifications or block shutdown.
                static PLAYING: std::sync::atomic::AtomicBool =
                    std::sync::atomic::AtomicBool::new(false);
                use std::sync::atomic::Ordering::Relaxed;
                if sound && !PLAYING.swap(true, Relaxed) {
                    let player = std::thread::Builder::new()
                        .name("timer-chime".into())
                        .spawn(|| {
                            sound::play();
                            PLAYING.store(false, Relaxed);
                        });
                    if player.is_err() {
                        PLAYING.store(false, Relaxed);
                    }
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn simultaneous_expiry_keeps_the_stopwatch_and_rejects_invalid_inputs() {
        let mut t = Timing::default();
        for invalid in [-1, 0, 86401] {
            t.action("duration", invalid, 0);
            assert_eq!(t.counters[0].duration, 5 * MINUTE);
        }
        t.action("duration", 1500, 0);
        for tab in 0..3 {
            t.action("tab", tab, 100);
            t.action("toggle", 0, 100);
        }
        assert_eq!(t.view()["deadline"], 100 + 25 * MINUTE);
        assert_eq!(t.expire(100 + 25 * MINUTE), [0, 1]);
        assert!(t.expire(100 + 25 * MINUTE).is_empty());
        assert_eq!(t.view()["deadline"], 0);
        assert_eq!(t.keys().collect::<Vec<_>>(), ["live_watch"]);
    }
    #[test]
    fn timer_tile_can_move_hide_and_cancel_without_starting_a_counter() {
        let eng = DynaisEngine::new();
        let layout = CcLayout::default();
        eng.state.state_guard().cc_layout = layout.clone();
        let i = layout
            .apps_tiles
            .iter()
            .position(|id| id == "timer")
            .unwrap();
        eng.handle_slot("beginCcEdit", &[]);
        eng.handle_slot("moveCcTile", &[json!("apps"), json!(i), json!(-1)]);
        eng.handle_slot("toggleCcTileVisibility", &[json!("timer")]);
        {
            let st = eng.state.state_guard();
            assert_eq!(st.cc_layout.apps_tiles[i - 1], "timer");
            assert!(st.cc_layout.hidden_tiles.iter().any(|id| id == "timer"));
            assert!(st.timing.keys().next().is_none());
        }
        eng.handle_slot("cancelCcEdit", &[]);
        assert_eq!(eng.state.state_guard().cc_layout, layout);
    }

    #[test]
    fn timers_share_the_queue_with_transfers_and_the_clock() {
        let eng = DynaisEngine::new();
        eng.set_progress(vec![crate::progress::Task {
            key: "copy".into(),
            kind: "transfer".into(),
            ..Default::default()
        }]);
        eng.timer_action("toggle", 0);
        eng.timer_action("tab", 2);
        eng.timer_action("toggle", 0);
        for key in ["clock", "live_timer", "copy", "live_watch"] {
            eng.select_task(key);
            let st = eng.state.state_guard();
            assert_eq!(st.primary_task_key, key);
            assert_eq!(st.task_queue.len(), 4);
        }
        eng.timer_action("reset", 0);
        eng.set_progress(vec![]);
        eng.select_task("live_timer");
        assert!(eng.state.state_guard().front_timer());
        eng.timer_action("tab", 0);
        eng.timer_action("reset", 0);
        assert!(!eng.state.state_guard().has_activity());
    }
    #[test]
    fn pause_resume_and_stale_wake() {
        let mut t = Timing::default();
        t.action("duration", 5, 0);
        t.action("toggle", 0, 100);
        t.action("toggle", 0, 2100);
        assert_eq!(t.counters[0].deadline(), None);
        t.action("toggle", 0, 5000);
        assert!(t.expire(5100).is_empty());
        assert_eq!(t.counters[0].deadline(), Some(8000));
        assert_eq!(t.expire(80_000), [0]);
        assert!(t.expire(80_001).is_empty());
        t.action("toggle", 0, 90_000);
        t.action("reset", 0, 90_001);
        assert!(t.expire(100_000).is_empty());
    }
    #[test]
    fn slash_countdown_is_atomic_and_stopwatch_start_is_idempotent() {
        let mut t = Timing::default();
        assert_eq!(t.action("startTab", 2, 100), Some("live_watch"));
        assert_eq!(t.action("startTab", 2, 500), Some("live_watch"));
        assert_eq!(t.counters[2].elapsed_at(600), 500);
        assert_eq!(t.action("countdown", 60, 900), Some("live_timer"));
        assert_eq!(t.counters[0].deadline(), Some(60900));
        assert_eq!(t.action("countdown", 4, 1000), Some("live_timer"));
        assert_eq!(t.counters[0].deadline(), Some(5000));
        assert_eq!(t.expire(5000), [0]);
        assert_eq!(t.counters[2].elapsed_at(5000), 4900);
    }

    #[test]
    fn lap_bound_and_breaks() {
        let mut t = Timing::default();
        t.action("tab", 2, 0);
        t.action("toggle", 0, 10);
        t.action("lap", 0, 84690);
        assert_eq!(t.laps[0], (1, 84680, 84680));
        for i in 0..120 {
            t.action("lap", 0, 85000 + i);
        }
        assert_eq!(t.laps.len(), 100);
        assert_eq!(t.laps[99], (121, 85109, 1));
        t.action("tab", 1, 0);
        for round in 1..=4 {
            t.action("toggle", 0, 0);
            assert_eq!(t.expire(25 * MINUTE), [1]);
            assert_eq!(
                t.counters[1].duration,
                if round == 4 { 15 * MINUTE } else { 5 * MINUTE }
            );
            t.action("toggle", 0, 25 * MINUTE);
            assert_eq!(t.expire(40 * MINUTE), [1]);
        }
        assert_eq!(t.keys().collect::<Vec<_>>(), ["live_watch"]);
    }
}
