mod distro_update;
mod network;
mod display;
mod engine;
mod ffi;
mod proc_monitor;
mod progress;
mod progress_proc;

use serde_json::{json, Value};
use std::env;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::io::{AsRawFd, FromRawFd};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use dynais_core::config::{cache_dir, config_dir, runtime_dir, socket_path};
use dynais_core::desktop::which_bin;
use dynais_core::updater::{check_github_update, install_github_update};
use dynais_core::{APP_VERSION, DEFAULT_GITHUB_REPO};

use crate::engine::{get_system_volume, DynaisEngine};
use crate::ffi::{qt_kde_register_notif_watcher, qt_run_daemon_app};
extern "C" { fn qt_restart_daemon(); }
use crate::proc_monitor::{sample_cursor, CURSOR_PROBE_ARG};

#[no_mangle]
pub extern "C" fn rust_dynais_on_slot(
    rust_ctx: *mut c_void,
    method_utf8: *const c_char,
    args_json_utf8: *const c_char,
) {
    if rust_ctx.is_null() || method_utf8.is_null() {
        return;
    }
    let eng = unsafe { &*(rust_ctx as *const Arc<DynaisEngine>) };
    let method = unsafe { CStr::from_ptr(method_utf8) }.to_string_lossy();
    let args: Vec<Value> = if !args_json_utf8.is_null() {
        let s = unsafe { CStr::from_ptr(args_json_utf8) }.to_string_lossy();
        serde_json::from_str(&s).unwrap_or_default()
    } else {
        Vec::new()
    };
    eng.handle_slot(&method, &args);
}

#[no_mangle]
pub extern "C" fn rust_dynais_on_timer(rust_ctx: *mut c_void, timer_id: c_int) {
    if rust_ctx.is_null() {
        return;
    }
    let eng = unsafe { &*(rust_ctx as *const Arc<DynaisEngine>) };
    eng.handle_timer(timer_id);
}

extern "C" fn on_qt_app_ready(rust_ctx: *mut c_void) {
    if rust_ctx.is_null() {
        return;
    }
    let eng = unsafe { &*(rust_ctx as *const Arc<DynaisEngine>) };
    eng.on_qt_ready();
    progress::start(eng.clone());

    start_ipc_server(Arc::clone(eng));
    start_inotify_config_watcher(Arc::clone(eng));
    start_volume_watcher(Arc::clone(eng));
    start_power_watcher(Arc::clone(eng));
    start_notification_watcher(Arc::clone(eng));
    start_auto_update_watcher(Arc::clone(eng));
    let need_krunner_mon = {
        let st = eng.state.lock().unwrap();
        let de = eng.current_desktop.as_str();
        (de.contains("kde") || de.contains("plasma")) && st.cfg.desktop_type_search && !st.cfg.suppress_de_search
    };
    if need_krunner_mon {
        start_desktop_krunner_watcher(Arc::clone(eng));
    }
    if eng.current_desktop.contains("gnome") {
        thread::spawn(install_and_enable_gnome_bridge);
    }
}

fn install_and_enable_gnome_bridge() {
    let data_dir = env::var_os("XDG_DATA_HOME")
        .filter(|path| !path.is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| dynais_core::config::home_dir().join(".local/share"));
    let ext_dir = data_dir.join("gnome-shell/extensions/dynais-bridge@dynais.dev");
    if fs::create_dir_all(&ext_dir).is_err() {
        return;
    }
    let metadata = r#"{
  "uuid": "dynais-bridge@dynais.dev",
  "name": "DynaIS GNOME Bridge",
  "description": "Desktop type-to-search, OSD and fullscreen bridge for DynaIS",
  "shell-version": ["45", "46", "47", "48", "49", "50", "51"],
  "version": 3
}
"#;
    let ext_js = r#"import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import { Extension } from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

export default class DynaisBridgeExtension extends Extension {
    enable() {
        this._keyId = global.stage.connect('key-press-event', (_actor, event) => {
            if (!this._desktopSearch || Main.overview.visible || Main.modalCount > 0)
                return Clutter.EVENT_PROPAGATE;
            if (global.display.focus_window !== null)
                return Clutter.EVENT_PROPAGATE;
            const state = event.get_state();
            const mods = Clutter.ModifierType.CONTROL_MASK | Clutter.ModifierType.MOD1_MASK | Clutter.ModifierType.SUPER_MASK;
            if ((state & mods) !== 0)
                return Clutter.EVENT_PROPAGATE;
            const ch = event.get_key_unicode();
            if (!ch || ch.length === 0 || ch < ' ' || ch === '\x7f')
                return Clutter.EVENT_PROPAGATE;
            this._callDynais('onDesktopSearchTyped', new GLib.Variant('(s)', [ch]));
            return Clutter.EVENT_STOP;
        });

        this._config = Gio.File.new_for_path(GLib.build_filenamev([GLib.get_user_config_dir(), 'dynais', 'config.toml']));
        this._refreshConfig();
        this._configMonitor = this._config.get_parent().monitor_directory(Gio.FileMonitorFlags.NONE, null);
        this._configMonitor.connect('changed', (_monitor, file) => {
            if (file.equal(this._config)) this._refreshConfig();
        });
        this._daemonActive = false;
        this._lastBriEmit = 0;
        this._lastBriPct = -1;
        this._origShowOsdWindow = null;
        if (Main.osdWindowManager && typeof Main.osdWindowManager._showOsdWindow === 'function') {
            this._origShowOsdWindow = Main.osdWindowManager._showOsdWindow;
            const self = this;
            Main.osdWindowManager._showOsdWindow = function(monitorIndex, icon, label, level, maxLevel) {
                if (self._shouldSuppressOsd(icon, label, level, maxLevel))
                    return;
                return self._origShowOsdWindow.call(this, monitorIndex, icon, label, level, maxLevel);
            };
        }
        this._focusTimer = 0;
        this._window = null;
        this._windowSignals = [];
        this._lastFullscreen = '';
        this._lastDesktop = null;
        this._inZone = false;
        this._focusId = global.display.connect('notify::focus-window', () => this._watchFocus());
        this._fullscreenId = global.display.connect('in-fullscreen-changed', () => this._syncFocusState());
        this._busWatch = Gio.bus_watch_name(Gio.BusType.SESSION, 'org.dynais.Daemon',
            Gio.BusNameWatcherFlags.NONE, () => {
                this._daemonActive = true;
                this._lastFullscreen = '';
                this._lastDesktop = null;
                this._syncFocusState();
            }, () => {
                this._daemonActive = false;
            });
        this._watchFocus();
    }

