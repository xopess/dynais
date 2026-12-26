use std::ffi::{c_char, c_int};

pub const SIG_STATE: u32 = 1 << 0;
pub const SIG_CONFIG: u32 = 1 << 1;
pub const SIG_MEDIA: u32 = 1 << 2;
pub const SIG_SYSTEM: u32 = 1 << 3;
pub const SIG_SHORTCUTS: u32 = 1 << 4;
pub const SIG_WIFI_LIST: u32 = 1 << 5;
pub const SIG_BT_LIST: u32 = 1 << 6;
pub const SIG_SEARCH: u32 = 1 << 7;
pub const SIG_FS_CURSOR: u32 = 1 << 8;
pub const SIG_TASK_LIST: u32 = 1 << 9;
pub const SIG_NOTIF_HISTORY: u32 = 1 << 10;
pub const SIG_CALENDAR: u32 = 1 << 11;
pub const SIG_CC_LAYOUT: u32 = 1 << 12;
pub const SIG_TASK_SWITCHED: u32 = 1 << 13;
pub const SIG_DND_GLOW: u32 = 1 << 14;
pub const SIG_AUDIO_DEVICES: u32 = 1 << 15;
pub const SIG_OPEN_TAB: u32 = 1 << 16;
pub const SIG_DISPLAY_LIST: u32 = 1 << 17;

pub const SIG_LANGUAGE: u32 = 1 << 18;

pub const SIG_CAPTURE: u32 = 1 << 20;
pub const SIG_TIMING: u32 = 1 << 19;
pub const SIG_TOOLS:u32=1<<21;
pub const SIG_ALL_INIT: u32 = SIG_TOOLS | SIG_STATE | SIG_TIMING
    | SIG_CONFIG
    | SIG_MEDIA
    | SIG_SYSTEM
    | SIG_SHORTCUTS
    | SIG_WIFI_LIST
    | SIG_BT_LIST
    | SIG_SEARCH
    | SIG_FS_CURSOR
    | SIG_TASK_LIST
    | SIG_NOTIF_HISTORY
    | SIG_CALENDAR
    | SIG_CC_LAYOUT
    | SIG_AUDIO_DEVICES
    | SIG_DISPLAY_LIST
    | SIG_LANGUAGE;

extern "C" {
    pub fn qt_handoff(old:*const c_char,next:*const c_char)->bool;
    pub fn qt_focus_point(x:i32,y:i32,native_pixels:bool);
    pub fn qt_bridge_push_patch(
        sig_mask: u32,
        task_switch_dir: c_int,
        json_ptr: *const c_char,
        json_len: usize,
    );
    pub fn qt_bridge_arm_timer(timer_id: c_int, interval_ms: c_int, single_shot: bool);
    pub fn qt_bridge_stop_timer(timer_id: c_int);
    pub fn qt_set_krunner_service_takeover(enable: bool) -> bool;
    pub fn qt_hide_krunner();
    pub fn qt_trim_qml_gc();
    pub fn qt_calendar_local(raw: *const u8, zone: *const c_char, out: *mut u8) -> bool;
    pub fn qt_timer_chime(bytes: *const u8, len: usize, rate: u32, channels: u8);
    pub fn qt_zone_time(zone: *const c_char, epoch: i64, out: *mut c_char, cap: usize) -> usize;
    pub fn qt_set_clipboard_text(txt_utf8: *const c_char);
    pub fn qt_resolve_theme_icon(
        icon_name_utf8: *const c_char,
        out_png_utf8: *const c_char,
    ) -> *const c_char;
    pub fn qt_extract_colors_from_image(
        img_path_utf8: *const c_char,
        fallback_utf8: *const c_char,
        out_c1_buf: *mut c_char,
        cap1: usize,
        out_c2_buf: *mut c_char,
        cap2: usize,
    );
    pub fn qt_run_gamescope_input(name: *const std::ffi::c_char, pid: u32) -> i32;
    pub fn qt_overlay_window_id() -> u64;
    pub fn qt_get_window_screen_geom(screen: *mut ScreenGeometry);
    pub fn qt_nm_snapshot(out: *mut c_char, cap: usize) -> usize;
    pub fn qt_upower_display(plugged: *mut bool) -> c_int;
    pub fn qt_upower_battery(mac: *const c_char) -> c_int;
    pub fn qt_power_profile() -> c_int;
    pub fn qt_set_brightness(kde: bool, value: c_int) -> bool;
    pub fn qt_send_mpris_method(service: *const c_char, method: *const c_char);
    pub fn qt_mpris_cover(key: *const c_char, len: usize, out: *mut c_char, cap: usize) -> usize;
    pub fn qt_mpris_poll_json(
        fetch_pos: bool,
        out_buf: *mut c_char,
        out_cap: usize,
        cached: bool,
    ) -> usize;
    pub fn qt_mpris_seek(
        service_utf8: *const c_char,
        track_id_utf8: *const c_char,
        target_us: i64,
        delta_us: i64,
    );
    pub fn qt_bluez_collect_json(out_buf: *mut c_char, out_cap: usize) -> usize;
    pub fn qt_bluez_set_discovery(start: bool) -> bool;
    pub fn qt_kde_get_brightness(out_cur: *mut c_int, out_max: *mut c_int) -> bool;
    pub fn qt_kde_reconfigure() -> bool;
    pub fn qt_mutter_collect_json(out_buf: *mut c_char, out_cap: usize) -> usize;
    pub fn qt_mutter_submit_layout(serial: u32, json: *const c_char, verify: bool) -> bool;
    pub fn qt_mutter_apply(
        connector_utf8: *const c_char,
        mode_id_utf8: *const c_char,
        target_scale: f64,
        target_transform: u32,
    ) -> bool;
    pub fn qt_hotspot(ssid: *const c_char, len: usize, psk: *const c_char, size: usize) -> c_int;
    pub fn qt_notif_inhibit(enable: bool, prev_cookie: u32, reason_utf8: *const c_char) -> u32;
    pub fn qt_idle_inhibitor() -> c_int;
    pub fn qt_screensaver_inhibit(enable: bool, prev_cookie: u32) -> u32;
    pub fn qt_cards_changed(widgets: bool, json: *const u8, len: usize);
    pub fn qt_watch_event(id: u64, name: *const u8, len: usize, kind: u8, code: u8, elapsed: u64);
    pub fn qt_notification_owner(app:*const u8,n:usize,owner:*const u8,m:usize)->bool;
    pub fn qt_notification_reply(json:*const u8,n:usize);
    pub fn qt_phone_event(owner: *const u8, owner_len: usize, device: *const u8, device_len: usize, call: bool);
    pub fn qt_kde_register_notif_watcher(names: *mut c_char, cap: usize) -> bool;
    pub fn qt_kde_invoke_notif_action(dbus_id: u32, action_key_utf8: *const c_char);
    pub fn qt_setup_kwin_watcher(js_file_path_utf8: *const c_char) -> bool;
    pub fn qt_sync_kglobalaccel_shortcuts(json_utf8: *const c_char);
    pub fn qt_run_daemon_app(
        argc: c_int,
        argv: *mut *mut c_char,
        version_utf8: *const c_char,
        rust_ctx: *mut std::ffi::c_void,
        initial: dynais_core::boundary::InitialJson<'_>,
        use_layer_shell: bool,
        wake: c_int,
        on_ready_cb: unsafe extern "C" fn(*mut std::ffi::c_void),
    ) -> c_int;
}

