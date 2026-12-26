use super::*;

pub fn is_browser_window_class(win_class: &str) -> bool {
    let low = win_class.trim().to_lowercase();
    if low.is_empty() {
        return false;
    }
    const BROWSERS: &[&str] = &[
        "firefox",
        "librewolf",
        "waterfox",
        "floorp",
        "zen",
        "icecat",
        "palemoon",
        "mullvadbrowser",
        "tor browser",
        "chromium",
        "chrome",
        "brave",
        "vivaldi",
        "opera",
        "msedge",
        "microsoft-edge",
        "thorium",
        "helium",
        "epiphany",
        "gnome-web",
        "falkon",
        "konqueror",
        "qutebrowser",
        "midori",
        "nyxt",
        "ladybird",
        "yandex",
        "slimjet",
    ];
    BROWSERS.iter().any(|b| low.contains(b))
}

impl DynaisEngine {
    // --- Fullscreen, Browser Fullscreen & Hidden-Cursor Game Protection ---
    pub fn is_fullscreen_cursor_hidden(&self) -> bool {
        let st = self.state.state_guard();
        st.needs_fullscreen_cursor() && !st.fs_cursor_visible
    }

    pub fn set_fullscreen_info(&self, is_fs: bool, win_class: &str) {
        self.update_fullscreen_window(is_fs, win_class, "", 0, None);
    }

    pub(super) fn update_fullscreen_window(
        &self,
        is_fs: bool,
        win_class: &str,
        window: &str,
        pid: u32,
        in_zone: Option<bool>,
    ) {
        self.apply_fullscreen_window(
            self.state.state_guard(),
            is_fs,
            win_class,
            window,
            pid,
            in_zone,
        );
    }

    fn apply_fullscreen_window(
        &self,
        mut st: std::sync::MutexGuard<'_, DynaisState>,
        is_fs: bool,
        win_class: &str,
        window: &str,
        pid: u32,
        in_zone: Option<bool>,
    ) {
        let is_browser = is_fs && is_browser_window_class(win_class);
        let gamescope_pid =
            (is_fs && win_class.to_ascii_lowercase().contains("gamescope")).then_some(pid);
        let changed = st.fullscreen_active != is_fs
            || st.fullscreen_is_browser != is_browser
            || st.fullscreen_window != window
            || st.gamescope_pid != gamescope_pid;
        if changed {
            st.fullscreen_active = is_fs;
            st.fullscreen_is_browser = is_browser;
            st.fullscreen_window = window.to_string();
            st.gamescope_pid = gamescope_pid;
            st.gamescope_cursor_grabbed = false;
            st.gamescope_input_target = None;
            st.gamescope_pointer_captured = false;
            st.fullscreen_cursor_probe = None;
            st.cursor_zone_since = None;
            st.cursor_peek = false;
            // In Gamescope, wait for positive confirmation before accepting pointer input.
            st.fs_cursor_visible = gamescope_pid.is_none();
            st.update_fullscreen_cursor_timer();
        }
        let collapse = changed && st.is_effectively_fs_hidden() && st.mode == "control_center";
        drop(st);
        if let Some(in_zone) = in_zone {
            self.set_cursor_peek(in_zone);
        }
        if collapse {
            self.on_collapse_timeout();
        }
        if changed {
            self.emit_groups(SIG_STATE | SIG_FS_CURSOR, 0);
        }
    }

    pub fn set_cursor_peek(&self, in_zone: bool) {
        let clear_peek = {
            let mut st = self.state.state_guard();
            let in_zone = in_zone && st.fullscreen_active;
            if !st.compositor_cursor_active()
                || st.gamescope_cursor_grabbed
                || in_zone == st.cursor_zone_since.is_some()
            {
                return;
            }
            st.cursor_zone_since = in_zone.then(Instant::now);
            st.update_fullscreen_cursor_timer();
            !in_zone && std::mem::take(&mut st.cursor_peek)
        };
        if clear_peek {
            self.emit_groups(SIG_STATE, 0);
            self.set_hovered(false);
        }
    }