    _shouldSuppressOsd(icon, _label, level, maxLevel) {
        if (!this._daemonActive || !this._showOsd)
            return false;
        let iconStr = '';
        if (icon) {
            try {
                if (typeof icon.get_names === 'function')
                    iconStr = icon.get_names().join(' ');
                else if (typeof icon.to_string === 'function')
                    iconStr = icon.to_string() ?? '';
                else
                    iconStr = String(icon);
            } catch (_) {}
        }
        const low = iconStr.toLowerCase();
        const isVol = low.includes('audio-volume')
            || low.includes('audio-speakers')
            || low.includes('audio-headphones');
        if (isVol)
            return true;
        const isBri = low.includes('display-brightness')
            || (low.includes('brightness') && !low.includes('keyboard'));
        if (isBri) {
            if (typeof level === 'number' && !Number.isNaN(level)) {
                const max = (typeof maxLevel === 'number' && maxLevel > 0) ? maxLevel : 1;
                const pct = Math.max(0, Math.min(100, Math.round((level / max) * 100)));
                const now = GLib.get_monotonic_time();
                if (pct !== this._lastBriPct || (now - this._lastBriEmit) > 50000) {
                    this._lastBriPct = pct;
                    this._lastBriEmit = now;
                    this._callDynais('onGnomeBrightnessChanged', new GLib.Variant('(i)', [pct]));
                }
            }
            return true;
        }
        return false;
    }

    _disconnectWindow() {
        for (const id of this._windowSignals) this._window.disconnect(id);
        this._windowSignals = [];
        this._window = null;
    }

    _watchFocus() {
        this._disconnectWindow();
        this._window = global.display.focus_window;
        if (this._window) {
            for (const signal of ['notify::fullscreen', 'size-changed']) {
                this._windowSignals.push(this._window.connect(signal, () => this._syncFocusState()));
            }
        }
        this._syncFocusState();
    }

    _watchPointer(active) {
        if (active && !this._focusTimer) {
            this._focusTimer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 100, () => {
                this._syncFocusState();
                return GLib.SOURCE_CONTINUE;
            });
        } else if (!active && this._focusTimer) {
            GLib.Source.remove(this._focusTimer);
            this._focusTimer = 0;
        }
    }

    disable() {
        if (this._origShowOsdWindow && Main.osdWindowManager) {
            Main.osdWindowManager._showOsdWindow = this._origShowOsdWindow;
            this._origShowOsdWindow = null;
        }
        this._daemonActive = false;
        this._disconnectWindow();
        global.display.disconnect(this._focusId);
        global.display.disconnect(this._fullscreenId);
        Gio.bus_unwatch_name(this._busWatch);
        if (this._keyId) global.stage.disconnect(this._keyId);
        this._watchPointer(false);
        this._configMonitor?.cancel();
        this._keyId = 0;
        this._focusTimer = 0;
        this._configMonitor = null;
        this._callDynais('setGnomeBridgeDisabled', new GLib.Variant('()', []));
    }

    _refreshConfig() {
        try {
            const [, bytes] = this._config.load_contents(null);
            const text = new TextDecoder().decode(bytes);
            const searchSetting = text.match(/^desktop_type_search\s*=\s*(true|false)\b/m);
            this._desktopSearch = searchSetting?.[1] !== 'false';
            const osdSetting = text.match(/^show_osd\s*=\s*(true|false)\b/m);
            this._showOsd = osdSetting?.[1] !== 'false';
        } catch (_) {
            this._desktopSearch = true;
            this._showOsd = true;
        }
    }

    _syncFocusState() {
        const win = global.display.focus_window;
        const wmClass = win ? `${win.get_wm_class() ?? ''} ${win.get_gtk_application_id() ?? ''}` : '';
        if (wmClass.toLowerCase().includes('dynais')) {
            this._watchPointer(false);
            return;
        }
        const desktop = win === null;
        if (desktop !== this._lastDesktop) {
            this._lastDesktop = desktop;
            this._callDynais('setDesktopFocused', new GLib.Variant('(b)', [desktop]));
        }
        const monitor = win && win.get_monitor() >= 0 ? global.display.get_monitor_geometry(win.get_monitor()) : null;
        let isFs = win?.is_fullscreen() ?? false;
        if (!isFs && monitor && wmClass.toLowerCase().includes('gamescope')) {
            const frame = win.get_frame_rect();
            isFs = ['x', 'y', 'width', 'height'].every(key => Math.abs(frame[key] - monitor[key]) <= 2);
        }
        this._watchPointer(isFs && monitor !== null);
        let inZone = false;
        if (isFs && monitor) {
            const [x, y] = global.get_pointer();
            inZone = y >= monitor.y && y <= monitor.y + (this._inZone ? 88 : 40)
                && Math.abs(x - monitor.x - monitor.width / 2) <= (this._inZone ? 185 : 120);
        }
        this._inZone = inZone;
        const state = [isFs, wmClass, isFs ? String(win.get_stable_sequence()) : '', isFs ? win.get_pid() : 0, inZone];
        const key = JSON.stringify(state);
        if (key !== this._lastFullscreen) {
            this._lastFullscreen = key;
            this._callDynais('setGnomeFullscreenInfo', new GLib.Variant('(bssib)', state));
        }
    }

    _callDynais(method, params) {
        try {
            Gio.DBus.session.call(
                'org.dynais.Daemon',
                '/Dynais',
                'local.dynais.KWinDBusAdapter',
                method,
                params,
                null,
                Gio.DBusCallFlags.NO_AUTO_START,
                200,
                null,
                null
            );
        } catch (_e) {}
    }
}
"#;
    let meta_path = ext_dir.join("metadata.json");
    let js_path = ext_dir.join("extension.js");
    if fs::read_to_string(&meta_path).ok().as_deref() != Some(metadata) {
        let _ = fs::write(&meta_path, metadata);
    }
    if fs::read_to_string(&js_path).ok().as_deref() != Some(ext_js) {
        let _ = fs::write(&js_path, ext_js);
    }
    let mut enabled_ok = false;
    if let Some(gext) = which_bin("gnome-extensions") {
        enabled_ok = Command::new(gext)
            .args(["enable", "dynais-bridge@dynais.dev"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
    }
    if !enabled_ok {
        if let Some(gs) = which_bin("gsettings") {
            if let Ok(out) = Command::new(&gs)
                .args(["get", "org.gnome.shell", "enabled-extensions"])
                .output()
            {
                let cur = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !cur.contains("dynais-bridge@dynais.dev") {
                    let next = if cur == "@as []" || cur == "[]" || cur.is_empty() {
                        "['dynais-bridge@dynais.dev']".to_string()
                    } else if let Some(stripped) = cur.strip_suffix(']') {
                        format!("{stripped}, 'dynais-bridge@dynais.dev']")
                    } else {
                        String::new()
                    };
                    if !next.is_empty() {
                        let _ = Command::new(&gs)
                            .args(["set", "org.gnome.shell", "enabled-extensions", &next])
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .status();
                    }
                }
            }
        }
    }
}

fn verify_peer_uid(fd: i32, expected_uid: u32) -> bool {
    unsafe {
        let mut cred: libc::ucred = std::mem::zeroed();
        let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
        let rc = libc::getsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            &mut cred as *mut _ as *mut c_void,
            &mut len,
        );
        rc == 0 && cred.uid == expected_uid
    }
}

