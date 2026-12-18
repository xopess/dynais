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

pub const SIG_ALL_INIT: u32 = SIG_STATE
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
    pub fn qt_set_clipboard_text(txt_utf8: *const c_char);
    pub fn qt_resolve_theme_icon(
        icon_name_utf8: *const c_char,
        out_png_utf8: *const c_char,
    ) -> *const c_char;
    pub fn qt_extract_colors_from_image(
        img_path_utf8: *const c_char,
        fallback_utf8: *const c_char,
        out_c1_buf: *mut c_char,
        out_c2_buf: *mut c_char,
    );
    pub fn qt_run_gamescope_input(name: *const std::ffi::c_char, pid: u32) -> i32;
    pub fn qt_overlay_window_id() -> u64;
    pub fn qt_get_window_screen_geom(out_root_w: *mut f64, out_sw: *mut f64, out_sh: *mut f64);
    pub fn qt_power_profile() -> c_int;
    pub fn qt_set_brightness(kde: bool, value: c_int) -> bool;
    pub fn qt_send_mpris_method(service: *const c_char, method: *const c_char);
    pub fn qt_mpris_poll_json(fetch_pos: bool, out_buf: *mut c_char, out_cap: usize) -> usize;
    pub fn qt_mpris_seek(
        service_utf8: *const c_char,
        track_id_utf8: *const c_char,
        target_us: i64,
        delta_us: i64,
    );
    pub fn qt_bluez_collect_json(out_buf: *mut c_char, out_cap: usize) -> usize;
    pub fn qt_bluez_set_discovery(start: bool) -> bool;
    pub fn qt_kde_get_brightness(out_cur: *mut c_int, out_max: *mut c_int) -> bool;
    pub fn qt_kde_nightlight_preview(enable: bool) -> bool;
    pub fn qt_mutter_collect_json(out_buf: *mut c_char, out_cap: usize) -> usize;
    pub fn qt_mutter_submit_layout(serial: u32, json: *const c_char, verify: bool) -> bool;
    pub fn qt_mutter_apply(
        connector_utf8: *const c_char,
        mode_id_utf8: *const c_char,
        target_scale: f64,
        target_transform: u32,
    ) -> bool;
    pub fn qt_notif_inhibit(
        enable: bool,
        prev_cookie: u32,
        reason_utf8: *const c_char,
    ) -> u32;
    pub fn qt_screensaver_inhibit(enable: bool, prev_cookie: u32) -> u32;
    pub fn qt_kde_register_notif_watcher(out_suppress_cookie: *mut u32) -> bool;
    pub fn qt_kde_invoke_notif_action(dbus_id: u32, action_key_utf8: *const c_char);
    pub fn qt_setup_kwin_watcher(js_file_path_utf8: *const c_char) -> bool;
    pub fn qt_sync_kglobalaccel_shortcuts(json_utf8: *const c_char);
    pub fn qt_run_daemon_app(
        argc: c_int,
        argv: *mut *mut c_char,
        version_utf8: *const c_char,
        rust_ctx: *mut std::ffi::c_void,
        initial_json_ptr: *const c_char,
        initial_json_len: usize,
        use_layer_shell: bool,
        on_ready_cb: extern "C" fn(*mut std::ffi::c_void),
    ) -> c_int;
}

pub fn push_patch_to_qt(sig_mask: u32, task_switch_dir: i32, patch: &serde_json::Value) {
    let s = serde_json::to_string(patch).unwrap_or_else(|_| "{}".to_string());
    unsafe {
        qt_bridge_push_patch(sig_mask, task_switch_dir, s.as_ptr() as *const c_char, s.len());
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
