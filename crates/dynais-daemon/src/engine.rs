mod command;
use command::Slot;
mod art;
pub(crate) mod work;
use dynais_core::boundary::StateLock;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::env;
use std::ffi::{c_char, CString};
use std::fs;
use std::io::{self, Read};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};
use work::{persist, DESKTOP, SEARCH, WRITES};

use dynais_core::calendar::{
    build_cal_days, build_cal_month_title, build_cal_selected_date_text, build_today_date_str,
    format_cal_time_input, load_cal_events, local_now_parts, now_hm_string,
    save_cal_events, today_ymd_string, weekday_headers, CalendarEvent,
};
use dynais_core::config::{
    bin_dir, cache_dir, config_dir, load_cc_layout_for, load_config, load_shortcuts_raw, runtime_dir,
    update_cc_profile, save_config, CcProfile, translations_to_json, CcLayout, DynaisConfig,
    Shortcut,
};
use dynais_core::desktop::{
    get_app_context_actions, shared_desktop_apps, which_bin, DesktopApp, CMD_ICON_FALLBACKS,
};
use dynais_core::fonts::ensure_clock_font_cached;
mod translations;
use dynais_core::math::{format_math_value, safe_eval_math};
use dynais_core::security::{self, sanitize_cache_filename, Purpose};

use crate::display::DisplayChange;
use crate::ffi::*;
use crate::proc_monitor::{read_sys_metrics, CursorProbe, CursorSample, TaskManagerSampler};

pub const TIMER_COLLAPSE: i32 = 1;
pub const TIMER_CC_LEAVE: i32 = 2;
pub const TIMER_PERIODIC: i32 = 3;
pub const TIMER_FS_CURSOR: i32 = 4;
const FS_CURSOR_POLL_MS: i32 = 80;
#[cfg(test)]
const FS_PEEK_DWELL: Duration = Duration::from_millis(500);
pub const TIMER_TM_DEBOUNCE: i32 = 5;
pub const TIMER_TM_WARMUP: i32 = 6;
pub const TIMER_TM_LIVE: i32 = 7;
pub const TIMER_IGNORE_VOL: i32 = 8;
pub const TIMER_IGNORE_BRI: i32 = 9;
pub const TIMER_IGNORE_POS: i32 = 10;
pub const TIMER_INIT: i32 = 11;
pub const TIMER_MPRIS_QUICK: i32 = 13;
pub const TIMER_OSD_HIDE: i32 = 14;
pub const TIMER_X11_OUTSIDE: i32 = 15;
const TIMER_MEDIA_SLEEP:i32=18;
const TIMER_REAP: i32 = 17;
pub const TIMER_DISPLAY_REVERT: i32 = 16;
mod calendar;
mod controls;
mod desktop;
mod displays;
mod fullscreen;
mod icons;
mod media;
mod network;
mod notifications;
mod osd;
mod process;
mod palette;
mod search;
mod slots;
mod state;
mod tasks;
mod tools;
mod capture;
mod timing;

pub(crate) use controls::get_system_volume;
use controls::*;
use fullscreen::*;
use icons::*;
#[cfg(test)]
pub(crate) use media::MprisPlayer;
use media::*;
pub(crate) use network::valid_mac;
use network::*;
use notifications::*;
pub(crate) use process::timed_output;
use process::*;
use state::*;

pub struct Notification {
    pub dbus_id: u32,
    pub app_name: String,
    pub app_icon: String,
    pub title: String,
    pub body: String,
    pub actions: Vec<Value>,
    pub desktop_entry: String,
    pub has_default: bool,
}

struct HistoryEntry<'a> {
    title: &'a str,
    body: &'a str,
    icon_url: &'a str,
    dbus_id: u32,
    actions: &'a [Value],
    desktop_entry: &'a str,
    app_name: &'a str,
    has_default: bool,
}

pub struct DynaisEngine {
    pub state: Mutex<DynaisState>,
    pub tm_sampler: Mutex<TaskManagerSampler>,
    pub mpris_tx: Mutex<Option<std::sync::mpsc::SyncSender<bool>>>,
    pub current_desktop: String,
}