fn start_ipc_server(eng: Arc<DynaisEngine>) {
    thread::spawn(move || {
        let sock = socket_path();
        if let Some(parent) = sock.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::remove_file(&sock);
        let Ok(listener) = UnixListener::bind(&sock) else {
            return;
        };
        let _ = fs::set_permissions(&sock, fs::Permissions::from_mode(0o600));
        let my_uid = unsafe { libc::getuid() };

        for conn_res in listener.incoming() {
            let Ok(mut stream) = conn_res else { continue };
            let _ = stream.set_read_timeout(Some(Duration::from_millis(1500)));
            let _ = stream.set_write_timeout(Some(Duration::from_millis(1500)));
            if !verify_peer_uid(stream.as_raw_fd(), my_uid) {
                continue;
            }
            let mut buf = [0u8; 2048];
            let Ok(n) = stream.read(&mut buf) else { continue };
            let data = String::from_utf8_lossy(&buf[..n]);
            for raw_line in data.lines() {
                let line = raw_line.trim();
                if line.is_empty() {
                    continue;
                }
                let tab_parts: Vec<&str> = line.split('\t').collect();
                let cmd_up = tab_parts.first().map(|s| s.to_ascii_uppercase()).unwrap_or_default();
                match cmd_up.as_str() {
                    "RESTART" => {
                        let _ = stream.write_all(b"OK\n");
                        unsafe { qt_restart_daemon(); }
                        // Stop accepting commands. A subsequent PONG can only come from the new listener.
                        return;
                    }
                    "PING" => {
                        let _ = stream.write_all(b"PONG\n");
                    }
                    "TOGGLE" => {
                        eng.handle_ipc_command("toggle", "", "");
                        let _ = stream.write_all(b"OK\n");
                    }
                    "VOLUME" if tab_parts.len() >= 2 => {
                        eng.handle_ipc_command("volume", tab_parts[1], "");
                        let _ = stream.write_all(b"OK\n");
                    }
                    "BRIGHTNESS" if tab_parts.len() >= 2 => {
                        eng.handle_ipc_command("brightness", tab_parts[1], "");
                        let _ = stream.write_all(b"OK\n");
                    }
                    "BATTERY" if tab_parts.len() >= 3 => {
                        eng.handle_ipc_command("battery", tab_parts[1], tab_parts[2]);
                        let _ = stream.write_all(b"OK\n");
                    }
                    "NOTIFY" if tab_parts.len() >= 3 => {
                        eng.handle_ipc_command("notify", tab_parts[1], tab_parts[2]);
                        let _ = stream.write_all(b"OK\n");
                    }
                    "PROGRESS_PREVIEW" => {
                        progress::preview();
                        let _ = stream.write_all(b"OK\n");
                    }
                    "DND_GLOW" => {
                        let c1 = tab_parts.get(1).copied().unwrap_or("");
                        let c2 = tab_parts.get(2).copied().unwrap_or("");
                        eng.handle_ipc_command("dnd_glow", c1, c2);
                        let _ = stream.write_all(b"OK\n");
                    }
                    "SEARCH" => {
                        let init_q = tab_parts.get(1).copied().unwrap_or("");
                        eng.handle_ipc_command("search", init_q, "");
                        let _ = stream.write_all(b"OK\n");
                    }
                    "OPEN_TAB" if tab_parts.len() >= 2 => {
                        eng.handle_ipc_command("open_tab", tab_parts[1], "");
                        let _ = stream.write_all(b"OK\n");
                    }
                    _ => {
                        let sp: Vec<&str> = line.splitn(3, ' ').collect();
                        let scmd = sp.first().map(|s| s.to_ascii_uppercase()).unwrap_or_default();
                        match scmd.as_str() {
                            "VOLUME" if sp.len() >= 2 => eng.handle_ipc_command("volume", sp[1], ""),
                            "BRIGHTNESS" if sp.len() >= 2 => {
                                eng.handle_ipc_command("brightness", sp[1], "")
                            }
                            "BATTERY" if sp.len() >= 3 => {
                                eng.handle_ipc_command("battery", sp[1], sp[2])
                            }
                            "NOTIFY" if sp.len() >= 3 => {
                                eng.handle_ipc_command("notify", sp[1], sp[2])
                            }
                            _ => {}
                        }
                        let _ = stream.write_all(b"OK\n");
                    }
                }
            }
        }
    });
}

fn watch_config_dir(dir: &Path) -> io::Result<fs::File> {
    let path = CString::new(dir.as_os_str().as_encoded_bytes())?;
    let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    let file = unsafe { fs::File::from_raw_fd(fd) };
    let mask = libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO | libc::IN_MOVED_FROM | libc::IN_CREATE | libc::IN_DELETE;
    if unsafe { libc::inotify_add_watch(fd, path.as_ptr(), mask) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(file)
}

fn config_events_changed(mut bytes: &[u8]) -> bool {
    let header = std::mem::size_of::<libc::inotify_event>();
    while bytes.len() >= header {
        // The read buffer is byte-aligned. Each kernel header is followed by a padded name.
        let event = unsafe { bytes.as_ptr().cast::<libc::inotify_event>().read_unaligned() };
        let Some(name) = bytes.get(header..header + event.len as usize) else { break };
        let name = name.split(|&b| b == 0).next().unwrap_or_default();
        if event.mask & libc::IN_Q_OVERFLOW != 0 || name == b"config.toml" || name == b"shortcuts.json" {
            return true;
        }
        bytes = &bytes[header + event.len as usize..];
    }
    false
}

fn wait_for_config_change(file: &mut fs::File) -> io::Result<()> {
    let mut events = [0; 4096];
    let mut deadline: Option<Instant> = None;
    loop {
        let wait_ms = match deadline {
            None => -1,
            Some(end) => {
                let left = end.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Ok(());
                }
                left.as_millis() as i32 + 1
            }
        };
        let mut pfd = libc::pollfd { fd: file.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        let ready = unsafe { libc::poll(&mut pfd, 1, wait_ms) };
        if ready == 0 {
            return Ok(());
        }
        if ready < 0 {
            let err = io::Error::last_os_error();
            if err.kind() == io::ErrorKind::Interrupted { continue; }
            return Err(err);
        }
        let n = match file.read(&mut events) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            result => result?,
        };
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        if deadline.is_none() && config_events_changed(&events[..n]) {
            // Bound reload latency even if a slider keeps writing. The next batch
            // starts immediately on the next change, including writes during reload.
            deadline = Some(Instant::now() + Duration::from_millis(90));
        }
    }
}

