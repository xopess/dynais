use dynais_core::{ipc,boundary::{self,StateLock}};
mod update_schedule;
mod desktop_actions;
mod compositor_events;
mod niri;
mod distro_update;
mod network;
mod notifications;
mod session;
mod display;
mod engine;
mod ffi;
mod proc_monitor;
mod progress;
mod progress_proc;
mod lyrics;
mod activities;
mod cards;

use serde_json::{json, Value};
use std::env;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::fs;
use std::io::{self, BufRead, BufReader, Read};
use std::os::unix::io::{AsRawFd, FromRawFd};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use dynais_core::config::{config_dir, runtime_dir, socket_path};
use dynais_core::desktop::which_bin;
use dynais_core::updater::{check_github_update, install_github_update};
use dynais_core::{APP_DISPLAY_VERSION, APP_VERSION, DEFAULT_GITHUB_REPO};

use crate::engine::{get_system_volume, DynaisEngine};
use crate::ffi::{qt_kde_register_notif_watcher, qt_run_daemon_app};
extern "C" { fn qt_restart_daemon(); }
use crate::proc_monitor::{sample_cursor, CURSOR_PROBE_ARG};

#[no_mangle]
/// # Safety
/// Non-null pointers must be live for this call. Text arguments are NUL-terminated.
/// The context, if present, is borrowed from the matching boxed Arc in main.
pub unsafe extern "C" fn rust_dynais_on_slot(
    rust_ctx: *mut c_void,
    method_utf8: *const c_char,
    args_json_utf8: *const c_char,
) {
    boundary::callback(|| {
        if rust_ctx.is_null() || method_utf8.is_null() {
            return;
        }
        let eng = unsafe { &*(rust_ctx as *const Arc<DynaisEngine>) };
        let method = unsafe { CStr::from_ptr(method_utf8) }.to_string_lossy();
        let args: Vec<Value> = if !args_json_utf8.is_null() {
            let s = unsafe { CStr::from_ptr(args_json_utf8) }.to_string_lossy();
            match serde_json::from_str(&s) { Ok(v)=>v,Err(_)=>return }
        } else {
            Vec::new()
        };
        eng.handle_slot(&method, &args);
    });
}

#[no_mangle]
/// # Safety
/// Non-null pointers must be live for this call. Text arguments are NUL-terminated.
/// The context, if present, is borrowed from the matching boxed Arc in main.
pub unsafe extern "C" fn rust_dynais_on_timer(rust_ctx: *mut c_void, timer_id: c_int) {
    boundary::callback(|| {
        if rust_ctx.is_null() {
            return;
        }
        let eng = unsafe { &*(rust_ctx as *const Arc<DynaisEngine>) };
        eng.handle_timer(timer_id);
    });
}

/// # Safety
/// Non-null pointers must be live for this call. Text arguments are NUL-terminated.
/// The context, if present, is borrowed from the matching boxed Arc in main.
unsafe extern "C" fn on_qt_app_ready(rust_ctx: *mut c_void) {
    boundary::callback(|| {
        if rust_ctx.is_null() {
            return;
        }
        let eng = unsafe { &*(rust_ctx as *const Arc<DynaisEngine>) };
        session::start(eng.current_desktop.clone());
        eng.on_qt_ready();
        progress::start(eng.clone());

        cards::start();
        start_ipc_server(Arc::clone(eng));
        start_inotify_config_watcher(Arc::clone(eng));
        start_volume_watcher(Arc::clone(eng));
        start_power_watcher(Arc::clone(eng));
        start_notification_watcher(Arc::clone(eng));
        update_schedule::start(Arc::clone(eng));
        let need_krunner_mon = {
            let st = eng.state.state_guard();
            let de = eng.current_desktop.as_str();
            (de.contains("kde") || de.contains("plasma"))
                && st.cfg.desktop_type_search
                && !st.cfg.suppress_de_search
        };
        if need_krunner_mon {
            start_desktop_krunner_watcher(Arc::clone(eng));
        }
        if eng.current_desktop.contains("gnome") {
            thread::spawn(install_gnome_bridge);
        }
    });
}