    pub(super) fn poll_fs_cursor(&self) {
        let change = {
            let mut st = self.state.state_guard();
            if !st.needs_fullscreen_cursor() {
                st.update_fullscreen_cursor_timer();
                return;
            }
            let pid = st.gamescope_pid;
            let position = !st.compositor_cursor_active();
            let sample = if st.gnome_cursor_active && pid.is_none() {
                if let Some(since) = st.cursor_zone_since {
                    let dwell = st.peek_dwell();
                    if since.elapsed() < dwell {
                        arm_qt_timer(
                            TIMER_FS_CURSOR,
                            dwell.saturating_sub(since.elapsed()).as_millis() as i32 + 1,
                            true,
                        );
                        return;
                    }
                }
                Some(CursorSample {
                    visible: Some(true),
                    ..Default::default()
                })
            } else {
                CursorProbe::sample(&mut st.fullscreen_cursor_probe, pid, position, false)
            };
            sample.map(|sample| {
                let mut screen = ScreenGeometry::default();
                if sample.position.is_some() {
                    unsafe {
                        qt_get_window_screen_geom(&mut screen);
                    }
                }
                st.apply_fullscreen_cursor_sample(sample, screen)
            })
        };
        let Some((visibility_changed, peek_changed, peek, collapse)) = change else {
            return;
        };
        if visibility_changed || peek_changed {
            self.emit_groups(SIG_STATE | SIG_FS_CURSOR, 0);
        }
        if collapse {
            self.on_collapse_timeout();
        } else if peek_changed {
            self.set_hovered(peek);
        }
    }

    pub(super) fn start_fullscreen_watcher(self: &Arc<Self>) {
        let engine = Arc::downgrade(self);
        crate::session_worker(move || {
            if let Some(path) = env::var_os("NIRI_SOCKET").filter(|s| !s.is_empty()) {
                let result = crate::niri::listen(Path::new(&path), |fs, class, pid| {
                    if let Some(eng) = engine.upgrade() {
                        eng.fallback_fullscreen(fs, class, pid, None);
                    }
                });
                if let Err(e) = result {
                    if let Some(eng) = engine.upgrade() {
                        eng.fallback_fullscreen(false, "", 0, None);
                    }
                    if e.kind() != io::ErrorKind::UnexpectedEof {
                        eprintln!("DynaIS Niri IPC: {e}");
                    }
                }
                return;
            }
            let refresh = || {
                if let Some(eng) = engine.upgrade() {
                    eng.query_fallback_fullscreen();
                }
            };
            if crate::compositor_events::subscribe(refresh) {
                return;
            }
            if env::var_os("DISPLAY").is_some() {
                let observed = crate::compositor_events::x11(|fs, class, pid| {
                    if let Some(eng) = engine.upgrade() {
                        eng.fallback_fullscreen(fs, class, pid, None);
                    }
                });
                if !observed {
                    crate::compositor_events::xprop_events(refresh);
                }
            } else if env::var_os("SWAYSOCK").is_some()
                || env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some()
            {
                refresh();
            }
        });
    }

    fn fallback_fullscreen(&self, fs: bool, class: &str, pid: u32, epoch: Option<u64>) {
        let st = self.state.state_guard();
        if !st.compositor_cursor_active()
            && !st.legacy_gnome_fullscreen
            && epoch.is_none_or(|n| st.fullscreen_bridge_epoch == n)
        {
            self.apply_fullscreen_window(st, fs, class, "", pid, None);
        }
    }

    pub(super) fn query_fallback_fullscreen(&self) {
        let epoch = {
            let st = self.state.state_guard();
            if st.compositor_cursor_active() || st.legacy_gnome_fullscreen {
                return;
            }
            st.fullscreen_bridge_epoch
        };
        if let Some((fs, class, pid)) = self.detect_other_de_fullscreen() {
            self.fallback_fullscreen(fs, &class, pid, Some(epoch));
        }
    }

