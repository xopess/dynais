//! Local slash commands. Only a result token crosses back from QML.
//! A query is never a shell command or an argument to a custom script.
use super::*;
use dynais_core::palette::BUILTINS;

// Keep absolute executable paths such as /usr/bin/foo in normal search.
pub(super) fn is_query(query: &str) -> bool {
    query
        .strip_prefix('/')
        .is_some_and(|s| !s.split_whitespace().next().unwrap_or("").contains('/'))
}

#[derive(Debug, PartialEq)]
enum Action {
    Power(&'static str),
    Radio(bool, Option<bool>),
    Quiet(bool, Option<i32>),
    Volume(i32),
    Brightness(i32),
    Countdown(i32),
    Start(i32),
    Mute,
    Settings,
    Clipboard,
    Shelf,
    Update,
    Tool(String,String),
    Terminate(String),
    Custom(String),
}

fn number(s: &str) -> Option<i32> {
    if !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

// Bare numbers denote minutes. DND and caffeine have one-minute precision.
fn duration(s: &str, minute_only: bool) -> Option<i32> {
    let (digits, multiplier) = match s.as_bytes().last()? {
        b'h' => (&s[..s.len() - 1], 3600),
        b'm' => (&s[..s.len() - 1], 60),
        b's' => (&s[..s.len() - 1], 1),
        _ => (s, 60),
    };
    let seconds = number(digits)?.checked_mul(multiplier)?;
    if !(1..=86400).contains(&seconds) || (minute_only && seconds % 60 != 0) {
        return None;
    }
    Some(if minute_only { seconds / 60 } else { seconds })
}

fn builtin(name: &str, arg: &str) -> Option<Action> {
    Some(match name {
        "timer" | "countdown" => Action::Countdown(duration(arg, false)?),
        "vol" | "bri" => {
            let n = number(arg).filter(|v| *v <= 100)?;
            if name == "vol" {
                Action::Volume(n)
            } else {
                Action::Brightness(n)
            }
        }
        "wifi" | "bt" => Action::Radio(
            name == "wifi",
            match arg {
                "on" => Some(true),
                "off" => Some(false),
                "" => None,
                _ => return None,
            },
        ),
        "dnd" | "caffeine" => Action::Quiet(
            name == "dnd",
            if arg.is_empty() {
                None
            } else {
                Some(duration(arg, true)?)
            },
        ),
        "kill"
            if !arg.is_empty()
                && arg.len() <= 128
                && !arg.starts_with('-')
                && arg
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_.+-".contains(&b)) =>
        {
            Action::Terminate(arg.to_owned())
        }
        "note" if arg.len()<=4096=>Action::Tool(name.into(),arg.into()),
        "shot"|"picker"|"qr" if arg.is_empty()=>Action::Tool(name.into(),String::new()),
        _ if !arg.is_empty() => return None,
        "pomo" => Action::Start(1),
        "stopwatch" => Action::Start(2),
        "mute" => Action::Mute,
        "shutdown" => Action::Power("poweroff"),
        "reboot" => Action::Power("reboot"),
        "suspend" => Action::Power("suspend"),
        "lock" => Action::Power("lock"),
        "logout" => Action::Power("logout"),
        "update" => Action::Update,
        "settings" => Action::Settings,
        "clip" => Action::Clipboard,
        "shelf" => Action::Shelf,
        _ => return None,
    })
}

// A translation key, a built-in icon, and a language-independent example.
fn labels(name: &str) -> (&'static str, &'static str, &'static str) {
    match name {
        "timer" | "countdown" => ("live_timer", "clock", "<30s | 5m | 1h>"),
        "pomo" => ("live_pomo", "clock", ""),
        "stopwatch" => ("live_watch", "clock", ""),
        "wifi" => ("wifi", "wifi", "[on | off]"),
        "bt" => ("bluetooth", "bluetooth", "[on | off]"),
        "dnd" => ("dnd", "dnd", "[15m | 1h]"),
        "caffeine" => ("caffeine", "caffeine", "[15m | 1h]"),
        "vol" => ("sec_volume", "volume", "<0–100>"),
        "bri" => ("sec_brightness", "brightness", "<0–100>"),
        "mute" => ("live_mute", "mute", ""),
        "shelf" => ("desk_shelf", "transfer", ""),
        "clip" => ("desk_clip", "clipboard", ""),
        "settings" => ("settings", "settings", ""),
        "kill" => ("end_task", "tasks", "<app>"),
        "update" => ("sudo_prompt_title", "update", ""),
        "lock" => ("lock", "lock", ""),
        "suspend" => ("suspend", "moon", ""),
        "shutdown" => ("poweroff", "power", ""),
        "reboot" => ("reboot", "reboot", ""),
        "logout" => ("logout", "back", ""),
        "note" => ("notes", "edit", "…"),
        "shot" => ("shot", "bt-camera", ""),
        "picker" => ("picker", "eye", ""),
        "qr" => ("qr", "widgets", ""),
        _ => ("run_cmd", "apps", ""),
    }
}

fn split(query: &str) -> (String, &str) {
    let text = query.trim_start().strip_prefix('/').unwrap_or("");
    let (name, arg) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    (name.to_ascii_lowercase(), arg.trim())
}

fn action(st: &DynaisState, name: &str, arg: &str) -> Option<(Action, bool)> {
    if let Some(entry) = st.cfg.slash_commands.iter().find(|e| e.name == name) {
        return arg
            .is_empty()
            .then(|| (Action::Custom(entry.command.clone()), entry.confirm));
    }
    let act = builtin(name, arg)?;
    let confirm = act == Action::Update
        || st.cfg.confirm_power_commands
            && matches!(
                act,
                Action::Power("poweroff" | "reboot" | "logout") | Action::Terminate(_)
            );
    Some((act, confirm))
}

pub(super) fn results(st: &DynaisState) -> Vec<Value> {
    if st.external_search {
        return vec![];
    }
    let (prefix, arg) = split(&st.search_query);
    let names = BUILTINS
        .iter()
        .copied()
        .chain(st.cfg.slash_commands.iter().map(|e| e.name.as_str()));
    let mut rows = vec![];
    for name in names {
        if name == "bri" && !st.controls_hardware().has_backlight { continue; }
        if !name.starts_with(&prefix) || (!arg.is_empty() && prefix != name) {
            continue;
        }
        let (key, icon, hint) = labels(name);
        let custom = st.cfg.slash_commands.iter().find(|e| e.name == name);
        let description = custom
            .map(|e| e.description.as_str())
            .filter(|s| !s.is_empty())
            .or_else(|| st.tr.get(key).map(String::as_str))
            .unwrap_or(name);
        let available = key != "slash_unavailable";
        let exact = prefix == name;
        let ready = exact && action(st, name, arg).is_some();
        let invalid = available && exact && !arg.is_empty() && !ready;
        let complete = format!("/{name}{}", if hint.is_empty() { "" } else { " " });
        let title = if hint.is_empty() || ready && !arg.is_empty() {
            format!("/{name}")
        } else {
            format!("/{name}  {hint}")
        };
        let cmd = if !available || invalid {
            String::new()
        } else {
            format!("__slash__:{}:{name}", st.search_generation)
        };
        rows.push(json!({
            "name":title, "sub":description, "sysIcon":icon, "symbol":custom.map(|e|&e.icon),
            "cmd":cmd, "slash":true, "complete":complete, "ready":ready, "invalid":invalid,
            "exact":exact, "actions":[],
        }));
    }
    if rows.is_empty() {
        rows.push(
            json!({"name":st.tr.get("no_matches"), "sub":"/", "sysIcon":"search",
            "cmd":"", "slash":true, "actions":[]}),
        );
    }
    rows.sort_by_key(|row| row["exact"] != true);
    rows
}

impl DynaisEngine {
    pub(super) fn execute_palette(self: &Arc<Self>, token: &str) {
        let act = {
            let mut st = self.state.state_guard();
            if st.external_search || !is_query(st.search_query.trim()) {
                return;
            }
            let Some(row) = st
                .search_results
                .iter()
                .find(|r| r["slash"] == true && r["cmd"] == token)
            else {
                return;
            };
            if row["ready"] != true {
                let Some(text) = row["complete"].as_str().map(str::to_owned) else {
                    return;
                };
                drop(st);
                self.update_search_query(Some(&text));
                return;
            }
            let (name, arg) = split(&st.search_query);
            let Some((act, ask)) = action(&st, &name, arg) else {
                return;
            };
            if ask && row["confirm"] != true {
                let mut confirm = row.clone();
                st.search_generation = st.search_generation.wrapping_add(1);
                confirm["cmd"] = json!(format!("__slash__:{}:confirm", st.search_generation));
                confirm["confirm"] = json!(true);
                confirm["complete"] = Value::Null;
                confirm["name"] = json!(st.tr.get("slash_confirm"));
                confirm["sub"] = json!(st.search_query.trim());
                st.search_results = vec![confirm];
                let patch = st.build_patch(SIG_SEARCH);
                drop(st);
                push_patch_to_qt(SIG_SEARCH, 0, &patch);
                return;
            }
            // Consume the token under the same lock used for validation.
            st.clear_search_results();
            st.search_forced = false;
            st.external_search = false;
            act
        };
        self.emit_groups(SIG_SEARCH | SIG_STATE, 0);
        stop_qt_timer(TIMER_CC_LEAVE);
        self.on_collapse_timeout();
        match act {
            Action::Power(op) => self.power_action(op),
            Action::Radio(true, target) => self.set_wifi_radio(target),
            Action::Radio(false, target) => self.set_bluetooth_radio(target),
            Action::Quiet(true, None) => self.toggle_dnd(),
            Action::Quiet(false, None) => self.toggle_caffeine(),
            Action::Quiet(true, Some(m)) => self.set_dnd_timer(m),
            Action::Quiet(false, Some(m)) => self.set_caffeine_timer(m),
            Action::Volume(v) => self.set_system_volume(v),
            Action::Brightness(v) => self.set_system_brightness(v),
            Action::Mute => self.toggle_mute(),
            Action::Countdown(s) => self.timer_action("countdown", s),
            Action::Start(i) => self.timer_action("startTab", i),
            Action::Settings => self.handle_slot("openGuiSettings", &[]),
            Action::Tool(panel,text)=>{
                self.open_cc_tab("apps");
                self.handle_slot("openSubMenu",&[json!(panel)]);
                if panel=="note"{ self.note("new",&text); }
            }
            Action::Clipboard => {
                self.open_cc_tab("apps");
                self.handle_slot("openSubMenu", &[json!("clipboard")]);
            }
            Action::Shelf => {
                self.state.state_guard().requested_cc_tab = "shelf".into();
                self.emit_groups(SIG_STATE | SIG_OPEN_TAB, 0);
            }
            Action::Custom(script) => {
                DESKTOP.run(move || spawn_isolated_argv(&["/bin/sh".into(), "-c".into(), script]))
            }
            Action::Update => {
                let eng = self.clone();
                DESKTOP.run(move || {
                    if eng.state.state_guard().cfg.island_sudo_prompt {
                        eng.open_sudo_update_prompt();
                    } else if let Ok(exe) = env::current_exe() {
                        for (term, flag) in [
                            ("konsole", "-e"),
                            ("gnome-terminal", "--"),
                            ("xfce4-terminal", "-x"),
                            ("foot", "-e"),
                            ("kitty", "-e"),
                            ("alacritty", "-e"),
                            ("xterm", "-e"),
                        ] {
                            if let Some(bin) = which_bin(term) {
                                spawn_isolated_argv(&[
                                    bin.to_string_lossy().into_owned(),
                                    flag.into(),
                                    exe.to_string_lossy().into_owned(),
                                    "--system-update".into(),
                                ]);
                                return;
                            }
                        }
                        eng.palette_error("/update");
                    }
                });
            }
            Action::Terminate(name) => {
                let eng = self.clone();
                DESKTOP.run(move || {
                    if !terminate_unique(&name) {
                        eng.palette_error(&format!("/kill {name}"));
                    }
                });
            }
        }
    }

    fn palette_error(&self, title: &str) {
        let text = self
            .state
            .state_guard()
            .tr
            .get("live_error")
            .cloned()
            .unwrap_or_default();
        self.show_internal_distro_notif(title, &text);
    }
}

// No pkill patterns, shell expansion or group signals. Match one executable
// owned by this user. A pidfd stays tied to that process even after PID reuse.
fn terminate_unique(name: &str) -> bool {
    use std::os::fd::{AsRawFd, FromRawFd};
    use std::os::unix::fs::MetadataExt;
    let Ok(entries) = fs::read_dir("/proc") else {
        return false;
    };
    let mut target = None;
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|s| s.parse::<i32>().ok())
        else {
            continue;
        };
        if pid <= 1 || pid as u32 == std::process::id() {
            continue;
        }
        let matches = || {
            entry
                .path()
                .metadata()
                .is_ok_and(|m| m.uid() == unsafe { libc::geteuid() })
                && fs::read_link(entry.path().join("exe"))
                    .is_ok_and(|p| p.file_name() == Some(name.as_ref()))
        };
        if !matches() {
            continue;
        }
        if target.is_some() {
            return false;
        }
        // SAFETY: pidfd_open returns a new descriptor on success and no pointer arguments.
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0u32) };
        if fd < 0 {
            return false;
        }
        let handle = unsafe { OwnedFd::from_raw_fd(fd as i32) };
        if !matches() {
            return false;
        }
        target = Some(handle);
    }
    target.is_some_and(|fd| unsafe {
        libc::syscall(
            libc::SYS_pidfd_send_signal,
            fd.as_raw_fd(),
            libc::SIGTERM,
            std::ptr::null::<libc::siginfo_t>(),
            0u32,
        ) == 0
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use dynais_core::palette::SlashCommand;

    #[test]
    fn strict_arguments_and_path_compatibility() {
        assert!(!is_query("/usr/bin/app --help"));
        assert!(is_query("/kill app"));
        assert_eq!(builtin("vol", "0"), Some(Action::Volume(0)));
        assert_eq!(builtin("bri", "100"), Some(Action::Brightness(100)));
        assert_eq!(builtin("timer", "90s"), Some(Action::Countdown(90)));
        assert_eq!(builtin("countdown", "2"), Some(Action::Countdown(120)));
        assert_eq!(builtin("dnd", "24h"), Some(Action::Quiet(true, Some(1440))));
        assert_eq!(
            builtin("bt", "off"),
            Some(Action::Radio(false, Some(false)))
        );
        assert_eq!(builtin("wifi", "on"), Some(Action::Radio(true, Some(true))));
        for (name, arg) in [
            ("kill", "--all"),
            ("kill", "a;echo"),
            ("kill", "a b"),
            ("timer", "0"),
            ("timer", "25h"),
            ("timer", "999999999999999h"),
            ("timer", "١m"),
            ("dnd", "30s"),
            ("wifi", "yes"),
            ("vol", "101"),
            ("bri", "-1"),
            ("logout", "1"),
            ("pomo", "%"),
            ("clip", "--help"),
        ] {
            assert_eq!(builtin(name, arg), None, "{name} {arg}");
        }
    }

    #[test]
    fn registry_has_labels_and_all_commands_are_available() {
        for (lang, _) in dynais_core::i18n::LANGUAGES {
            let tr = dynais_core::i18n::get_translations(lang);
            for &name in BUILTINS {
                let (label, _, _) = labels(name);
                assert_ne!(label, "run_cmd");
                assert!(
                    tr.get(label).is_some_and(|v| !v.is_empty()),
                    "{lang} {name} {label}"
                );
                let arg = match name {
                    "vol" | "bri" | "timer" | "countdown" => "42",
                    "kill" => "sample",
                    _ => "",
                };
                assert!(builtin(name,arg).is_some(),"{name}");
            }
        }
    }

    #[test]
    fn confirmation_is_local_and_bound_to_a_single_query() {
        let eng = DynaisEngine::new();
        let type_text = |text: &str| eng.handle_slot("setSearchQuery", &[json!(text)]);
        let first = || eng.state.state_guard().search_results[0].clone();
        {
            let mut st = eng.state.state_guard();
            st.cfg.confirm_power_commands = true;
            for name in ["kill", "reboot", "logout", "shutdown"] {
                let arg = if name == "kill" { "sample" } else { "" };
                assert!(action(&st, name, arg).unwrap().1);
            }
            st.cfg.confirm_power_commands = false;
            assert!(!action(&st, "shutdown", "").unwrap().1);
            assert!(action(&st, "update", "").unwrap().1);
            st.cfg.slash_commands = vec![SlashCommand {
                name: "demo".into(),
                icon: "★".into(),
                description: "Example".into(),
                command: "true".into(),
                confirm: true,
            }];
        }
        type_text("/dem");
        let partial = first();
        assert_eq!(partial["ready"], false);
        eng.execute_search_result(partial["cmd"].as_str().unwrap());
        let ready = first();
        assert_eq!(ready["ready"], true);
        assert!(!ready.as_object().unwrap().contains_key("command"));
        eng.execute_search_result(ready["cmd"].as_str().unwrap());
        let confirm = first();
        assert_eq!(confirm["confirm"], true);
        assert_ne!(confirm["cmd"], ready["cmd"]);
        eng.execute_search_result(ready["cmd"].as_str().unwrap());
        assert_eq!(first(), confirm);
        type_text("/demo extra");
        assert_eq!(first()["cmd"], "");
        eng.execute_search_result(confirm["cmd"].as_str().unwrap());
        assert_eq!(eng.state.state_guard().search_query, "/demo extra");
        type_text("/unknown");
        assert_eq!(first()["cmd"], "");
        eng.open_search_popup("/demo");
        assert!(eng.state.state_guard().search_results.is_empty());
        eng.execute_search_result(confirm["cmd"].as_str().unwrap());
        assert!(eng.state.state_guard().external_search);
    }
}