// Install resources only. GNOME Shell owns the user's enabled/disabled lists.
fn install_gnome_bridge() {
    let data = env::var_os("XDG_DATA_HOME").filter(|s| !s.is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| dynais_core::config::home_dir().join(".local/share"));
    let dir = data.join("gnome-shell/extensions/dynais-bridge@dynais.dev");
    if let Err(e) = sync_gnome_bridge(&dir) {
        eprintln!("DynaIS GNOME bridge installation failed: {e}");
    }
}

fn sync_gnome_bridge(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    for (name, contents) in [
        ("extension.js", include_str!("../gnome/dynais-bridge@dynais.dev/extension.js")),
        ("metadata.json", include_str!("../gnome/dynais-bridge@dynais.dev/metadata.json")),
    ] {
        let file = dir.join(name);
        if fs::read(&file).ok().as_deref() != Some(contents.as_bytes()) {
            dynais_core::config::replace_config_file(&file, contents.as_bytes())?;
        }
    }
    Ok(())
}

static LISTENER:std::sync::OnceLock<UnixListener>=std::sync::OnceLock::new();
fn start_ipc_server(eng:Arc<DynaisEngine>){
    let Some(listener)=LISTENER.get().and_then(|v|v.try_clone().ok()) else{return;};
    let id=format!("{} {}",APP_VERSION,SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos());
    let handle=thread::spawn(move||ipc::serve_with_watches(listener,|line|{
        let parts:Vec<&str>=if !line.contains('\t') && line.contains(' '){line.splitn(3,' ').collect()}else{line.split('\t').collect()};
        let parts = if parts.first() == Some(&"PREVIEW") {
            let id = *parts.get(1)?;
            if id.len() != 64 || !id.bytes().all(|c| c.is_ascii_hexdigit())
                || !matches!(*parts.get(2)?, "VOLUME" | "BRIGHTNESS" | "BATTERY" |
                    "NOTIFY" | "DND_GLOW" | "PROGRESS_PREVIEW" | "TOGGLE")
                || !eng.reload_revision(Some(id)) {
                return None;
            }
            &parts[2..]
        } else {
            &parts[..]
        };
        let cmd=parts.first()?.to_ascii_uppercase();
        let a=parts.get(1).copied().unwrap_or("");
        let b=parts.get(2).copied().unwrap_or("");
        match (cmd.as_str(),parts.len()){
            ("ACTIVITY",_) if a=="1"=>return activities::handle(&parts[2..]),
            ("WIDGET_FEED",5) if a=="1"=>return cards::feed(b,parts[3],parts[4]),
            ("WIDGETS_RELOAD",1)=>cards::reload(),
            ("PING",1)=>return Some("PONG".into()),
            ("VERSION",1)=>return Some(id.clone()),
            ("RESTART",1)=>{},
            ("PROGRESS_PREVIEW",1)=>progress::preview(),
            ("OPEN_SUDO_UPDATE",1)=>return Some(eng.open_sudo_update_prompt().into()),
            ("VOLUME"|"BRIGHTNESS",2)|("BATTERY",3) if a.parse::<u16>().is_ok_and(|n|n<=150)=>eng.handle_ipc_command(&cmd.to_ascii_lowercase(),a,b),
            ("TOGGLE",1)|("DND_GLOW",1..=3)|("SEARCH",1..=2)|("NOTIFY",3)=>eng.handle_ipc_command(&cmd.to_ascii_lowercase(),a,b),
            ("OPEN_TAB",2) if matches!(a,"controls"|"calendar"|"tasks"|"apps"|"notifications"|"widgets")=>eng.handle_ipc_command("open_tab",a,b),
            _=>return None
        }
        Some("OK".into())
    },||unsafe{qt_restart_daemon()},|event| {
        use ipc::WatchResult::*;
        let (kind, code) = match event.result {
            None => (0, 0),
            Some(Exit(code)) => (1, code),
            Some(Signal(sig)) => (2, sig),
            Some(Failed(code)) => (3, code),
            Some(Lost) => (4, 0),
        };
        // The receiving side takes a bounded copy before queueing to Qt.
        unsafe { ffi::qt_watch_event(event.id, event.name.as_ptr(), event.name.len(), kind, code, event.elapsed_ms) };
    }));
    SESSION_WORKERS.state_guard().push(handle);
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
        if event.mask & libc::IN_Q_OVERFLOW != 0 || name == b"config.toml" || name == b"shortcuts.json" || name==b"cc_layout.json" {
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
    if !dynais_core::hardware::hardware().has_battery { return; }
    session_worker(move || {
        let mut last = crate::proc_monitor::read_battery_power_state();
        let mut changed = || {
            let next = crate::proc_monitor::read_battery_power_state();
            if let (Some((_, old)), Some((pct, plugged))) = (last, next) {
                if old != plugged {eng.show_battery_osd(pct, plugged);}
            }
            last = next;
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
            let mut events = WatchInput(unsafe {fs::File::from_raw_fd(nl_fd)});
            let mut buf = [0u8; 4096];
            loop {
                match events.read(&mut buf) {
                    Ok(0) => return,
                    Ok(n) if buf[..n].split(|&b| b == 0).any(|v|v==b"SUBSYSTEM=power_supply") => {
                        // Let AC/online and BAT/status settle after this uevent.
                        thread::sleep(Duration::from_millis(120));
                        changed();
                    }
                    Ok(_) => {}
                    Err(e) if e.kind()==io::ErrorKind::Interrupted => continue,
                    Err(e) if e.raw_os_error()==Some(libc::ENOBUFS) => changed(),
                    Err(_) => break,
                }
            }
        }
        // Sandboxes may deny netlink. Subscribe once to UPower changes and
        // use the same aggregate as the control center, even after hotplug.
        let Some(tool) = which_bin("upower") else {return};
        let Ok(mut child) = Command::new(tool).arg("--monitor").stdout(Stdio::piped())
            .stderr(Stdio::null()).spawn() else {return};
        if let Some(stdout) = child.stdout.take() {
            let mut reader = BufReader::new(WatchInput(stdout));
            let mut line = Vec::new();
            while reader.by_ref().take(4096).read_until(b'\n',&mut line).is_ok_and(|n|n!=0) {
                changed();
                line.clear();
            }
        }
        let _ = child.kill();
        let _ = child.wait();
    });
}

fn start_volume_watcher(eng: Arc<DynaisEngine>) {
    session_worker(move || {
        let Some(pactl) = which_bin("pactl") else { return };
        let mut last_val = get_system_volume();
        let mut retry_ms = 2000;
        // Re-spawn `pactl subscribe` whenever it exits (pipewire-pulse restart, suspend/resume,
        // audio server reconnect) so volume OSD never silently dies in long-running sessions.
        loop {
            let started = Instant::now();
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
                    eng.capture_action("refresh", "");
                    // Resync after (re)connect in case volume changed while disconnected.
                    let cur = get_system_volume();
                    if cur != last_val {
                        last_val = cur;
                    }
                    let mut reader = BufReader::new(WatchInput(stdout));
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
                                    let st = eng.state.state_guard();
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
                        if line.contains(" on sink-input ") {eng.mixer_event();}
                        if line.contains(" on source-output ") || line.contains(" on source #") {
                            eng.capture_action("refresh", "");
                        }
                        if line.contains("'change'") && (line.contains("sink") || line.contains("server")) {
                            deadline.get_or_insert_with(|| Instant::now() + Duration::from_millis(30));
                        }
                    }
                }
                let _ = child.kill();
                let _ = child.wait();
            }
            eng.capture_action("disconnect", "");
            let mut wake=libc::pollfd{fd:boundary::stop_fd(),events:libc::POLLIN,revents:0};
            // Avoid a permanent fork storm on ALSA-only hosts with pactl
            // installed. A live subscription resets the reconnect delay.
            if started.elapsed() >= Duration::from_secs(2) {retry_ms = 2000;}
            if unsafe{libc::poll(&mut wake,1,retry_ms)}!=0{break;}
            retry_ms=(retry_ms*2).min(30000);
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

static SESSION_WORKERS: std::sync::Mutex<Vec<thread::JoinHandle<()>>> =
    std::sync::Mutex::new(Vec::new());

fn session_worker(f: impl FnOnce() + Send + 'static) {
    SESSION_WORKERS.state_guard().push(thread::spawn(f));
}

// The stop event remains readable until exec or exit, waking every subscriber.
struct WatchInput<R>(R);
impl<R: AsRawFd> AsRawFd for WatchInput<R> {
    fn as_raw_fd(&self) -> i32 {
        self.0.as_raw_fd()
    }
}
impl<R: AsRawFd + Read> Read for WatchInput<R> {
    fn read(&mut self,buf:&mut [u8])->io::Result<usize>{
        let mut fds=[self.as_raw_fd(),boundary::stop_fd()].map(|fd|libc::pollfd{fd,events:libc::POLLIN,revents:0});
        if unsafe{libc::poll(fds.as_mut_ptr(),2,-1)}<0{return Err(io::Error::last_os_error());}
        if fds[1].revents!=0{return Ok(0);}
        self.0.read(buf)
    }
}
#[no_mangle]
extern "C" fn rust_shutdown() {
    boundary::request_shutdown();
    let workers = std::mem::take(&mut *SESSION_WORKERS.state_guard());
    for worker in workers {
        let _ = worker.join();
    }
    activities::clear();
    let _ = std::panic::catch_unwind(session::stop);
    let _ = std::panic::catch_unwind(progress::stop);
}

fn start_notification_watcher(eng: Arc<DynaisEngine>) {
    session_worker(move || {
        let mut names = [0 as c_char; 512];
        let registered = unsafe { qt_kde_register_notif_watcher(names.as_mut_ptr(), names.len()) };
        let watch = if registered {
            unsafe { CStr::from_ptr(names.as_ptr()) }
                .to_str()
                .ok()
                .and_then(|s| s.split_once(' '))
        } else {
            None
        };
        let Some(dbus_mon) = which_bin("dbus-monitor") else {
            return;
        };
        let match_expr = if watch.is_some() {
            "type='method_call',interface='org.kde.NotificationWatcher',member='Notify'"
        } else {
            "type='method_call',interface='org.freedesktop.Notifications',member='Notify'"
        };
        let Ok(mut child) = ({
            let mut c = Command::new(dbus_mon);
            c.env("LC_ALL", "C")
                .args(["--session", "--binary", match_expr])
                .arg("type='method_call',interface='org.freedesktop.portal.Notification',member='AddNotification'")
                .arg("type='method_call',interface='org.freedesktop.portal.Notification',member='RemoveNotification'")
                .arg("type='method_call',interface='org.gtk.Notifications',member='AddNotification',arg0='org.gnome.Shell.Extensions.GSConnect'")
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
        let mut reader = BufReader::new(WatchInput(stdout));
        let mut frame = Vec::new();
        let mut live = false;
        while notifications::read_frame(&mut reader, &mut frame).is_ok() {
            if !live {
                session::watcher(true);
                live = true;
            }
            if let Some((owner, device, call)) = notifications::phone_event(&frame) {
                // The Qt bridge copies these bounded slices before returning.
                unsafe { ffi::qt_phone_event(owner.as_ptr(), owner.len(), device.as_ptr(), device.len(), call) };
            } else if let Some(p)=notifications::portal(&frame) {
                eng.portal_notification(p);
            } else if let Some(n) = notifications::decode(&frame, watch) {
                if !n.app.eq_ignore_ascii_case("dynais") {
                    let has_default = n.actions.iter().any(|(k,_)| *k=="default");
                    let actions = n.actions.iter().filter(|(k,l)| *k!="default" && !l.is_empty())
                        .map(|(k,l)|json!({"key":k,"label":l})).collect();
                    eng.handle_external_notification(engine::Notification{
                        dbus_id:n.id,app_name:n.app.into(),app_icon:n.icon.into(),
                        title:n.title.into(),body:n.text.into(),actions,desktop_entry:n.desktop.into(),has_default
                    });
                }
            }
            if frame.capacity() > 131072 {
                frame = Vec::new();
            }
        }
        eng.state.state_guard().notif_dbus_id = 0;
        session::watcher(false);
        let _ = child.kill();
        let _ = child.wait();
    });
}

fn start_desktop_krunner_watcher(eng: Arc<DynaisEngine>) {
    let Some(dbus_mon) = which_bin("dbus-monitor") else {
        return;
    };
    session_worker(move || {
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
        let reader = BufReader::new(WatchInput(stdout));
        // 0 = idle, 1 = await ActivateAction name ("Query"), 2 = await variant string term, 3 = await /App query string
        let mut state: u8 = 0;

        let trigger = |eng: &Arc<DynaisEngine>, term: String| {
            let (enabled, suppress) = {
                let st = eng.state.state_guard();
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

    // Keep threaded VSync on hardware. Qt's threaded software renderer can
    // wait for a frame after the window is gone during Wayland shutdown.
    if env::var_os("QSG_RENDER_LOOP").is_none() {
        let software = env::var_os("DYNAIS_SOFTWARE").is_some()
            || env::var("QT_QUICK_BACKEND").as_deref() == Ok("software");
        env::set_var("QSG_RENDER_LOOP", if software { "basic" } else { "threaded" });
    }
}

fn main() {
    let args: Vec<String> = env::args_os()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    if args.get(1).is_some_and(|a| a == "--apply-signed-update") {
        let cfg = dynais_core::config::load_config();
        if !cfg.auto_update || cfg.github_repo != DEFAULT_GITHUB_REPO {
            return;
        }
        let result = check_github_update(&cfg.github_repo, APP_VERSION).and_then(|r| {
            if !r.has_update {
                return Ok(());
            }
            let sc = dynais_core::config::load_shortcuts_raw();
            install_github_update(&r, &cfg, &sc, true).map(|_| ())
        });
        if let Err(e) = result {
            let _ = ipc::request(&socket_path(), &format!("NOTIFY\tDynaIS\t{e}"));
            eprintln!("{e}");
        }
        return;
    }
    if args.get(1).is_some_and(|arg| arg == "--system-update") {
        if let Err(e) = distro_update::terminal_update() {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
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
        println!("dynais {} (Rust Wayland/X11 Engine)", APP_DISPLAY_VERSION);
        return;
    }
    if args.iter().any(|a| a == "--dump-fallback-qml") {
        print!("{}", include_str!(concat!(env!("OUT_DIR"), "/fallback.qml")));
        return;
    }

    // Capture before the updater can atomically replace the original executable.
    let restart_exe = env::current_exe().ok();
    let Ok(instance_lock) = ipc::lock(&runtime_dir().join("dynais.lock")) else {
        eprintln!("dynais zaten çalışıyor (tekil örnek kilidi aktif).");
        return;
    };

    if env::var_os("QML_DISABLE_DISK_CACHE").is_none() {
        env::set_var("QML_DISABLE_DISK_CACHE", "0");
    }

    let session_type = env::var("XDG_SESSION_TYPE").unwrap_or_default().to_lowercase();
    let current_desktop = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_lowercase();
    let standard_window = env::var("DYNAIS_FORCE_XDG").unwrap_or_default() == "1"
        || env::var("DYNAIS_FORCE_XCB").unwrap_or_default() == "1";
    let is_non_layershell_de = [
        "gnome", "ubuntu", "cinnamon", "pantheon", "budgie", "deepin", "ukui", "unity",
    ]
    .iter()
    .any(|d| current_desktop.contains(d));

    let use_layer_shell = session_type == "wayland" && !is_non_layershell_de && !standard_window;
    let render_loop_override = env::var_os("QSG_RENDER_LOOP").is_some();
    configure_runtime();
    if use_layer_shell {
        if env::var_os("QT_WAYLAND_SHELL_INTEGRATION").is_none() {
            env::set_var("QT_WAYLAND_SHELL_INTEGRATION", "layer-shell");
        }
    } else {
        env::remove_var("QT_WAYLAND_SHELL_INTEGRATION");
        let cur_qpa = env::var("QT_QPA_PLATFORM").unwrap_or_default();
        if cur_qpa != "offscreen" && env::var_os("DISPLAY").is_some() && (session_type!="wayland" || env::var_os("DYNAIS_FORCE_XCB").is_some() || is_non_layershell_de && env::var_os("DYNAIS_FORCE_XDG").is_none()) {
            env::set_var("QT_QPA_PLATFORM", if session_type=="wayland" {"xcb;wayland"} else {"xcb"});
        }
    }

    let Ok(listener) = ipc::bind(&socket_path()) else {
        eprintln!("Cannot bind private DynaIS socket");
        return;
    };
    if LISTENER.set(listener).is_err() {
        return;
    }
    let Ok(wake) = boundary::shutdown_fd() else {
        return;
    };
    let engine = DynaisEngine::new();
    engine.restore_timing();
    engine.state.state_guard().use_layer_shell = use_layer_shell;
    let mut initial_json = engine.build_full_json();

    let Ok(mut qt_args) = boundary::QtArgs::new() else {
        return;
    };
    let ver_c = CString::new(APP_DISPLAY_VERSION).unwrap();

    let mut boxed = Box::new(engine);
    let ctx_ptr = std::ptr::from_mut(&mut *boxed).cast::<c_void>();
    let code = unsafe {
        qt_run_daemon_app(
            qt_args.argc,
            qt_args.argv.as_mut_ptr(),
            ver_c.as_ptr(),
            ctx_ptr,
            boundary::InitialJson::borrow(&mut initial_json),
            use_layer_shell,
            wake,
            on_qt_app_ready,
        )
    };

    engine::work::finish();
    drop(boxed);
    let _ = fs::remove_file(socket_path());
    let code = if boundary::failed() { 1 } else { code };
    if code == 42 && use_layer_shell {
        drop(instance_lock);
        if let Ok(exe) = env::current_exe() {
            use std::os::unix::process::CommandExt;
            let mut cmd = Command::new(exe);
            if !render_loop_override {
                cmd.env_remove("QSG_RENDER_LOOP");
            }
            cmd.args(&args[1..]).env("DYNAIS_FORCE_XDG", "1");
            if env::var_os("DISPLAY").is_some() {
                cmd.env("DYNAIS_FORCE_XCB", "1")
                    .env("QT_QPA_PLATFORM", "xcb");
            } else {
                cmd.env("QT_QPA_PLATFORM", "wayland");
            }
            let _ = cmd.exec();
        }
    } else if code == 43 || code == 44 {
        drop(instance_lock);
        let launch = dynais_core::config::bin_dir().join("dynais");
        if let Some(mut exe) = restart_exe {
            use std::os::unix::process::CommandExt;
            if exe.starts_with(dynais_core::config::bin_dir().join(".dynais-releases"))
                || exe == launch
            {
                exe = launch;
            }
            let mut cmd = Command::new(exe);
            cmd.args(&args[1..]);
            if !render_loop_override {
                cmd.env_remove("QSG_RENDER_LOOP");
            }
            if code == 44 {
                cmd.env("DYNAIS_SOFTWARE", "1").env("QT_QUICK_BACKEND", "software");
            }
            let _ = cmd.exec();
        }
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
    fn test_qml_properties_and_fallback_qml() {
        let fb = include_str!(concat!(env!("OUT_DIR"), "/fallback.qml"));
        assert!(!fb.contains("LayerShell"));
        assert!(fb.contains("Qt.BypassWindowManagerHint"));

        let eng = DynaisEngine::new();
        let full_json = eng.build_full_json();
        let obj: serde_json::Map<String, Value> =
            serde_json::from_str(&full_json).expect("valid state json");

        let required_props = [
            "accentColor",
            "airplaneOn",
            "animDuration",
            "batCharging",
            "bgColor",
            "bgOpacity",
            "briPct",
            "btDevices",
            "btHideUnnamed",
            "btOn",
            "btScanning",
            "calDays",
            "calMonthTitle",
            "calSelectedDateText",
            "calSelectedEvents",
            "calWeekdayHeaders",
            "ccAppsSections",
            "ccAppsTileStyle",
            "ccAppsTiles",
            "ccControlsSections",
            "ccControlsTileStyle",
            "ccControlsTiles",
            "ccIconNavigation",
            "ccShortcutSize",
            "ccSubMenu",
            "ccTabOrder",
            "clock24h",
            "clockFontFamily",
            "clockFontUrl",
            "compactStatusText",
            "coverColor1",
            "coverColor2",
            "cursorPeek",
            "darkTheme",
            "defaultCcTab",
            "dndOn",
            "expandedBackTasks",
            "expandedShowClock",
            "fontSize",
            "fsCursorVisible",
            "fsCursorX",
            "fsCursorY",
            "fullscreenHidden",
            "hasMedia",
            "hasSystemStats",
            "hotspotOn",
            "hoverExpand",
            "hoverTypeSearch",
            "islandStyle",
            "spectrumOptions",
            "idleHeight",
            "idleWidth",
            "isPlaying",
            "marginTop",
            "mediaCcClickMode",
            "mediaEffect",
            "mode",
            "mutedNotifApps",
            "netTotalText",
            "gpuText",
            "nightLightOn",
            "notifActions",
            "notifBody",
            "notifHistory",
            "notifIconUrl",
            "notifTitle",
            "playerIconUrl",
            "powerButtons",
            "powerCompact",
            "primaryTaskKind",
            "autoTheme",
            "gameMode",
            "reduceMotion",
            "scaleFactor",
            "searchQuery",
            "searchFocusAllowed",
            "searchResults",
            "searchWidth",
            "secondaryTasks",
            "shortcuts",
            "showBattery",
            "showShortcutLabels",
            "sliderIcon",
            "sliderPct",
            "sliderText",
            "taskList",
            "taskSort",
            "textColor",
            "todayDateStr",
            "tr",
            "trackArt",
            "trackArtist",
            "trackLenSec",
            "trackLenText",
            "trackPosText",
            "trackProgressRatio",
            "trackTitle",
            "volMuted",
            "volPct",
            "wifiNetworks",
            "wifiOn",
            "wifiPasswordSsid",
            "wifiScanning",
            "wifiSsid",
            "wifiSignalPct",
            "btConnectedCount",
            "btConnectedName",
            "btBatteryPct",
            "caffeineOn",
            "powerProfile",
            "showCcTileLabels",
            "ccBtnAnim",
            "ccBtnAnimSpeedMs",
            "displayOutputs",
            "monitorProfiles",
            "displayScanning",
            "displayConfirmSec",
            "osdStyle",
            "hotspotSsid",
            "hotspotError",
            "hotspotBusy",
            "dndRemainingMin",
            "caffeineRemainingMin",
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
            let st = eng.state.state_guard();
            assert_eq!(st.search_query, "25 * 4 + 10");
            assert_eq!(
                st.search_results[0].get("name").and_then(|v| v.as_str()),
                Some("= 110")
            );
        }
        eng.handle_slot("clearSearch", &[]);
        assert!(eng.state.state_guard().search_query.is_empty());

        // 2. Transactional Control Center Edit Mode (modify -> cancel -> restored!)
        let orig_tiles = eng.state.state_guard().cc_layout.controls_tiles.clone();
        eng.handle_slot("beginCcEdit", &[]);
        eng.handle_slot("moveCcTile", &[json!("controls"), json!(0), json!(1)]);
        assert_ne!(eng.state.state_guard().cc_layout.controls_tiles, orig_tiles);
        eng.handle_slot("cancelCcEdit", &[]);
        assert_eq!(eng.state.state_guard().cc_layout.controls_tiles, orig_tiles);

        // 3. Multi-task Dynamic Island cycling (2 media players + clock)
        {
            let mut st = eng.state.state_guard();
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
                    album: String::new(),
                    pos_us: 0,
                    stamp: 0,
                    rate: 1.0,
                    pos_fetched: true,
                    owner: String::new(),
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
                    album: String::new(),
                    pos_us: 0,
                    stamp: 0,
                    rate: 1.0,
                    pos_fetched: true,
                    owner: String::new(),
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
            eng.state.state_guard().primary_task_key,
            "org.mpris.MediaPlayer2.firefox"
        );
        eng.handle_slot("cycleTask", &[json!(-1)]);
        assert_eq!(eng.state.state_guard().primary_task_key, "clock");
        assert!(eng.state.state_guard().expanded_show_clock);

        // 4. Native Rust /proc Task Manager two-pass CPU% sampling
        let mut sampler = crate::proc_monitor::TaskManagerSampler::default();
        let (rows1, _,_) = sampler.sample("cpu", "en","");
        assert!(!rows1.is_empty(), "Task Manager must find current user processes");
        std::thread::sleep(Duration::from_millis(60));
        let (rows2, _,_) = sampler.sample("mem", "en","");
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