    fn detect_other_de_fullscreen(&self) -> Option<(bool, String, u32)> {
        let mut timed_out = false;
        let mut query_output = |program: &Path, args: &[&str]| {
            let result = timed_output(program, args, Duration::from_secs(3));
            if let Err(err) = &result {
                timed_out |= err.kind() == io::ErrorKind::TimedOut;
            }
            result
        };
        if self.current_desktop.contains("hyprland")
            || env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some()
        {
            if let Some(hyprctl) = which_bin("hyprctl") {
                if let Ok(out) = query_output(&hyprctl, &["activewindow", "-j"]) {
                    if let Ok(v) = serde_json::from_slice::<Value>(&out) {
                        if let (Some(x), Some(y), Some(w), Some(h)) = (
                            v["at"][0].as_i64(),
                            v["at"][1].as_i64(),
                            v["size"][0].as_i64(),
                            v["size"][1].as_i64(),
                        ) {
                            unsafe {
                                qt_focus_point(
                                    x.saturating_add(w / 2) as i32,
                                    y.saturating_add(h / 2) as i32,
                                    false,
                                );
                            }
                        }
                        let fs = v.get("fullscreen").and_then(|x| x.as_i64()).unwrap_or(0) != 0
                            || v.get("fullscreen")
                                .and_then(|x| x.as_bool())
                                .unwrap_or(false);
                        let cls = format!(
                            "{} {}",
                            v.get("class").and_then(|x| x.as_str()).unwrap_or(""),
                            v.get("initialClass").and_then(|x| x.as_str()).unwrap_or("")
                        );
                        let pid = v.get("pid").and_then(Value::as_u64).unwrap_or(0) as u32;
                        return Some((fs, cls, pid));
                    }
                }
            }
        } else if self.current_desktop.contains("sway") || env::var_os("SWAYSOCK").is_some() {
            if let Some(swaymsg) = which_bin("swaymsg") {
                if let Ok(out) = query_output(&swaymsg, &["-t", "get_tree"]) {
                    if let Ok(root) = serde_json::from_slice::<Value>(&out) {
                        fn find_focused(
                            node: &Value,
                            parent_fullscreen: bool,
                        ) -> Option<(bool, String, u32)> {
                            let fs = parent_fullscreen
                                || node
                                    .get("fullscreen_mode")
                                    .and_then(Value::as_i64)
                                    .unwrap_or(0)
                                    != 0;
                            if node
                                .get("focused")
                                .and_then(Value::as_bool)
                                .unwrap_or(false)
                            {
                                let rect = &node["rect"];
                                if let (Some(x), Some(y), Some(w), Some(h)) = (
                                    rect["x"].as_i64(),
                                    rect["y"].as_i64(),
                                    rect["width"].as_i64(),
                                    rect["height"].as_i64(),
                                ) {
                                    unsafe {
                                        qt_focus_point(
                                            x.saturating_add(w / 2) as i32,
                                            y.saturating_add(h / 2) as i32,
                                            false,
                                        );
                                    }
                                }
                                let app_id =
                                    node.get("app_id").and_then(|v| v.as_str()).unwrap_or("");
                                let wcls = node
                                    .get("window_properties")
                                    .and_then(|p| p.get("class"))
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("");
                                let pid =
                                    node.get("pid").and_then(Value::as_u64).unwrap_or(0) as u32;
                                return Some((fs, format!("{} {}", app_id, wcls), pid));
                            }
                            for key in ["nodes", "floating_nodes"] {
                                if let Some(arr) = node.get(key).and_then(|v| v.as_array()) {
                                    for ch in arr {
                                        if let Some(res) = find_focused(ch, fs) {
                                            return Some(res);
                                        }
                                    }
                                }
                            }
                            None
                        }
                        if let Some(window) = find_focused(&root, false) {
                            return Some(window);
                        }
                    }
                }
            }
        }
        if env::var_os("DISPLAY").is_some() {
            if let Some(xprop) = which_bin("xprop") {
                if let Ok(r_out) = query_output(&xprop, &["-root", "_NET_ACTIVE_WINDOW"]) {
                    let s = String::from_utf8_lossy(&r_out);
                    if let Some(hex_idx) = s.find("0x") {
                        let wid: String = s[hex_idx..]
                            .chars()
                            .take_while(|c| c.is_ascii_hexdigit() || *c == 'x')
                            .collect();
                        if !wid.is_empty() && wid != "0x0" {
                            if let Ok(w_out) = query_output(
                                &xprop,
                                &["-id", &wid, "_NET_WM_STATE", "WM_CLASS", "_NET_WM_PID"],
                            ) {
                                let out_s = String::from_utf8_lossy(&w_out);
                                let fs = out_s.contains("_NET_WM_STATE_FULLSCREEN");
                                let mut class = "";
                                let mut pid = 0;
                                for line in out_s.lines() {
                                    if line.starts_with("WM_CLASS(") {
                                        class = line
                                            .split_once('=')
                                            .map_or("", |(_, value)| value.trim());
                                    } else if line.starts_with("_NET_WM_PID(") {
                                        pid = line
                                            .split_once('=')
                                            .and_then(|(_, value)| value.trim().parse().ok())
                                            .unwrap_or(0);
                                    }
                                }
                                return Some((fs, class.to_string(), pid));
                            }
                        }
                    }
                }
            }
        }
        (!timed_out).then(|| (false, String::new(), 0))
    }
}