fn start_inotify_config_watcher(eng: Arc<DynaisEngine>) {
    thread::spawn(move || {
        let dir = config_dir();
        let result: io::Result<()> = fs::create_dir_all(&dir).and_then(|_| watch_config_dir(&dir)).and_then(|mut file| loop {
            wait_for_config_change(&mut file)?;
            eng.reload_config_from_disk();
        });
        if let Err(err) = result {
            eprintln!("DynaIS: {}: {}", dir.display(), err);
        }
    });
}

fn start_power_watcher(eng: Arc<DynaisEngine>) {
    thread::spawn(move || {
        let Some((mut last_pct, mut last_plugged)) = crate::proc_monitor::read_battery_power_state() else {
            return;
        };

        // Listen directly to kernel power_supply uevents over AF_NETLINK (0 subprocesses, 0% idle CPU).
        let nl_fd = unsafe {
            let fd = libc::socket(
                libc::AF_NETLINK,
                libc::SOCK_DGRAM | libc::SOCK_CLOEXEC,
                libc::NETLINK_KOBJECT_UEVENT,
            );
            if fd >= 0 {
                let mut addr: libc::sockaddr_nl = std::mem::zeroed();
                addr.nl_family = libc::AF_NETLINK as libc::sa_family_t;
                addr.nl_pid = 0;
                addr.nl_groups = 1; // kernel uevents
                if libc::bind(
                    fd,
                    &addr as *const libc::sockaddr_nl as *const libc::sockaddr,
                    std::mem::size_of::<libc::sockaddr_nl>() as libc::socklen_t,
                ) != 0
                {
                    libc::close(fd);
                    -1
                } else {
                    fd
                }
            } else {
                -1
            }
        };

        if nl_fd >= 0 {
            let mut buf = [0u8; 4096];
            loop {
                let n = unsafe {
                    libc::recv(nl_fd, buf.as_mut_ptr() as *mut c_void, buf.len(), 0)
                };
                if n <= 0 {
                    thread::sleep(Duration::from_secs(1));
                    continue;
                }
                let msg = &buf[..(n as usize)];
                if msg.windows(22).any(|w| w == b"SUBSYSTEM=power_supply") {
                    // Brief settle so both AC/online and BAT/status reflect the new state.
                    thread::sleep(Duration::from_millis(120));
                    if let Some((pct, plugged)) = crate::proc_monitor::read_battery_power_state() {
                        if plugged != last_plugged {
                            last_plugged = plugged;
                            last_pct = pct;
                            eng.show_battery_osd(pct, plugged);
                        } else if pct != last_pct {
                            last_pct = pct;
                        }
                    }
                }
            }
        } else {
            // Fallback polling if netlink uevent socket is unavailable.
            loop {
                thread::sleep(Duration::from_millis(1500));
                if let Some((pct, plugged)) = crate::proc_monitor::read_battery_power_state() {
                    if plugged != last_plugged {
                        last_plugged = plugged;
                        eng.show_battery_osd(pct, plugged);
                    }
                }
            }
        }
    });
}

fn start_auto_update_watcher(eng: Arc<DynaisEngine>) {
    thread::spawn(move || {
        let marker_path = cache_dir().join("just_updated_version");
        let last_check_path = cache_dir().join("last_update_check");

        // Show completion notification if we just restarted after an automatic update.
        thread::sleep(Duration::from_secs(5));
        if let Ok(tag) = fs::read_to_string(&marker_path) {
            let _ = fs::remove_file(&marker_path);
            let clean = tag.trim();
            if !clean.is_empty() {
                let (title, body) = {
                    let st = eng.state.lock().unwrap();
                    let t = st
                        .tr
                        .get("upd_auto_notif_title")
                        .cloned()
                        .unwrap_or_else(|| "DynaIS Güncellendi".into());
                    let b = st
                        .tr
                        .get("upd_auto_notif_body")
                        .cloned()
                        .unwrap_or_else(|| "Otomatik olarak güncellendi:".into());
                    (t, format!("{} {}", b, clean))
                };
                eng.handle_ipc_command("notify", &title, &body);
            }
        }

        // Wait a bit after login/startup so network is ready.
        thread::sleep(Duration::from_secs(40));

        loop {
            let (enabled, interval_hours, repo, cfg, shortcuts) = {
                let st = eng.state.lock().unwrap();
                let r = if st.cfg.github_repo.trim().is_empty() {
                    DEFAULT_GITHUB_REPO.to_string()
                } else {
                    st.cfg.github_repo.clone()
                };
                (
                    st.cfg.auto_update,
                    st.cfg.update_check_interval_hours.clamp(1, 720),
                    r,
                    st.cfg.clone(),
                    st.shortcuts_raw.clone(),
                )
            };

            if enabled {
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                let interval_secs = (interval_hours as u64) * 3600;
                let last_check = fs::read_to_string(&last_check_path)
                    .ok()
                    .and_then(|s| s.trim().parse::<u64>().ok())
                    .unwrap_or(0);

                if now.saturating_sub(last_check) >= interval_secs {
                    if let Some(parent) = last_check_path.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    match check_github_update(&repo, APP_VERSION) {
                        Ok(info) => {
                            let _ = fs::write(&last_check_path, now.to_string());
                            if info.has_update && eng.state.lock().unwrap().cfg.auto_update {
                                let _ = fs::write(&marker_path, &info.tag_name);
                                if install_github_update(&info, &cfg, &shortcuts).is_err() {
                                    let _ = fs::remove_file(&marker_path);
                                }
                            }
                        }
                        Err(_) => {
                            // Retry in ~15 minutes on transient/offline error instead of hammering every 60s.
                            let retry_base = now.saturating_sub(interval_secs.saturating_sub(900));
                            let _ = fs::write(&last_check_path, retry_base.to_string());
                        }
                    }
                }
            }

            thread::sleep(Duration::from_secs(60));
        }
    });
}