impl DynaisEngine {
    pub fn handle_timer(self: &Arc<Self>, timer_id: i32) {
        match timer_id {
            TIMER_INIT => {
                self.refresh_clock_font_async();
                let eng = Arc::clone(self);
                DESKTOP.run(move || {
                    eng.sync_global_hotkeys();
                    art::maintain(&art_cache_dir(), None);
                });
                self.emit_groups(SIG_SHORTCUTS | SIG_CONFIG, 0);
                trim_process_heap();
                self.refresh_system_controls();
                self.poll_mpris_async(true);
                trim_process_heap();
            }
            TIMER_COLLAPSE => {
                if self.state.state_guard().collapse_timer_running {
                    self.on_collapse_timeout();
                }
            }
            TIMER_CC_LEAVE => {
                let should_close = {
                    let st = self.state.state_guard();
                    st.wifi_password_ssid.is_empty()
                        && st.search_query.is_empty()
                        && !st.cal_input_active
                        && !st.hotspot_input_active
                        && !st.hotspot_busy
                        && !st.cc_edit_active
                        && !st.display_scanning
                        && st.display_confirm_sec == 0
                };
                if should_close {
                    self.on_collapse_timeout();
                }
            }
            TIMER_MEDIA_SLEEP => self.sleep_due(),
            TIMER_REAP => {
                let mut children = BACKGROUND_CHILDREN.state_guard();
                reap_finished_children(&mut children);
                if children.is_empty() {
                    stop_qt_timer(TIMER_REAP);
                }
            }
            TIMER_PERIODIC => {
                let (mode, tick) = {
                    let mut st = self.state.state_guard();
                    st.poll_tick = (st.poll_tick + 1) % 3600;
                    (st.mode.clone(), st.poll_tick)
                };
                if mode == "media_expanded" || mode == "control_center" {
                    self.poll_mpris_async(true);
                } else if tick % 2 == 0 {
                    self.poll_mpris_async(false);
                }
                self.check_timed_toggles();
                if mode == "control_center" {
                    let eng = self.clone();
                    DESKTOP.run(move || eng.sample_metrics());
                    if tick % 8 == 0 {
                        self.refresh_system_controls();
                    }
                }
            }
            TIMER_X11_OUTSIDE => {
                self.poll_x11_outside_click();
            }
            TIMER_DISPLAY_REVERT => {
                let expired_snap = {
                    let mut st = self.state.state_guard();
                    if st.display_confirm_sec > 1 {
                        st.display_confirm_sec -= 1;
                        None
                    } else {
                        st.display_confirm_sec = 0;
                        if st.display_revert_snap.is_some() {
                            st.display_scanning = true;
                        }
                        st.display_revert_snap.take()
                    }
                };
                if let Some(snap) = expired_snap {
                    stop_qt_timer(TIMER_DISPLAY_REVERT);
                    self.emit_groups(SIG_DISPLAY_LIST, 0);
                    self.revert_display_with_snapshot(snap);
                } else {
                    self.emit_groups(SIG_DISPLAY_LIST, 0);
                }
            }
            TIMER_MPRIS_QUICK => {
                self.poll_mpris_async(true);
            }
            TIMER_OSD_HIDE => {
                let changed = {
                    let mut st = self.state.state_guard();
                    if st.osd_popup_active {
                        st.osd_popup_active = false;
                        true
                    } else {
                        false
                    }
                };
                if changed {
                    self.emit_groups(SIG_STATE, 0);
                }
            }
            TIMER_TM_DEBOUNCE | TIMER_TM_WARMUP | TIMER_TM_LIVE => {
                self.poll_task_manager_if_active();
            }
            TIMER_IGNORE_VOL => {
                self.state.state_guard().ignoring_vol_watch = false;
            }
            TIMER_IGNORE_BRI => {
                self.state.state_guard().ignoring_bri_watch = false;
            }
            TIMER_IGNORE_POS => {
                self.state.state_guard().ignoring_pos_poll = false;
            }
            TIMER_FS_CURSOR => {
                self.poll_fs_cursor();
            }
            _ => {}
        }
    }
    fn open_cc_tab(self: &Arc<Self>, tab_id: &str) {
        let valid_tab = match tab_id {
            "widgets" => "apps",
            "controls" | "calendar" | "tasks" | "apps" | "notifications" => tab_id,
            _ => "controls",
        };
        stop_qt_timer(TIMER_COLLAPSE);
        stop_qt_timer(TIMER_CC_LEAVE);
        let need_x11_poll = {
            let mut st = self.state.state_guard();
            st.collapse_timer_running = false;
            st.search_forced = false;
            st.external_search = false;
            st.clear_search_results();
            st.cc_sub_menu = if tab_id == "widgets" { "widgets".into() } else { String::new() };
            st.wifi_password_ssid.clear();
            st.mode = "control_center".to_string();
            st.update_secondary_bubble_info();
            st.cc_opened_ts = Instant::now();
            st.prev_outside_btn_mask = 0x700;
            st.requested_cc_tab = valid_tab.to_string();
            st.cfg.cc_close_on_outside_click && !st.kwin_cursor_active && !st.use_layer_shell
        };
        if need_x11_poll {
            arm_qt_timer(TIMER_X11_OUTSIDE, 60, false);
        }
        self.emit_groups(SIG_STATE | SIG_MEDIA | SIG_SEARCH | SIG_OPEN_TAB, 0);
        self.refresh_system_controls();
    }