impl DynaisEngine {
    pub(super) fn on_outside_window_clicked(&self) {
        let should_close = {
            let st = self.state.state_guard();
            st.mode == "control_center"
                && st.cfg.cc_close_on_outside_click
                && !st.cc_edit_active
                && st.wifi_password_ssid.is_empty()
                && !st.cal_input_active
                && !st.hotspot_input_active
                && !st.hotspot_busy
                && !st.display_scanning
                && st.display_confirm_sec == 0
                && st.cc_opened_ts.elapsed() >= Duration::from_millis(280)
        };
        if should_close {
            stop_qt_timer(TIMER_CC_LEAVE);
            self.on_collapse_timeout();
        }
    }

    pub(super) fn poll_x11_outside_click(&self) {
        let active = {
            let st = self.state.state_guard();
            st.mode == "control_center" && st.cfg.cc_close_on_outside_click
        };
        if !active {
            stop_qt_timer(TIMER_X11_OUTSIDE);
            self.state.state_guard().outside_probe = None;
            return;
        }
        let pointer = CursorProbe::sample(
            &mut self.state.state_guard().outside_probe,
            None,
            true,
            true,
        )
        .and_then(|sample| sample.position);
        let Some(pointer) = pointer else {
            return;
        };
        let mask = pointer.buttons;
        let btn_pressed = (mask & 0x700) != 0;
        let was_pressed = {
            let mut st = self.state.state_guard();
            let prev = (st.prev_outside_btn_mask & 0x700) != 0;
            st.prev_outside_btn_mask = mask;
            prev
        };
        if btn_pressed && !was_pressed {
            // XQueryPointer returns the immediate child of the root at press time.
            // The unmanaged overlay is a root child. X already applies its current input mask.
            let overlay = unsafe { qt_overlay_window_id() };
            if overlay != 0 && pointer.child_window != overlay {
                self.on_outside_window_clicked();
            }
        }
    }
}

impl DynaisState {
    pub fn is_effectively_fs_hidden(&self) -> bool {
        if !self.fullscreen_active || !self.cfg.hide_in_fullscreen {
            return false;
        }
        if self.fullscreen_is_browser && self.cfg.show_in_browser_fullscreen {
            return false;
        }
        true
    }

    pub(super) fn compositor_cursor_active(&self) -> bool {
        self.kwin_cursor_active || self.gnome_cursor_active
    }

    fn peek_dwell(&self) -> Duration {
        Duration::from_millis(self.cfg.fullscreen_peek_ms as u64)
    }

    fn needs_fullscreen_cursor(&self) -> bool {
        self.gamescope_pid.is_some() || self.is_effectively_fs_hidden()
    }

    pub(super) fn update_fullscreen_cursor_timer(&mut self) {
        if self.needs_fullscreen_cursor() {
            if self.compositor_cursor_active() && self.gamescope_pid.is_none() {
                if self.cursor_zone_since.is_none() {
                    self.fullscreen_cursor_probe = None;
                    stop_qt_timer(TIMER_FS_CURSOR);
                } else if self.gnome_cursor_active {
                    // Shell sends crossings. Only the dwell deadline needs a wakeup.
                    let elapsed = self.cursor_zone_since.map(|start| start.elapsed()).unwrap_or_default();
                    let remaining = self.peek_dwell().saturating_sub(elapsed);
                    arm_qt_timer(TIMER_FS_CURSOR, remaining.as_millis() as i32 + 1, true);
                } else {
                    arm_qt_timer(TIMER_FS_CURSOR, FS_CURSOR_POLL_MS, false);
                }
            } else if self.gamescope_pid.is_some() || env::var_os("DISPLAY").is_some() {
                arm_qt_timer(TIMER_FS_CURSOR, FS_CURSOR_POLL_MS, false);
            } else {
                // A native Wayland session without a cursor bridge has no
                // global pointer query. Wait for compositor events.
                stop_qt_timer(TIMER_FS_CURSOR);
            }
        } else {
            self.fullscreen_cursor_probe = None;
            stop_qt_timer(TIMER_FS_CURSOR);
        }
    }

