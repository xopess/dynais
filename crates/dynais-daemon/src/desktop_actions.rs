use dynais_core::desktop::which_bin;
use std::{
    env,
    process::{Command, Stdio},
};

fn logout_command(
    de: &str,
    hypr: bool,
    sway: bool,
    niri: bool,
) -> Option<(&'static str, &'static [&'static str])> {
    if de.contains("kde") || de.contains("plasma") {
        Some((
            "gdbus",
            &[
                "call",
                "--session",
                "--dest",
                "org.kde.Shutdown",
                "--object-path",
                "/Shutdown",
                "--method",
                "org.kde.Shutdown.logout",
            ],
        ))
    } else if de.contains("xfce") {
        Some(("xfce4-session-logout", &["--logout"]))
    } else if de.contains("cinnamon") {
        Some(("cinnamon-session-quit", &["--logout", "--no-prompt"]))
    } else if de.contains("mate") {
        Some(("mate-session-save", &["--logout"]))
    } else if de.contains("gnome") || de.contains("budgie") || de.contains("unity") {
        Some(("gnome-session-quit", &["--logout", "--no-prompt"]))
    } else if de.contains("i3") {
        Some(("i3-msg", &["exit"]))
    } else if de.contains("openbox") {
        Some(("openbox", &["--exit"]))
    } else if hypr && (de.contains("hyprland") || !sway && !niri) {
        Some(("hyprctl", &["dispatch", "exit"]))
    } else if sway && (de.contains("sway") || !niri && !hypr) {
        Some(("swaymsg", &["exit"]))
    } else if niri && (de.contains("niri") || !hypr && !sway) {
        Some(("niri", &["msg", "action", "quit", "--skip-confirmation"]))
    } else {
        None
    }
}

pub fn session_socket(name: &str) -> Option<std::os::unix::net::UnixStream> {
    let path = std::path::PathBuf::from(env::var_os(name)?);
    if !path.is_absolute() {
        return None;
    }
    connect(&path)
}

fn connect(path: &std::path::Path) -> Option<std::os::unix::net::UnixStream> {
    let socket = std::os::unix::net::UnixStream::connect(path).ok()?;
    dynais_core::ipc::verify(&socket).ok()?;
    Some(socket)
}

pub fn hypr_socket(events: bool) -> Option<std::os::unix::net::UnixStream> {
    let id = env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    if id.is_empty() || id == "." || id == ".." || id.contains('/') {
        return None;
    }
    let file = if events {
        ".socket2.sock"
    } else {
        ".socket.sock"
    };
    let runtime = env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from);
    runtime
        .into_iter()
        .chain([std::path::PathBuf::from("/tmp")])
        .filter(|dir| dir.is_absolute())
        .find_map(|dir| connect(&dir.join("hypr").join(&id).join(file)))
}

pub fn power(action: &str) {
    // Use the session's own authorization policy. Never elevate or retry a denied action.
    let (program, args) = match action {
        "lock" if which_bin("loginctl").is_some() => ("loginctl", vec!["lock-session"]),
        "lock" => ("xdg-screensaver", vec!["lock"]),
        "poweroff" | "reboot" | "suspend" if std::path::Path::new("/run/systemd/system").is_dir()
            && which_bin("systemctl").is_some() => ("systemctl", vec![action]),
        "poweroff" | "reboot" | "suspend" if which_bin("loginctl").is_some() =>
            ("loginctl", vec![action]),
        "poweroff" | "reboot" => (action, Vec::new()),
        "suspend" => ("zzz", Vec::new()),
        _ => return,
    };
    if let Some(binary) = which_bin(program) {
        let _ = Command::new(binary).args(args).stdin(Stdio::null()).status();
    }
}

pub fn logout(de: &str) {
    let choice = logout_command(
        de,
        hypr_socket(false).is_some(),
        session_socket("SWAYSOCK").is_some(),
        session_socket("NIRI_SOCKET").is_some(),
    );
    let session = env::var("XDG_SESSION_ID").unwrap_or_default();
    let mut command = match choice {
        Some((bin, args)) => {
            let mut command = Command::new(bin);
            command.args(args);
            command
        }
        None if !session.is_empty()
            && session
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_') =>
        {
            let mut command = Command::new("loginctl");
            command.args(["terminate-session", &session]);
            command
        }
        None => return,
    };
    let _ = command.stdout(Stdio::null()).stderr(Stdio::null()).status();
}

const NIGHT: [&str; 6] = [
    "--file",
    "kwinrc",
    "--group",
    "NightColor",
    "--key",
    "Active",
];

pub fn read_night_light() -> Option<bool> {
    let tool = which_bin("kreadconfig6").or_else(|| which_bin("kreadconfig5"))?;
    let result = Command::new(tool)
        .args(NIGHT)
        .args(["--default", "false"])
        .output()
        .ok()?;
    if !result.status.success() {
        return None;
    }
    String::from_utf8_lossy(&result.stdout).trim().parse().ok()
}

pub fn set_night_light(enabled: bool) -> bool {
    let Some(tool) = which_bin("kwriteconfig6").or_else(|| which_bin("kwriteconfig5")) else {
        return false;
    };
    let ok = Command::new(tool)
        .args(NIGHT)
        .args([
            "--type",
            "bool",
            "--notify",
            if enabled { "true" } else { "false" },
        ])
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        // Older KWin versions do not subscribe to KConfig notifications.
        unsafe {
            crate::ffi::qt_kde_reconfigure();
        }
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logout_targets_the_session() {
        for (de, program) in [
            ("xfce", "xfce4-session-logout"),
            ("x-cinnamon", "cinnamon-session-quit"),
            ("mate", "mate-session-save"),
        ] {
            assert_eq!(logout_command(de, true, true, true).unwrap().0, program);
        }
        assert!(logout_command("hyprland", false, false, false).is_none());
        assert_eq!(logout_command("", false, true, false).unwrap().0, "swaymsg");
        assert_eq!(logout_command("", false, false, true).unwrap().0, "niri");
        assert_eq!(
            logout_command("hyprland", true, false, false).unwrap().0,
            "hyprctl"
        );
    }
}