    fn on_global_hotkey(self: &Arc<Self>, action_id: &str) {
        match action_id {
            "open_search" => self.open_search_popup(""),
            "open_controls" => self.open_cc_tab("controls"),
            "open_calendar" => self.open_cc_tab("calendar"),
            "open_tasks" => self.open_cc_tab("tasks"),
            "open_apps" => self.open_cc_tab("apps"),
            "open_notifications" => self.open_cc_tab("notifications"),
            _ => {}
        }
    }
    pub fn on_collapse_timeout(&self) {
        stop_qt_timer(TIMER_COLLAPSE);
        stop_qt_timer(TIMER_X11_OUTSIDE);
        let mut mask = 0u32;
        {
            let mut st = self.state.state_guard();
            st.collapse_timer_running = false;
            st.outside_probe = None;
            st.cc_sub_menu.clear();
            st.wifi_password_ssid.clear();
            if st.cc_edit_snapshot.is_some() || st.cc_edit_active {
                if let Some(snap) = st.cc_edit_snapshot.take() {
                    *st.active_layout_mut() = snap.layout;
                    mask |= SIG_CC_LAYOUT | SIG_SHORTCUTS | SIG_CONFIG;
                }
                st.cc_edit_active = false;
            }
            st.expanded_show_clock = false;
            if !st.search_query.is_empty() || !st.search_results.is_empty() {
                st.clear_search_results();
                st.search_forced = false;
                st.external_search = false;
                mask |= SIG_SEARCH;
            }
            let prev_mode = st.mode.clone();
            let target = st.resting_mode();
            if st.mode != target {
                st.mode = target;
                if matches!(
                    prev_mode.as_str(),
                    "notification" | "media_expanded" | "control_center" | "slider"
                ) {
                    st.update_secondary_bubble_info();
                    mask |= SIG_MEDIA;
                }
                mask |= SIG_STATE;
            } else {
                mask |= SIG_STATE;
            }
        }
        self.emit_groups(mask, 0);
    }
    fn set_hovered(&self, hovered: bool) {
        let mut mask = 0u32;
        {
            let mut st = self.state.state_guard();
            if st.mode == "control_center" {
                if hovered {
                    stop_qt_timer(TIMER_CC_LEAVE);
                } else if st.wifi_password_ssid.is_empty() {
                    arm_qt_timer(TIMER_CC_LEAVE, 1100, true);
                }
                return;
            }
            if !st.cfg.hover_expand {
                return;
            }
            if hovered {
                // Only the visible task can request expansion. A player behind the clock stays compact.
                if (st.has_media || st.has_activity())
                    && (st.mode == "media_expanded"
                        || (st.mode == "media_compact" && st.primary_task_key != "clock"))
                {
                    stop_qt_timer(TIMER_COLLAPSE);
                    st.collapse_timer_running = false;
                    if st.mode != "media_expanded" {
                        st.expanded_show_clock = false;
                        st.mode = "media_expanded".to_string();
                        st.update_secondary_bubble_info();
                        mask |= SIG_MEDIA;
                    }
                    mask |= SIG_STATE;
                }
            } else if st.mode == "media_expanded" {
                st.collapse_timer_running = true;
                arm_qt_timer(TIMER_COLLAPSE, 350, true);
            } else if (st.mode == "slider" || st.mode == "notification")
                && !st.collapse_timer_running
            {
                st.collapse_timer_running = true;
                arm_qt_timer(TIMER_COLLAPSE, 500, true);
            }
        }
        if mask != 0 {
            self.emit_groups(mask, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_only_expands_foreground_media() {
        let eng = DynaisEngine::new();
        for (mode, task, expected) in [
            ("idle", "clock", "idle"),
            ("media_compact", "clock", "media_compact"),
            ("media_compact", "player", "media_expanded"),
        ] {
            {
                let mut st = eng.state.state_guard();
                st.cfg.hover_expand = true;
                st.has_media = true;
                st.mode = mode.into();
                st.primary_task_key = task.into();
            }
            eng.set_hovered(true);
            assert_eq!(eng.state.state_guard().mode, expected);
        }
    }

    #[test]
    fn progress_coexists_with_clock_and_restores_hidden_mode() {
        let eng = DynaisEngine::new();
        {
            let mut st = eng.state.state_guard();
            st.cfg.hover_expand = true;
            st.cfg.idle_mode = "hidden".into();
            st.mode = "hidden".into();
        }
        let task = |key: &str, kind: &str| crate::progress::Task {
            key: key.into(),
            kind: kind.into(),
            ..Default::default()
        };
        eng.set_progress(vec![task("first", "transfer"), task("second", "update")]);
        eng.set_hovered(true);
        {
            let st = eng.state.state_guard();
            assert_eq!(st.mode, "media_expanded");
            assert_eq!(st.front_progress().unwrap().kind, "transfer");
            assert_eq!(st.expanded_back_tasks.len(), 2);
        }
        eng.select_task("second");
        assert_eq!(
            eng.state.state_guard().front_progress().unwrap().kind,
            "update"
        );
        eng.select_task("clock");
        {
            let st = eng.state.state_guard();
            assert!(st.expanded_show_clock);
            assert!(st.front_progress().is_none());
            assert_eq!(st.background_progress().unwrap().kind, "transfer");
        }
        eng.select_task("first");
        eng.on_collapse_timeout();
        assert_eq!(eng.state.state_guard().mode, "media_compact");
        eng.set_progress(Vec::new());
        assert_eq!(eng.state.state_guard().mode, "hidden");
    }

    #[test]
    fn clock_and_media_keep_their_foreground_with_transfer_in_background() {
        let eng = DynaisEngine::new();
        let player = "org.mpris.MediaPlayer2.test";
        {
            let mut st = eng.state.state_guard();
            st.mode = "idle".into();
            st.has_media = true;
            st.all_players.push(MprisPlayer {
                service: player.into(),
                playing: true,
                title: "Track".into(),
                artist: String::new(),
                art_url: String::new(),
                icon_url: String::new(),
                track_id: String::new(),
                len_sec: 120,
                pos_sec: 1,
                album: String::new(),
                pos_us: 0,
                stamp: 0,
                rate: 1.0,
                pos_fetched: true,
                owner: String::new(),
            });
        }
        let mut transfer = crate::progress::Task {
            key: "copy".into(),
            kind: "transfer".into(),
            percent: Some(25.0),
            ..Default::default()
        };
        eng.set_progress(vec![transfer.clone()]);
        let props = || eng.state.state_guard().build_patch(SIG_MEDIA);
        assert_eq!(props()["primaryTaskKind"], "clock");
        assert_eq!(props()["progressTask"]["percent"], 25.0);
        eng.select_task(player);
        transfer.percent = Some(60.0);
        eng.set_progress(vec![transfer]);
        assert_eq!(props()["primaryTaskKind"], "media");
        assert_eq!(props()["progressTask"]["percent"], 60.0);
        eng.set_progress(Vec::new());
        assert_eq!(props()["progressTask"], json!({}));
    }

    #[test]
    fn reaping_finished_commands_leaves_running_children_alone() {
        let mut running = Command::new("cat")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let input = running.stdin.take().unwrap();
        let running_pid = running.id();
        let done = Command::new("true").spawn().unwrap();
        let mut children = vec![running, done];
        let deadline = Instant::now() + Duration::from_secs(2);
        while children.len() == 2 && Instant::now() < deadline {
            reap_finished_children(&mut children);
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(children.len(), 1);
        assert_eq!(children[0].id(), running_pid);
        drop(input);
        children[0].wait().unwrap();
    }

    #[test]
    fn fullscreen_query_drains_large_output_and_reaps_a_stalled_helper() {
        let output = timed_output(
            Path::new("/bin/sh"),
            &["-c", "head -c 524288 /dev/zero"],
            Duration::from_secs(3),
        )
        .unwrap();
        assert_eq!(output.len(), 524288);
        for command in ["exec sleep 30", "exec 1>&-; exec sleep 30"] {
            let err = timed_output(
                Path::new("/bin/sh"),
                &["-c", command],
                Duration::from_millis(100),
            )
            .unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::TimedOut);
        }
    }

    #[test]
    fn fullscreen_peek_waits_for_the_selected_delay_and_resets_on_leave() {
        let engine = DynaisEngine::new();
        {
            let mut st = engine.state.state_guard();
            st.cfg.hide_in_fullscreen = true;
            st.kwin_cursor_active = true;
            st.cfg.fullscreen_peek_ms = 2200;
        }
        engine.update_fullscreen_window(true, "player", "video", 1, Some(true));
        let sample = || {
            let mut st = engine.state.state_guard();
            st.apply_fullscreen_cursor_sample(CursorSample::default(), ScreenGeometry::default());
            st.cursor_peek
        };
        engine.state.state_guard().cursor_zone_since = Some(Instant::now() - Duration::from_secs(1));
        assert!(!sample());
        engine.state.state_guard().cursor_zone_since = Some(Instant::now() - Duration::from_secs(3));
        assert!(sample());
        engine.set_cursor_peek(false);
        assert!(!sample());
        engine.set_cursor_peek(true);
        assert!(!sample());
        engine.state.state_guard().cfg.fullscreen_peek_ms = 0;
        assert!(sample());
    }

    #[test]
    fn kwin_peek_recovers_when_the_cursor_reappears_in_place() {
        let engine = DynaisEngine::new();
        {
            let mut st = engine.state.state_guard();
            st.cfg.hide_in_fullscreen = true;
            st.kwin_cursor_active = true;
        }
        let is_peeking = || engine.state.state_guard().cursor_peek;
        let sample = |visible| {
            let mut st = engine.state.state_guard();
            st.apply_fullscreen_cursor_sample(
                CursorSample {
                    visible,
                    ..CursorSample::default()
                },
                ScreenGeometry::default(),
            );
        };
        engine.update_fullscreen_window(true, "gamescope", "game", 1, Some(true));
        assert!(engine.is_fullscreen_cursor_hidden());
        sample(Some(true));
        assert!(!is_peeking());
        engine.state.state_guard().cursor_zone_since = Some(Instant::now() - FS_PEEK_DWELL);
        sample(None);
        assert!(!is_peeking());
        sample(Some(true));
        assert!(is_peeking());
        sample(Some(false));
        assert!(!is_peeking());
        sample(Some(true));
        assert!(is_peeking());

        engine.update_fullscreen_window(false, "", "", 0, Some(false));
        let st = engine.state.state_guard();
        assert!(st.fullscreen_cursor_probe.is_none());
        assert!(!st.is_effectively_fs_hidden());
        assert!(!st.cursor_peek);
        assert_eq!(st.gamescope_pid, None);
    }

    #[test]
    fn gamescope_grab_uses_the_visible_nested_cursor_instead_of_kwin_position() {
        use crate::proc_monitor::X11PointerPosition;

        let engine = DynaisEngine::new();
        {
            let mut st = engine.state.state_guard();
            st.cfg.hide_in_fullscreen = true;
            st.kwin_cursor_active = true;
        }
        engine.update_fullscreen_window(true, "gamescope", "game", 9, Some(false));
        let mut st = engine.state.state_guard();
        let sample = |visible, x| CursorSample {
            visible: Some(visible),
            gamescope_grabbed: Some(true),
            gamescope_display: Some(3),
            gamescope_owner: Some(9),
            position: Some(X11PointerPosition {
                x,
                y: 17,
                width: 1600,
                height: 1200,
                buttons: 0,
                child_window: 0,
            }),
        };
        let screen_size = ScreenGeometry {
            width: 1920.0,
            height: 1200.0,
            scale: 1.0,
            ..Default::default()
        };
        st.apply_fullscreen_cursor_sample(sample(false, 800), screen_size);
        assert!(st.gamescope_cursor_grabbed);
        assert!(st.cursor_zone_since.is_none());
        assert!(!st.cursor_peek);
        st.apply_fullscreen_cursor_sample(sample(true, 800), screen_size);
        assert!(!st.cursor_peek);
        st.cursor_zone_since = Some(Instant::now() - FS_PEEK_DWELL);
        st.apply_fullscreen_cursor_sample(sample(true, 800), screen_size);
        assert!(st.cursor_peek);
        assert_eq!(st.gamescope_input_target, Some((3, 9)));
        st.gamescope_pointer_captured = true;
        st.apply_fullscreen_cursor_sample(sample(false, 800), screen_size);
        assert!(st.cursor_peek);
        assert!(st.fs_cursor_visible);
        st.gamescope_pointer_captured = false;
        st.apply_fullscreen_cursor_sample(sample(true, 1200), screen_size);
        assert!(!st.cursor_peek);
        assert!(st.cursor_zone_since.is_none());
    }
}
#[cfg(test)]
mod boundary_tests {
    use super::*;
    #[test]
    fn inline_art_is_bounded_and_utf8_safe() {
        let image = format!("data:image/svg+xml,{}İ", "x".repeat(236));
        assert!(decode_inline_art(image.as_bytes()).is_some());
        assert_eq!(
            decode_inline_art(b"data:image/png;base64,AQID").unwrap(),
            [1, 2, 3]
        );
        assert!(decode_inline_art(b"data:image/png;base64,!!").is_none());
        assert!(decode_inline_art(&vec![b'x'; 5_592_501]).is_none());
    }
    #[test]
    fn unicode_and_distinct_players() {
        assert_eq!(
            norm_title("İzmir İstanbul – YouTube"),
            "İzmir İstanbul".to_lowercase()
        );
        let p = MprisPlayer {
            service: "player".into(),
            title: "Bir uzun başlık".into(),
            artist: "a".into(),
            track_id: "/1".into(),
            len_sec: 8,
            playing: true,
            art_url: String::new(),
            icon_url: String::new(),
            pos_sec: 0,
            album: String::new(),
            pos_us: 0,
            stamp: 0,
            rate: 1.0,
            pos_fetched: false,
            owner: ":1.5".into(),
        };
        assert!(!same_track(
            &p,
            "other",
            ":1.6",
            "/1",
            "Bir uzun başlık",
            "a",
            8
        ));
        assert!(!same_track(
            &p,
            "player.instance2",
            ":1.5",
            "/1",
            "Bir uzun başlık 2",
            "a",
            8
        ));
        assert!(!same_track(
            &p,
            "player.instance2",
            ":1.6",
            "/1",
            "Bir uzun başlık",
            "a",
            8
        ));
        assert!(same_track(
            &p,
            "alias",
            ":1.5",
            "/1",
            "Bir uzun başlık",
            "a",
            8
        ));
        assert!(valid_mac("AB:30:11:CD:ef:00"));
        assert!(!valid_mac("AA:BB:CC:DD:EE:zz"));
    }
}