fn start_volume_watcher(eng: Arc<DynaisEngine>) {
    thread::spawn(move || {
        let Some(pactl) = which_bin("pactl") else { return };
        let mut last_val = get_system_volume();
        // Re-spawn `pactl subscribe` whenever it exits (pipewire-pulse restart, suspend/resume,
        // audio server reconnect) so volume OSD never silently dies in long-running sessions.
        loop {
            let spawned = {
                let mut c = Command::new(&pactl);
                c.env("LC_ALL", "C")
                    .arg("subscribe")
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null());
                unsafe {
                    use std::os::unix::process::CommandExt;
                    c.pre_exec(|| {
                        libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                        Ok(())
                    });
                }
                c.spawn()
            };
            if let Ok(mut child) = spawned {
                if let Some(stdout) = child.stdout.take() {
                    // Resync after (re)connect in case volume changed while disconnected.
                    let cur = get_system_volume();
                    if cur != last_val {
                        last_val = cur;
                    }
                    let mut reader = BufReader::new(stdout);
                    let mut line = String::new();
                    let mut deadline: Option<Instant> = None;
                    loop {
                        if let Some(end) = deadline {
                            let left = end.saturating_duration_since(Instant::now());
                            let mut fd = libc::pollfd { fd: reader.get_ref().as_raw_fd(), events: libc::POLLIN, revents: 0 };
                            if left.is_zero() || (reader.buffer().is_empty()
                                && unsafe { libc::poll(&mut fd, 1, left.as_millis() as i32) } == 0)
                            {
                                deadline = None;
                                let ignored = {
                                    let st = eng.state.lock().unwrap();
                                    st.ignoring_vol_watch.then_some((st.vol_pct, st.vol_muted))
                                };
                                if let Some(own_value) = ignored {
                                    last_val = own_value;
                                } else {
                                    let cur = get_system_volume();
                                    if cur != last_val {
                                        last_val = cur;
                                        eng.show_vol_osd(cur.0, cur.1, false);
                                    }
                                }
                                continue;
                            }
                        }
                        line.clear();
                        if !matches!(reader.read_line(&mut line), Ok(n) if n > 0) { break; }
                        if line.contains("'change'") && (line.contains("sink") || line.contains("server")) {
                            deadline.get_or_insert_with(|| Instant::now() + Duration::from_millis(30));
                        }
                    }
                }
                let _ = child.kill();
                let _ = child.wait();
            }
            thread::sleep(Duration::from_secs(2));
        }
    });
}

fn is_proc_running(name: &str) -> bool {
    which_bin("pgrep")
        .and_then(|pg| {
            Command::new(pg)
                .args(["-x", name])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .ok()
        })
        .map(|s| s.success())
        .unwrap_or(false)
}

