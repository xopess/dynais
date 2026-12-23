//! One owner serializes all reversible changes to the login session.
use crate::{ffi::*, is_proc_running};
use dynais_core::desktop::which_bin;
use std::{
    process::{Child, Command, Stdio},
    sync::{mpsc, Mutex, OnceLock},
    thread,
};

#[derive(Clone, Copy, Default)]
struct Wants {
    watcher: bool,
    dnd: bool,
    awake: bool,
    stop: bool,
}
impl Wants {
    fn suppress(self) -> bool {
        !self.stop && (self.watcher || self.dnd)
    }
}
static WANTS: Mutex<Wants> = Mutex::new(Wants {
    watcher: false,
    dnd: false,
    awake: false,
    stop: false,
});
static WAKE: OnceLock<mpsc::SyncSender<()>> = OnceLock::new();
static OWNER: Mutex<Option<thread::JoinHandle<()>>> = Mutex::new(None);
fn change(edit: impl FnOnce(&mut Wants)) {
    edit(&mut WANTS.lock().unwrap_or_else(|e| e.into_inner()));
    if let Some(tx) = WAKE.get() {
        let _ = tx.try_send(());
    }
}
pub fn watcher(on: bool) {
    change(|w| w.watcher = on);
}
pub fn dnd(on: bool) {
    change(|w| w.dnd = on);
}
pub fn awake(on: bool) {
    change(|w| w.awake = on);
}
pub fn stop() {
    change(|w| w.stop = true);
    let handle = OWNER.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(handle) = handle {
        let _ = handle.join();
    }
}
fn run(program: &str, args: &[&str]) -> Option<String> {
    let path = which_bin(program)?;
    let mut cmd = if let Some(timeout) = which_bin("timeout") {
        let mut c = Command::new(timeout);
        c.args(["-k", "1", "2"]).arg(path);
        c
    } else {
        Command::new(path)
    };
    let out = cmd
        .env("LC_ALL", "C")
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}
#[derive(Debug, Clone, Copy)]
enum Backend {
    G(&'static str, &'static str, bool),
    Xfce,
    Dunst,
    Mako,
    Sway,
}
impl Backend {
    // Only a known provider and a verified login session can own a rollback.
    // The journal contains no executable name, command, or user data.
    fn journal(self) -> Option<(std::path::PathBuf, String)> {
        let id = std::env::var("XDG_SESSION_ID").ok()?;
        if id.is_empty() {
            return None;
        }
        let boot = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?;
        let label = match self {
            Self::G(schema, ..) => schema,
            Self::Xfce => "xfce",
            Self::Dunst => "dunst",
            Self::Mako => "mako",
            Self::Sway => "swaync",
        };
        let path = dynais_core::ipc::runtime()
            .ok()?
            .join(format!("dynais-restore-{label}"));
        Some((path, format!("{} {id}", boot.trim())))
    }
    fn candidates(de: &str) -> Vec<Self> {
        let mut all = vec![];
        if ["gnome", "unity", "budgie", "cosmic"]
            .iter()
            .any(|s| de.contains(s))
        {
            all.push(Self::G(
                "org.gnome.desktop.notifications",
                "show-banners",
                false,
            ));
        }
        if de.contains("cinnamon") {
            all.push(Self::G(
                "org.cinnamon.desktop.notifications",
                "display-notifications",
                false,
            ));
        }
        if de.contains("mate") {
            all.push(Self::G(
                "org.mate.NotificationDaemon",
                "do-not-disturb",
                true,
            ));
        }
        if de.contains("xfce") {
            all.push(Self::Xfce);
        }
        for (name, tool, kind) in [
            ("dunst", "dunstctl", Self::Dunst),
            ("mako", "makoctl", Self::Mako),
            ("swaync", "swaync-client", Self::Sway),
        ] {
            if which_bin(tool).is_some() && is_proc_running(name) {
                all.push(kind);
            }
        }
        all
    }
    fn read(self) -> Option<bool> {
        let s = match self {
            Self::G(schema, key, value) => {
                return Some(
                    run("gsettings", &["get", schema, key])?
                        .parse::<bool>()
                        .ok()?
                        == value,
                )
            }
            Self::Xfce => run(
                "xfconf-query",
                &["-c", "xfce4-notifyd", "-p", "/do-not-disturb"],
            )?,
            Self::Dunst => run("dunstctl", &["is-paused"])?,
            Self::Mako => {
                return Some(
                    run("makoctl", &["mode"])?
                        .split_whitespace()
                        .any(|x| x == "do-not-disturb"),
                )
            }
            Self::Sway => run("swaync-client", &["-D"])?,
        };
        s.parse().ok()
    }
    fn set(self, on: bool) -> bool {
        self.write_with(on, |tool, args| run(tool, args).is_some())
    }
    fn write_with(self, on: bool, send: impl FnOnce(&str, &[&str]) -> bool) -> bool {
        let flag = if on { "true" } else { "false" };
        match self {
            Self::G(schema, key, value) => send(
                "gsettings",
                &[
                    "set",
                    schema,
                    key,
                    if value == on { "true" } else { "false" },
                ],
            ),
            Self::Xfce => send(
                "xfconf-query",
                &["-c", "xfce4-notifyd", "-p", "/do-not-disturb", "-s", flag],
            ),
            Self::Dunst => send("dunstctl", &["set-paused", flag]),
            Self::Mako => send(
                "makoctl",
                &["mode", if on { "-a" } else { "-r" }, "do-not-disturb"],
            ),
            Self::Sway => send("swaync-client", &[if on { "-dn" } else { "-df" }]),
        }
    }
}
fn xstate() -> Option<(u32, bool)> {
    let text = run("xset", &["q"])?;
    let seconds = text
        .split_once("timeout:")?
        .1
        .split_whitespace()
        .next()?
        .parse()
        .ok()?;
    Some((seconds, text.contains("DPMS is Enabled")))
}
#[derive(Default)]
struct Owner {
    changed: Vec<Backend>,
    cookie: u32,
    saver: u32,
    fd: Option<std::os::fd::OwnedFd>,
    inhibitor: Option<Child>,
    x: Option<(u32, bool)>,
}
impl Owner {
    fn suppress(&mut self, de: &str) {
        let mut native = false;
        for b in Backend::candidates(de) {
            let journal = b.journal();
            let saved = journal
                .as_ref()
                .is_some_and(|(path, id)| std::fs::read_to_string(path).ok().as_ref() == Some(id));
            match b.read() {
                Some(true) => {
                    if saved {
                        self.changed.push(b);
                    }
                    native = true;
                }
                Some(false) if b.set(true) => {
                    if let Some((path, id)) = journal {
                        let _ = dynais_core::config::replace_config_file(&path, id.as_bytes());
                    }
                    self.changed.push(b);
                    native = true;
                }
                _ => {}
            }
        }
        if !native {
            self.cookie = unsafe { qt_notif_inhibit(true, 0, c"DynaIS".as_ptr()) };
        }
    }
    fn restore(&mut self) {
        for b in self.changed.drain(..) {
            let restored = match b.read() {
                Some(true) => b.set(false),
                Some(false) => true,
                None => false,
            };
            if restored {
                if let Some((path, _)) = b.journal() {
                    let _ = std::fs::remove_file(path);
                }
            }
        }
        if self.cookie != 0 {
            unsafe {
                qt_notif_inhibit(false, self.cookie, std::ptr::null());
            }
            self.cookie = 0;
        }
    }
    fn keep_awake(&mut self) {
        self.saver = unsafe { qt_screensaver_inhibit(true, 0) };
        if self.saver != 0 {
            return;
        }
        use std::os::fd::FromRawFd;
        let fd = unsafe { qt_idle_inhibitor() };
        if fd >= 0 {
            self.fd = Some(unsafe { std::os::fd::OwnedFd::from_raw_fd(fd) });
            if std::env::var_os("WAYLAND_DISPLAY").is_some() {
                return;
            }
        } else if let (Some(cmd), Some(cat)) = (which_bin("systemd-inhibit"), which_bin("cat")) {
            self.inhibitor = Command::new(cmd)
                .args([
                    "--what=idle:sleep",
                    "--who=DynaIS",
                    "--why=DynaIS Keep Awake",
                ])
                .arg(cat)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .ok();
        }
        if std::env::var_os("WAYLAND_DISPLAY").is_none() {
            if let Some(old) = xstate() {
                if run("xset", &["s", "off", "-dpms"]).is_some() {
                    self.x = Some(old);
                }
            }
        }
    }
    fn release(&mut self) {
        self.fd.take();
        if self.saver != 0 {
            unsafe {
                qt_screensaver_inhibit(false, self.saver);
            }
            self.saver = 0;
        }
        if let Some(mut child) = self.inhibitor.take() {
            drop(child.stdin.take());
            let _ = child.wait();
        }
        if let Some((seconds, dpms)) = self.x.take() {
            let Some((current, enabled)) = xstate() else {
                return;
            };
            if current == 0 && seconds != 0 {
                run("xset", &["s", &seconds.to_string()]);
            }
            if !enabled && dpms {
                run("xset", &["+dpms"]);
            }
        }
    }
}
impl Drop for Owner {
    fn drop(&mut self) {
        self.release();
        self.restore();
    }
}
pub fn start(de: String) {
    let (tx, rx) = mpsc::sync_channel(1);
    if WAKE.set(tx).is_err() {
        return;
    }
    *OWNER.lock().unwrap_or_else(|e| e.into_inner()) = Some(thread::spawn(move || {
        let mut owner = Owner::default();
        let mut was = Wants::default();
        while rx.recv().is_ok() {
            let now = *WANTS.lock().unwrap_or_else(|e| e.into_inner());
            if now.stop {
                break;
            }
            if now.suppress() != was.suppress() {
                if now.suppress() {
                    owner.suppress(&de)
                } else {
                    owner.restore()
                }
            }
            if now.awake != was.awake {
                if now.awake {
                    owner.keep_awake()
                } else {
                    owner.release()
                }
            }
            was = now;
        }
    }));
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn providers_use_explicit_set_and_restore_commands() {
        for (backend, expected) in [
            (
                Backend::G("org.gnome.desktop.notifications", "show-banners", false),
                [
                    "gsettings set org.gnome.desktop.notifications show-banners false",
                    "gsettings set org.gnome.desktop.notifications show-banners true",
                ],
            ),
            (
                Backend::G(
                    "org.cinnamon.desktop.notifications",
                    "display-notifications",
                    false,
                ),
                [
                    "gsettings set org.cinnamon.desktop.notifications display-notifications false",
                    "gsettings set org.cinnamon.desktop.notifications display-notifications true",
                ],
            ),
            (
                Backend::G("org.mate.NotificationDaemon", "do-not-disturb", true),
                [
                    "gsettings set org.mate.NotificationDaemon do-not-disturb true",
                    "gsettings set org.mate.NotificationDaemon do-not-disturb false",
                ],
            ),
            (
                Backend::Xfce,
                [
                    "xfconf-query -c xfce4-notifyd -p /do-not-disturb -s true",
                    "xfconf-query -c xfce4-notifyd -p /do-not-disturb -s false",
                ],
            ),
            (
                Backend::Dunst,
                ["dunstctl set-paused true", "dunstctl set-paused false"],
            ),
            (
                Backend::Mako,
                [
                    "makoctl mode -a do-not-disturb",
                    "makoctl mode -r do-not-disturb",
                ],
            ),
            (Backend::Sway, ["swaync-client -dn", "swaync-client -df"]),
        ] {
            let mut calls = Vec::new();
            let mut old = Wants::default();
            for (watcher, dnd, stop) in [
                (true, false, false),
                (true, true, false),
                (true, false, false),
                (true, false, true),
            ] {
                let now = Wants {
                    watcher,
                    dnd,
                    stop,
                    ..Default::default()
                };
                if now.suppress() != old.suppress() {
                    backend.write_with(now.suppress(), |program, args| {
                        calls.push(format!("{program} {}", args.join(" ")));
                        true
                    });
                }
                if !stop {
                    assert_eq!(calls.len(), 1);
                }
                old = now;
            }
            assert_eq!(calls, expected);
        }
    }

    #[test]
    fn dnd_off_preserves_watcher_suppression() {
        let mut state = Wants {
            watcher: true,
            dnd: true,
            ..Default::default()
        };
        state.dnd = false;
        assert!(state.suppress());
        state.watcher = false;
        assert!(!state.suppress());
        state.dnd = true;
        assert!(state.suppress());
        state.stop = true;
        assert!(!state.suppress());
    }
}