    pub(super) fn apply_fullscreen_cursor_sample(
        &mut self,
        sample: CursorSample,
        screen: ScreenGeometry,
    ) -> (bool, bool, bool, bool) {
        let grabbed = sample
            .gamescope_grabbed
            .unwrap_or(self.gamescope_cursor_grabbed);
        let grab_changed = grabbed != self.gamescope_cursor_grabbed;
        self.gamescope_cursor_grabbed = grabbed;
        if grab_changed {
            self.cursor_zone_since = None;
        }
        let target = sample.gamescope_display.zip(sample.gamescope_owner);
        let target_changed = target.is_some() && target != self.gamescope_input_target;
        if target_changed || !grabbed {
            self.gamescope_input_target = target;
            self.gamescope_pointer_captured = false;
        }
        let captured = self.gamescope_pointer_captured && grabbed;
        let visible = captured || sample.visible.unwrap_or(self.gamescope_pid.is_none());
        let visibility_changed = self.fs_cursor_visible != visible;
        self.fs_cursor_visible = visible;
        if !captured && (grabbed || !self.compositor_cursor_active()) {
            let in_zone = sample.position.is_some_and(|pointer| {
                let (half_width, height) = if self.cursor_peek {
                    (185.0, 88.0)
                } else {
                    (120.0, 40.0)
                };
                let Some((x, y)) = screen.cursor(&pointer, grabbed) else {
                    return false;
                };
                (0.0..=height).contains(&y) && x.abs() <= half_width
            });
            if in_zone && visible {
                self.cursor_zone_since.get_or_insert_with(Instant::now);
            } else {
                self.cursor_zone_since = None;
            }
        }
        let peek = self.is_effectively_fs_hidden()
            && visible
            && (captured
                || self
                    .cursor_zone_since
                    .is_some_and(|since| since.elapsed() >= self.peek_dwell()));
        let peek_changed = self.cursor_peek != peek;
        self.cursor_peek = peek;
        let collapse = !visible && peek_changed && self.mode != "control_center";
        (
            visibility_changed || grab_changed || target_changed,
            peek_changed,
            peek,
            collapse,
        )
    }
}

pub(super) const KWIN_WATCHER_JS: &str = r#"
var fullscreenWindow = null;
var lastKwinPeek = false;
var lastDesktopFocused = false;
var lastOutput = "";
var suppressDeSearch = {{SUPPRESS_DE_SEARCH}};

function isKRunnerWindow(w) {
    if (!w) return false;
    var rc = String(w.resourceClass || "").toLowerCase();
    var rn = String(w.resourceName || "").toLowerCase();
    return rc === "krunner" || rn === "krunner" || rc === "org.kde.krunner";
}

function isDynaisWindow(w) {
    if (!w) return false;
    var rc = String(w.resourceClass || "").toLowerCase();
    var rn = String(w.resourceName || "").toLowerCase();
    return rc === "dynais" || rn === "dynais" || rc.indexOf("dev.dynais") !== -1;
}

function cursorInPeekZone(w) {
    var screen = w && (w.output || workspace.activeScreen);
    if (!screen) return false;
    var sg = screen.geometry;
    var p = workspace.cursorPos;
    var cx = sg.x + sg.width / 2;
    var hitW = lastKwinPeek ? 185 : 120;
    var hitH = lastKwinPeek ? 88 : 40;
    return p.y >= sg.y && p.y <= sg.y + hitH && Math.abs(p.x - cx) <= hitW;
}

function updateCursorPeek() {
    if (!fullscreenWindow) return;
    var inZone = cursorInPeekZone(fullscreenWindow);
    if (inZone === lastKwinPeek) return;
    lastKwinPeek = inZone;
    callDBus("org.dynais.Daemon", "/Dynais", "", "setCursorPeek", inZone);
}

function reportFullscreen(w, winClass) {
    if (w !== fullscreenWindow) lastKwinPeek = false;
    fullscreenWindow = w;
    lastKwinPeek = cursorInPeekZone(w);
    callDBus("org.dynais.Daemon", "/Dynais", "", "setKWinFullscreenInfo",
        Boolean(w), winClass, w ? String(w.internalId) : "", w ? (w.pid || 0) : 0, lastKwinPeek);
}