fn set_native_notif_popups_suppressed(de: &str, suppress: bool) {
    if let Some(gs) = which_bin("gsettings") {
        if de.contains("gnome") || de.contains("unity") || de.contains("budgie") {
            let val = if suppress { "false" } else { "true" };
            let _ = Command::new(&gs)
                .args(["set", "org.gnome.desktop.notifications", "show-banners", val])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        if de.contains("cinnamon") {
            let val = if suppress { "false" } else { "true" };
            let _ = Command::new(&gs)
                .args(["set", "org.cinnamon.desktop.notifications", "display-notifications", val])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        if de.contains("mate") {
            let val = if suppress { "true" } else { "false" };
            let _ = Command::new(&gs)
                .args(["set", "org.mate.NotificationDaemon", "do-not-disturb", val])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
    if de.contains("xfce") {
        if let Some(xf) = which_bin("xfconf-query") {
            let val = if suppress { "true" } else { "false" };
            let _ = Command::new(xf)
                .args(["-c", "xfce4-notifyd", "-p", "/do-not-disturb", "-n", "-t", "bool", "-s", val])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
    if is_proc_running("dunst") {
        if let Some(dc) = which_bin("dunstctl") {
            let val = if suppress { "true" } else { "false" };
            let _ = Command::new(dc)
                .args(["set-paused", val])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
    if is_proc_running("mako") {
        if let Some(mc) = which_bin("makoctl") {
            let op = if suppress { "-a" } else { "-r" };
            let _ = Command::new(mc)
                .args(["mode", op, "do-not-disturb"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
    if is_proc_running("swaync") {
        if let Some(sc) = which_bin("swaync-client") {
            let flag = if suppress { "-dn" } else { "-df" };
            let _ = Command::new(sc)
                .arg(flag)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}

fn start_notification_watcher(eng: Arc<DynaisEngine>) {
    let mut suppress_cookie = 0u32;
    let has_kde_watcher = unsafe { qt_kde_register_notif_watcher(&mut suppress_cookie) };
    if !has_kde_watcher {
        let de = eng.current_desktop.clone();
        thread::spawn(move || {
            set_native_notif_popups_suppressed(&de, true);
        });
    }

    thread::spawn(move || {
        let Some(dbus_mon) = which_bin("dbus-monitor") else {
            return;
        };
        let match_expr = if has_kde_watcher {
            "type='method_call',interface='org.kde.NotificationWatcher',member='Notify'"
        } else {
            "type='method_call',interface='org.freedesktop.Notifications',member='Notify'"
        };
        let Ok(mut child) = ({
            let mut c = Command::new(dbus_mon);
            c.env("LC_ALL", "C")
                .args(["--session", match_expr])
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
            unsafe {
                use std::os::unix::process::CommandExt;
                c.pre_exec(|| {
                    libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                    Ok(())
                });
            }
            c.spawn()
        }) else {
            return;
        };
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return;
        };
        let reader = BufReader::new(stdout);

        let mut in_notify = false;
        let mut top_uints: Vec<u32> = Vec::new();
        let mut str_args: Vec<String> = Vec::new();
        let mut collecting_str = false;
        let mut cur_str: Vec<String> = Vec::new();
        let mut array_idx = 0usize;
        let mut raw_actions: Vec<String> = Vec::new();
        let mut desktop_entry = String::new();
        let mut awaiting_de_val = false;
        let mut has_x_shell_sender = false;

        let flush_notify = |top_uints: &[u32],
                            str_args: &[String],
                            raw_actions: &[String],
                            desktop_entry: &str,
                            has_x_shell_sender: bool| {
            if !has_kde_watcher && has_x_shell_sender {
                return;
            }
            if str_args.len() >= 4 {
                let app_name = &str_args[0];
                let app_icon = &str_args[1];
                let summary = &str_args[2];
                let body = &str_args[3];
                if !app_name.eq_ignore_ascii_case("dynais") {
                    let dbus_id = if has_kde_watcher {
                        top_uints.first().copied().unwrap_or(0)
                    } else {
                        0
                    };
                    let mut actions_list = Vec::new();
                    let mut has_default = false;
                    let mut i = 0usize;
                    while i + 1 < raw_actions.len() {
                        let k = &raw_actions[i];
                        let lbl = raw_actions[i + 1].trim();
                        if k == "default" {
                            has_default = true;
                        } else if !k.is_empty() && !lbl.is_empty() {
                            actions_list.push(json!({"key": k, "label": lbl}));
                        }
                        i += 2;
                    }
                    eng.handle_external_notification(
                        dbus_id,
                        app_name.clone(),
                        app_icon.clone(),
                        summary.clone(),
                        body.clone(),
                        actions_list,
                        desktop_entry.to_string(),
                        has_default,
                    );
                }
            }
        };

        for line_res in reader.lines() {
            let Ok(line) = line_res else { break };
            if line.starts_with("method call ") && line.contains("member=Notify") {
                if in_notify {
                    flush_notify(&top_uints, &str_args, &raw_actions, &desktop_entry, has_x_shell_sender);
                }
                in_notify = true;
                top_uints.clear();
                str_args.clear();
                collecting_str = false;
                cur_str.clear();
                array_idx = 0;
                raw_actions.clear();
                desktop_entry.clear();
                awaiting_de_val = false;
                has_x_shell_sender = false;
                continue;
            }
            if !in_notify {
                continue;
            }
            if !line.is_empty() && !line.starts_with(' ') {
                flush_notify(&top_uints, &str_args, &raw_actions, &desktop_entry, has_x_shell_sender);
                in_notify = false;
                collecting_str = false;
                continue;
            }
            if collecting_str {
                if line.ends_with('"') && !line.ends_with("\\\"") {
                    cur_str.push(line[..line.len() - 1].to_string());
                    str_args.push(cur_str.join("\n"));
                    collecting_str = false;
                    cur_str.clear();
                } else {
                    cur_str.push(line);
                }
                continue;
            }

            if array_idx == 0 {
                if let Some(rest) = line.strip_prefix("   uint32 ") {
                    if let Ok(v) = rest.split_whitespace().next().unwrap_or("").parse::<u32>() {
                        top_uints.push(v);
                    }
                } else if let Some(rest) = line.strip_prefix("   string \"") {
                    if rest.ends_with('"') && !rest.ends_with("\\\"") {
                        str_args.push(rest[..rest.len() - 1].replace("\\\"", "\""));
                    } else {
                        collecting_str = true;
                        cur_str.clear();
                        cur_str.push(rest.to_string());
                    }
                } else if line.starts_with("   array [") {
                    array_idx = 1;
                }
            } else if array_idx == 1 {
                if let Some(rest) = line.strip_prefix("      string \"") {
                    if let Some(val) = rest.strip_suffix('"') {
                        raw_actions.push(val.replace("\\\"", "\""));
                    }
                } else if line.starts_with("   array [") {
                    array_idx = 2;
                } else if line.starts_with("   int32 ") {
                    flush_notify(&top_uints, &str_args, &raw_actions, &desktop_entry, has_x_shell_sender);
                    in_notify = false;
                }
            } else if array_idx == 2 {
                let tr = line.trim();
                if tr == "string \"x-shell-sender\"" {
                    has_x_shell_sender = true;
                } else if tr == "string \"desktop-entry\"" {
                    awaiting_de_val = true;
                } else if awaiting_de_val && line.contains("string \"") {
                    if let Some(idx) = line.find("string \"") {
                        let after = &line[idx + 8..];
                        if let Some(endq) = after.rfind('"') {
                            desktop_entry = after[..endq].to_string();
                        }
                    }
                    awaiting_de_val = false;
                } else if line.starts_with("   int32 ") {
                    flush_notify(&top_uints, &str_args, &raw_actions, &desktop_entry, has_x_shell_sender);
                    in_notify = false;
                }
            }
        }
        let _ = child.kill();
        let _ = child.wait();
    });
}

fn start_desktop_krunner_watcher(eng: Arc<DynaisEngine>) {
    let Some(dbus_mon) = which_bin("dbus-monitor") else {
        return;
    };
    thread::spawn(move || {
        use std::os::unix::process::CommandExt;
        let mut command = Command::new(dbus_mon);
        unsafe {
            command.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                Ok(())
            });
        }
        let mut child = match command
            .env("LC_ALL", "C")
            .args([
                "--session",
                "path='/org/kde/krunner',member='ActivateAction'",
                "path='/App',member='query'",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(c) => c,
            Err(_) => return,
        };
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return;
        };
        let reader = BufReader::new(stdout);
        // 0 = idle, 1 = await ActivateAction name ("Query"), 2 = await variant string term, 3 = await /App query string
        let mut state: u8 = 0;

        let trigger = |eng: &Arc<DynaisEngine>, term: String| {
            let (enabled, suppress) = {
                let st = eng.state.lock().unwrap();
                (st.cfg.desktop_type_search, st.cfg.suppress_de_search)
            };
            // When suppress_de_search is true, DynaIS owns org.kde.krunner directly via
            // KRunnerFdoAdaptor, so skip dbus-monitor to avoid duplicate triggers.
            if !enabled || suppress || term.is_empty() {
                return;
            }
            eng.open_search_popup(&term);
        };

        for line in reader.lines().map_while(Result::ok) {
            if line.starts_with("method call ") {
                if line.contains("path=/org/kde/krunner") && line.contains("member=ActivateAction") {
                    state = 1;
                } else if line.contains("path=/App") && line.contains("member=query") {
                    state = 3;
                } else {
                    state = 0;
                }
                continue;
            }
            let tr = line.trim();
            match state {
                1 => {
                    if tr == "string \"Query\"" {
                        state = 2;
                    } else {
                        state = 0;
                    }
                }
                2 => {
                    if tr == "]" {
                        state = 0;
                    } else if let Some(idx) = tr.find("string \"") {
                        let rest = &tr[idx + 8..];
                        if let Some(endq) = rest.rfind('"') {
                            let term = rest[..endq].replace("\\\"", "\"");
                            state = 0;
                            trigger(&eng, term);
                        }
                    }
                }
                3 => {
                    state = 0;
                    if let Some(rest) = tr.strip_prefix("string \"") {
                        if let Some(val) = rest.strip_suffix('"') {
                            trigger(&eng, val.replace("\\\"", "\""));
                        }
                    }
                }
                _ => {}
            }
        }
        let _ = child.kill();
        let _ = child.wait();
    });
}

fn configure_runtime() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        // Cap glibc per-thread malloc arenas at 2 and lower mmap threshold to 64 KiB
        // so temporary buffers unmap immediately instead of fragmenting 64 MB arenas.
        libc::mallopt(-8 /* M_ARENA_MAX */, 2);
        libc::mallopt(-3 /* M_MMAP_THRESHOLD */, 65536);
    }

    // Force Qt Quick's threaded VSync render loop so QAnimationDriver runs locked to the
    // monitor's native high refresh rate (e.g. 144Hz / 165Hz / 240Hz).
    if env::var_os("QSG_RENDER_LOOP").is_none() {
        env::set_var("QSG_RENDER_LOOP", "threaded");
    }
}

fn acquire_single_instance_lock() -> Option<fs::File> {
    let lock_path = runtime_dir().join("dynais.lock");
    let file = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(lock_path)
        .ok()?;
    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc == 0 {
        Some(file)
    } else {
        None
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.get(1).is_some_and(|arg| arg == "--internal-gamescope-input") {
        let display = args.get(2).and_then(|arg| CString::new(arg.as_str()).ok());
        let pid = args.get(3).and_then(|arg| arg.parse::<u32>().ok());
        let code = match (display, pid) {
            (Some(display), Some(pid)) => unsafe { crate::ffi::qt_run_gamescope_input(display.as_ptr(), pid) },
            _ => 1,
        };
        std::process::exit(code);
    }
    if args.get(1).is_some_and(|arg| arg == CURSOR_PROBE_ARG) {
        if args.get(2).is_some_and(|arg| arg == "--stream") {
            proc_monitor::run_cursor_stream();
            return;
        }
        let pid = args.get(2).and_then(|arg| arg.parse().ok());
        let include_position = args.get(3).is_some_and(|arg| arg == "position");
        let sample = sample_cursor(pid, include_position);
        println!("{}", json!(sample));
        return;
    }
    if args.iter().any(|a| a == "--version" || a == "-v") {
        println!("dynais v{} (Rust Wayland/X11 Engine)", APP_VERSION);
        return;
    }
    if args.iter().any(|a| a == "--dump-fallback-qml") {
        print!("{}", include_str!(concat!(env!("OUT_DIR"), "/fallback.qml")));
        return;
    }

    let Some(instance_lock) = acquire_single_instance_lock() else {
        eprintln!("dynais zaten çalışıyor (tekil örnek kilidi aktif).");
        return;
    };

    if env::var_os("QML_DISABLE_DISK_CACHE").is_none() {
        env::set_var("QML_DISABLE_DISK_CACHE", "0");
    }

    let session_type = env::var("XDG_SESSION_TYPE").unwrap_or_default().to_lowercase();
    let current_desktop = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_lowercase();
    let force_xcb = env::var("DYNAIS_FORCE_XDG").unwrap_or_default() == "1"
        || env::var("DYNAIS_FORCE_XCB").unwrap_or_default() == "1";
    let is_non_layershell_de = [
        "gnome", "ubuntu", "cinnamon", "pantheon", "budgie", "deepin", "ukui", "unity",
    ]
    .iter()
    .any(|d| current_desktop.contains(d));

    let use_layer_shell = session_type == "wayland" && !is_non_layershell_de && !force_xcb;
    configure_runtime();
    if use_layer_shell {
        if env::var_os("QT_WAYLAND_SHELL_INTEGRATION").is_none() {
            env::set_var("QT_WAYLAND_SHELL_INTEGRATION", "layer-shell");
        }
    } else {
        env::remove_var("QT_WAYLAND_SHELL_INTEGRATION");
        if env::var_os("DISPLAY").is_none() {
            if let Ok(rd) = fs::read_dir("/tmp/.X11-unix") {
                let mut xs: Vec<String> = rd
                    .flatten()
                    .filter_map(|e| e.file_name().into_string().ok())
                    .filter(|s| s.starts_with('X') && s.len() > 1)
                    .collect();
                xs.sort();
                if let Some(first) = xs.first() {
                    env::set_var("DISPLAY", format!(":{}", &first[1..]));
                }
            }
        }
        let cur_qpa = env::var("QT_QPA_PLATFORM").unwrap_or_default();
        if cur_qpa != "offscreen" && env::var_os("DISPLAY").is_some() {
            env::set_var("QT_QPA_PLATFORM", "xcb");
        }
    }

    let engine = DynaisEngine::new();
    engine.state.lock().unwrap().use_layer_shell = use_layer_shell;
    let initial_json = engine.build_full_json();

    let c_args: Vec<CString> = args
        .iter()
        .filter_map(|a| CString::new(a.as_str()).ok())
        .collect();
    let mut c_argv: Vec<*mut c_char> = c_args.iter().map(|s| s.as_ptr() as *mut c_char).collect();
    let argc = c_argv.len() as c_int;
    let ver_c = CString::new(APP_VERSION).unwrap();

    let boxed_eng = Box::new(engine);
    let ctx_ptr = Box::into_raw(boxed_eng) as *mut c_void;

    let code = unsafe {
        qt_run_daemon_app(
            argc,
            c_argv.as_mut_ptr(),
            ver_c.as_ptr(),
            ctx_ptr,
            initial_json.as_ptr() as *const c_char,
            initial_json.len(),
            use_layer_shell,
            on_qt_app_ready,
        )
    };

    if code == 42 && use_layer_shell {
        drop(instance_lock);
        if let Ok(exe) = env::current_exe() {
            use std::os::unix::process::CommandExt;
            let _ = Command::new(exe)
                .args(&args[1..])
                .env("DYNAIS_FORCE_XCB", "1")
                .env("QT_QPA_PLATFORM", "xcb")
                .exec();
        }
    } else if code == 43 || code == 44 {
        drop(instance_lock);
        // Clean up child watchers (dbus-monitor, pactl) before replacing image under same PID
        if let Ok(tasks) = fs::read_dir("/proc/self/task") {
            for ent in tasks.flatten() {
                if let Ok(children) = fs::read_to_string(ent.path().join("children")) {
                    for tok in children.split_whitespace() {
                        if let Ok(pid) = tok.parse::<libc::pid_t>() {
                            if pid > 0 {
                                unsafe {
                                    libc::kill(pid, libc::SIGTERM);
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Ok(exe) = env::current_exe() {
            use std::os::unix::process::CommandExt;
            let mut cmd = Command::new(exe);
            cmd.args(&args[1..]);
            if code == 44 {
                cmd.env("DYNAIS_SOFTWARE", "1").env("QT_QUICK_BACKEND", "software");
            }
            let _ = cmd.exec();
        }
    }

    let de = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_ascii_lowercase();
    if !(de.contains("kde") || de.contains("plasma")) {
        set_native_notif_popups_suppressed(&de, false);
    }
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn config_watcher_ignores_temp_files_and_delivers_consecutive_batches() {
        use std::sync::mpsc;
        let dir = std::env::temp_dir().join(format!("dynais-watch-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let mut file = watch_config_dir(&dir).unwrap();
        let (tx, rx) = mpsc::channel();
        let worker = thread::spawn(move || {
            for _ in 0..2 {
                wait_for_config_change(&mut file).unwrap();
                tx.send(()).unwrap();
            }
        });
        let temp = dir.join(".config_toml_pending");
        fs::write(&temp, "first").unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_millis(180)), Err(mpsc::RecvTimeoutError::Timeout));
        fs::rename(temp, dir.join("config.toml")).unwrap();
        rx.recv_timeout(Duration::from_secs(2)).unwrap();
        fs::write(dir.join("shortcuts.json"), "[]").unwrap();
        rx.recv_timeout(Duration::from_secs(2)).unwrap();
        worker.join().unwrap();
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn test_all_95_qml_properties_and_fallback_qml() {
        let fb = include_str!(concat!(env!("OUT_DIR"), "/fallback.qml"));
        assert!(!fb.contains("LayerShell"));
        assert!(fb.contains("Qt.BypassWindowManagerHint"));

        let eng = DynaisEngine::new();
        let full_json = eng.build_full_json();
        let obj: serde_json::Map<String, Value> =
            serde_json::from_str(&full_json).expect("valid state json");

        let required_props = [
            "accentColor", "airplaneOn", "animDuration", "batCharging", "bgColor", "bgOpacity",
            "briPct", "btDevices", "btHideUnnamed", "btOn", "btScanning", "calDays",
            "calMonthTitle", "calSelectedDateText", "calSelectedEvents", "calWeekdayHeaders",
            "ccAppsSections", "ccAppsTileStyle", "ccAppsTiles", "ccControlsSections",
            "ccControlsTileStyle", "ccControlsTiles", "ccShortcutSize", "ccSubMenu", "ccTabOrder",
            "clock24h", "clockFontFamily", "clockFontUrl", "compactStatusText", "coverColor1",
            "coverColor2", "cursorPeek", "darkTheme", "defaultCcTab", "dndOn", "expandedBackTasks",
            "expandedShowClock", "fontSize", "fsCursorVisible", "fsCursorX", "fsCursorY",
            "fullscreenHidden", "hasMedia", "hasSystemStats", "hotspotOn", "hoverExpand",
            "idleHeight", "idleWidth", "isPlaying", "marginTop", "mediaCcClickMode", "mediaEffect",
            "mode", "mutedNotifApps", "netTotalText", "nightLightOn", "notifActions", "notifBody",
            "notifHistory", "notifIconUrl", "notifTitle", "playerIconUrl", "powerButtons",
            "powerCompact", "primaryTaskKind", "reduceMotion", "scaleFactor", "searchQuery",
            "searchResults", "searchWidth", "secondaryTasks", "shortcuts", "showBattery",
            "showShortcutLabels", "sliderIcon", "sliderPct", "sliderText", "taskList", "taskSort",
            "textColor", "todayDateStr", "tr", "trackArt", "trackArtist", "trackLenSec",
            "trackLenText", "trackPosText", "trackProgressRatio", "trackTitle", "volMuted",
            "volPct", "wifiNetworks", "wifiOn", "wifiPasswordSsid", "wifiScanning",
            "wifiSsid", "wifiSignalPct", "btConnectedCount", "btConnectedName", "btBatteryPct",
            "caffeineOn", "powerProfile", "showCcTileLabels", "ccBtnAnim", "ccBtnAnimSpeedMs",
            "displayOutputs", "displayScanning", "displayConfirmSec",
            "sudoPromptTitle", "sudoPromptSubtitle", "sudoPromptError", "sudoPromptBusy", "distroUpdateRunning", "osdStyle",
            "hotspotSsid", "hotspotPassword", "hotspotError", "hotspotBusy", "dndRemainingMin", "caffeineRemainingMin",
        ];
        for p in required_props {
            assert!(obj.contains_key(p), "Missing QML Bridge property in Rust engine: {}", p);
        }
    }

    #[test]
    fn test_search_edit_mode_tasks_and_proc_sampler() {
        let eng = DynaisEngine::new();

        // 1. Type-to-search math & app matching
        eng.handle_slot("setSearchQuery", &[json!("25 * 4 + 10")]);
        {
            let st = eng.state.lock().unwrap();
            assert_eq!(st.search_query, "25 * 4 + 10");
            assert_eq!(
                st.search_results[0].get("name").and_then(|v| v.as_str()),
                Some("= 110")
            );
        }
        eng.handle_slot("clearSearch", &[]);
        assert!(eng.state.lock().unwrap().search_query.is_empty());

        // 2. Transactional Control Center Edit Mode (modify -> cancel -> restored!)
        let orig_tiles = eng.state.lock().unwrap().cc_layout.controls_tiles.clone();
        eng.handle_slot("beginCcEdit", &[]);
        eng.handle_slot("moveCcTile", &[json!("controls"), json!(0), json!(1)]);
        assert_ne!(eng.state.lock().unwrap().cc_layout.controls_tiles, orig_tiles);
        eng.handle_slot("cancelCcEdit", &[]);
        assert_eq!(eng.state.lock().unwrap().cc_layout.controls_tiles, orig_tiles);

        // 3. Multi-task Dynamic Island cycling (2 media players + clock)
        {
            let mut st = eng.state.lock().unwrap();
            st.has_media = true;
            st.mode = "media_expanded".into();
            st.all_players = vec![
                crate::engine::MprisPlayer {
                    service: "org.mpris.MediaPlayer2.spotify".into(),
                    playing: true,
                    title: "Track 1".into(),
                    artist: "Artist 1".into(),
                    art_url: String::new(),
                    icon_url: String::new(),
                    track_id: String::new(),
                    len_sec: 180,
                    pos_sec: 42,
                    pos_fetched: true,
                    has_de: true,
                },
                crate::engine::MprisPlayer {
                    service: "org.mpris.MediaPlayer2.firefox".into(),
                    playing: false,
                    title: "Video 2".into(),
                    artist: "Channel 2".into(),
                    art_url: String::new(),
                    icon_url: String::new(),
                    track_id: String::new(),
                    len_sec: 300,
                    pos_sec: 10,
                    pos_fetched: true,
                    has_de: true,
                },
            ];
            st.primary_task_key = "org.mpris.MediaPlayer2.spotify".into();
            st.selected_service = "org.mpris.MediaPlayer2.spotify".into();
            st.task_queue = vec![
                "org.mpris.MediaPlayer2.spotify".into(),
                "org.mpris.MediaPlayer2.firefox".into(),
                "clock".into(),
            ];
        }
        eng.handle_slot("cycleTask", &[json!(-1)]);
        assert_eq!(
            eng.state.lock().unwrap().primary_task_key,
            "org.mpris.MediaPlayer2.firefox"
        );
        eng.handle_slot("cycleTask", &[json!(-1)]);
        assert_eq!(eng.state.lock().unwrap().primary_task_key, "clock");
        assert!(eng.state.lock().unwrap().expanded_show_clock);

        // 4. Native Rust /proc Task Manager two-pass CPU% sampling
        let mut sampler = crate::proc_monitor::TaskManagerSampler::default();
        let (rows1, _) = sampler.sample("cpu");
        assert!(!rows1.is_empty(), "Task Manager must find current user processes");
        std::thread::sleep(Duration::from_millis(60));
        let (rows2, _) = sampler.sample("mem");
        assert!(!rows2.is_empty());

        // 5. Verify display backend collects resolutions & refresh rates cleanly
        let displays = crate::display::collect_displays_json();
        if !displays.is_empty() {
            let res_arr = displays[0]
                .get("resolutions")
                .and_then(|v| v.as_array())
                .expect("resolutions array");
            assert!(!res_arr.is_empty());
        }
    }
}