pub fn push_patch_to_qt(sig_mask: u32, task_switch_dir: i32, patch: &serde_json::Value) {
    let s = serde_json::to_string(patch).unwrap_or_else(|_| "{}".to_string());
    unsafe {
        qt_bridge_push_patch(
            sig_mask,
            task_switch_dir,
            s.as_ptr() as *const c_char,
            s.len(),
        );
    }
}

pub fn arm_qt_timer(timer_id: i32, interval_ms: i32, single_shot: bool) {
    unsafe {
        qt_bridge_arm_timer(timer_id, interval_ms, single_shot);
    }
}

pub fn stop_qt_timer(timer_id: i32) {
    unsafe {
        qt_bridge_stop_timer(timer_id);
    }
}

/// Origin in native root coordinates, size in Qt logical pixels.
#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct ScreenGeometry {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub scale: f64,
}

impl ScreenGeometry {
    pub fn cursor(
        self,
        p: &crate::proc_monitor::X11PointerPosition,
        grabbed: bool,
    ) -> Option<(f64, f64)> {
        if self.width <= 0.0 || self.height <= 0.0 || self.scale <= 0.0 {
            return None;
        }
        let (x, y) = (f64::from(p.x), f64::from(p.y));
        let (x, y) = if grabbed {
            let (w, h) = (f64::from(p.width), f64::from(p.height));
            if w <= 0.0 || h <= 0.0 {
                return None;
            }
            // Same aspect fit as the Gamescope input helper (letterbox/pillarbox).
            let fit = (self.width / w).min(self.height / h);
            (
                (x - w / 2.0) * fit + self.width / 2.0,
                (y - h / 2.0) * fit + self.height / 2.0,
            )
        } else {
            ((x - self.x) / self.scale, (y - self.y) / self.scale)
        };
        ((0.0..self.width).contains(&x) && (0.0..self.height).contains(&y))
            .then_some((x - self.width / 2.0, y))
    }
}

#[test]
fn cursor_tracks_the_island_monitor_and_nested_content_rect() {
    use crate::proc_monitor::X11PointerPosition;
    let screen = ScreenGeometry {
        x: 1920.,
        y: 200.,
        width: 1280.,
        height: 720.,
        scale: 1.5,
    };
    let mut p = X11PointerPosition {
        x: 2880,
        y: 215,
        width: 3840,
        height: 1280,
        buttons: 0,
        child_window: 0,
    };
    assert_eq!(screen.cursor(&p, false), Some((0., 10.)));
    p.x = 960;
    assert_eq!(screen.cursor(&p, false), None);
    p.width = 1920;
    p.height = 1200;
    p.y = 0;
    assert_eq!(screen.cursor(&p, true), Some((0., 0.)));
    p.width = 1920;
    p.height = 800;
    let (_, y) = screen.cursor(&p, true).unwrap();
    assert!((y - 93.333333).abs() < 0.001);
}