function evaluateWindow(w) {
    if (isDynaisWindow(w)) {
        return;
    }
    if (suppressDeSearch && isKRunnerWindow(w)) {
        try { w.closeWindow(); } catch (e) {}
        return;
    }
    var output = (w && w.output) || workspace.activeScreen;
    if (output && output.geometry) {
        var geo = output.geometry;
        var key = String(output.name || "") + ":" + geo.x + ":" + geo.y;
        if (key !== lastOutput) {
            lastOutput = key;
            callDBus("org.dynais.Daemon", "/Dynais", "", "setFocusedOutput",
                String(output.name || ""), Math.round(geo.x + geo.width / 2), Math.round(geo.y + geo.height / 2));
        }
    }
    var isDesktop = Boolean((w && w.desktopWindow) || workspace.showingDesktop);
    if (isDesktop !== lastDesktopFocused) {
        lastDesktopFocused = isDesktop;
        callDBus("org.dynais.Daemon", "/Dynais", "", "setDesktopFocused", isDesktop);
    }
    if (!w || w.desktopWindow || w.dock || w.specialWindow || w.popupWindow || workspace.showingDesktop) {
        reportFullscreen(null, "");
        return;
    }
    var fs = Boolean(w.fullScreen);
    var screen = w.output || workspace.activeScreen;
    var rcl = String(w.resourceClass || "").toLowerCase();
    var rnm = String(w.resourceName || "").toLowerCase();
    if (rcl === "plasmashell" || rcl === "org.kde.plasmashell") {
        fs = false;
    } else if (!fs && screen && w.normalWindow !== false && w.noBorder && w.frameGeometry) {
        var sg = screen.geometry;
        var fg = w.frameGeometry;
        var isFullGeom = Math.abs(fg.x - sg.x) <= 2 && Math.abs(fg.y - sg.y) <= 2
            && Math.abs(fg.width - sg.width) <= 2 && Math.abs(fg.height - sg.height) <= 2;
        if (isFullGeom) {
            var isGameWin = (rcl.indexOf("gamescope") !== -1 || rcl.indexOf("steam_app_") !== -1 || rnm.indexOf("gamescope") !== -1);
            var coversPanel = false;
            try {
                var maxArea = workspace.clientArea(KWin.MaximizeArea, w);
                if (maxArea && maxArea.height > 0 && fg.height > maxArea.height + 4) {
                    coversPanel = true;
                }
            } catch (e) {}
            if (isGameWin || coversPanel) {
                fs = true;
            }
        }
    }
    reportFullscreen(fs ? w : null, rcl + " " + rnm);
}

if (workspace.cursorPosChanged) {
    workspace.cursorPosChanged.connect(updateCursorPeek);
}

function hookWindow(w) {
    if (!w) return;
    function updateActiveWindow() {
        if (workspace.activeWindow === w) evaluateWindow(w);
    }
    if (w.fullScreenChanged) w.fullScreenChanged.connect(updateActiveWindow);
    if (w.frameGeometryChanged) w.frameGeometryChanged.connect(updateActiveWindow);
    if (w.outputChanged) w.outputChanged.connect(updateActiveWindow);
}

workspace.windowActivated.connect(function(w) {
    evaluateWindow(w);
    if (!isDynaisWindow(w)) {
        callDBus("org.dynais.Daemon", "/Dynais", "", "onOutsideWindowClicked");
    }
});
if (workspace.windowRemoved) {
    workspace.windowRemoved.connect(function(w) {
        if (w === fullscreenWindow) {
            var active = workspace.activeWindow;
            evaluateWindow(active === w || isDynaisWindow(active) ? null : active);
        }
    });
}
if (workspace.windowAdded) {
    workspace.windowAdded.connect(function(w) {
        if (suppressDeSearch && isKRunnerWindow(w)) {
            try { w.closeWindow(); } catch (e) {}
        } else {
            hookWindow(w);
        }
    });
}
try {
    workspace.showingDesktopChanged.connect(function() {
        evaluateWindow(workspace.activeWindow);
        if (workspace.showingDesktop) {
            callDBus("org.dynais.Daemon", "/Dynais", "", "onOutsideWindowClicked");
        }
    });
} catch (e) {}
try {
    var wins = workspace.windowList();
    for (var i = 0; i < wins.length; i++) {
        hookWindow(wins[i]);
    }
} catch (e) {}
evaluateWindow(workspace.activeWindow);
"#;
