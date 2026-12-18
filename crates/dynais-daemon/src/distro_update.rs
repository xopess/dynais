use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use dynais_core::desktop::which_bin;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistroUpdatePlan {
    pub distro_label: String,
    pub program: String,
    pub args: Vec<String>,
    pub needs_sudo: bool,
}

#[derive(Debug, Default, Clone)]
struct OsReleaseInfo {
    name: String,
    id: String,
    id_like: String,
}

fn parse_os_release(content: &str) -> OsReleaseInfo {
    let mut info = OsReleaseInfo::default();
    let mut pretty = String::new();
    for line in content.lines() {
        let line = line.trim();
        let Some((k, v)) = line.split_once('=') else { continue };
        let val = v.trim().trim_matches('"').trim_matches('\'').to_string();
        match k.trim() {
            "PRETTY_NAME" => pretty = val,
            "NAME" => info.name = val,
            "ID" => info.id = val.to_lowercase(),
            "ID_LIKE" => info.id_like = val.to_lowercase(),
            _ => {}
        }
    }
    if info.name.is_empty() {
        info.name = pretty;
    } else if !pretty.is_empty() && info.name.eq_ignore_ascii_case("linux") {
        info.name = pretty;
    }
    if info.name.is_empty() {
        info.name = "Linux".to_string();
    }
    info
}

fn read_os_release() -> OsReleaseInfo {
    fs::read_to_string("/etc/os-release")
        .or_else(|_| fs::read_to_string("/usr/lib/os-release"))
        .map(|s| parse_os_release(&s))
        .unwrap_or_else(|_| OsReleaseInfo {
            name: "Linux".into(),
            id: String::new(),
            id_like: String::new(),
        })
}

fn build_plan_with<F>(os: &OsReleaseInfo, mut find_bin: F) -> Option<DistroUpdatePlan>
where
    F: FnMut(&str) -> Option<String>,
{
    let distro = os.name.trim();
    let id_all = format!("{} {}", os.id, os.id_like);

    if let Some(pacman) = find_bin("pacman") {
        return Some(DistroUpdatePlan {
            distro_label: format!("{distro} (pacman)"),
            program: pacman,
            args: vec!["-Syu".into(), "--noconfirm".into()],
            needs_sudo: true,
        });
    }
    if let Some(apt_get) = find_bin("apt-get") {
        let sh = find_bin("sh").unwrap_or_else(|| "/bin/sh".into());
        let script = format!(
            "DEBIAN_FRONTEND=noninteractive NEEDRESTART_MODE=a '{apt}' update && \
             DEBIAN_FRONTEND=noninteractive NEEDRESTART_MODE=a '{apt}' -y \
             -o Dpkg::Options::=\"--force-confdef\" -o Dpkg::Options::=\"--force-confold\" full-upgrade",
            apt = apt_get.replace('\'', "'\\''")
        );
        return Some(DistroUpdatePlan {
            distro_label: format!("{distro} (apt)"),
            program: sh,
            args: vec!["-c".into(), script],
            needs_sudo: true,
        });
    }
    if let Some(dnf5) = find_bin("dnf5") {
        return Some(DistroUpdatePlan {
            distro_label: format!("{distro} (dnf5)"),
            program: dnf5,
            args: vec!["upgrade".into(), "-y".into(), "--refresh".into()],
            needs_sudo: true,
        });
    }
    if let Some(dnf) = find_bin("dnf") {
        return Some(DistroUpdatePlan {
            distro_label: format!("{distro} (dnf)"),
            program: dnf,
            args: vec!["upgrade".into(), "-y".into(), "--refresh".into()],
            needs_sudo: true,
        });
    }
    if let Some(zypper) = find_bin("zypper") {
        let sub = if id_all.contains("tumbleweed")
            || id_all.contains("slowroll")
            || distro.to_lowercase().contains("tumbleweed")
            || distro.to_lowercase().contains("slowroll")
        {
            "dup"
        } else {
            "up"
        };
        return Some(DistroUpdatePlan {
            distro_label: format!("{distro} (zypper)"),
            program: zypper,
            args: vec![
                "--non-interactive".into(),
                sub.into(),
                "--auto-agree-with-licenses".into(),
            ],
            needs_sudo: true,
        });
    }
    if let Some(xbps) = find_bin("xbps-install") {
        return Some(DistroUpdatePlan {
            distro_label: format!("{distro} (xbps)"),
            program: xbps,
            args: vec!["-Suy".into()],
            needs_sudo: true,
        });
    }
    if let Some(apk) = find_bin("apk") {
        return Some(DistroUpdatePlan {
            distro_label: format!("{distro} (apk)"),
            program: apk,
            args: vec!["upgrade".into(), "--available".into(), "--no-interactive".into()],
            needs_sudo: true,
        });
    }
    if let Some(eopkg) = find_bin("eopkg") {
        return Some(DistroUpdatePlan {
            distro_label: format!("{distro} (eopkg)"),
            program: eopkg,
            args: vec!["upgrade".into(), "-y".into()],
            needs_sudo: true,
        });
    }
    if let Some(nixos) = find_bin("nixos-rebuild") {
        return Some(DistroUpdatePlan {
            distro_label: format!("{distro} (nixos-rebuild)"),
            program: nixos,
            args: vec!["switch".into(), "--upgrade".into()],
            needs_sudo: true,
        });
    }
    if let Some(ostree) = find_bin("rpm-ostree") {
        return Some(DistroUpdatePlan {
            distro_label: format!("{distro} (rpm-ostree)"),
            program: ostree,
            args: vec!["upgrade".into()],
            needs_sudo: false,
        });
    }
    None
}

pub fn detect_distro_update_plan() -> Option<DistroUpdatePlan> {
    let os = read_os_release();
    let mut plan = build_plan_with(&os, |b| {
        which_bin(b).map(|p| p.to_string_lossy().into_owned())
    })?;
    if unsafe { libc::geteuid() } == 0 {
        plan.needs_sudo = false;
    }
    Some(plan)
}

pub fn is_system_update_notification(
    app_name: &str,
    desktop_entry: &str,
    title: &str,
    body: &str,
) -> bool {
    let app = app_name.trim().to_lowercase();
    let de = desktop_entry.trim().to_lowercase();
    let ti = title.trim().to_lowercase();
    let bo = body.trim().to_lowercase();
    let combined = format!("{app} {de} {ti} {bo}");

    // Never intercept DynaIS's own notifications or third-party desktop app self-updaters.
    if app.contains("dynais") || de.contains("dynais") {
        return false;
    }
    for non_sys in [
        "discord", "steam", "spotify", "firefox", "chromium", "chrome", "brave", "vivaldi",
        "vscode", "code-oss", "telegram", "slack", "obs", "blender", "lutris", "heroic",
    ] {
        if app.contains(non_sys) || de.contains(non_sys) {
            return false;
        }
    }

    // Do not intercept completed/failed status notifications.
    for finished in [
        "up to date",
        "up-to-date",
        "sisteminiz güncel",
        "sistem güncel.",
        "her şey güncel",
        "zaten güncel",
        "güncellendi",
        "tamamlandı",
        "başarıyla",
        "completed",
        "finished",
        "successfully updated",
        "update failed",
        "güncelleme başarısız",
        "no updates",
        "güncelleme yok",
    ] {
        if ti.contains(finished) || bo.contains(finished) {
            return false;
        }
    }

    const DEDICATED_NOTIFIERS: &[&str] = &[
        "cachy-update",
        "cachyos-update",
        "arch-update",
        "eos-update",
        "garuda-update",
        "manjaro-update",
        "update-notifier",
        "update-manager",
        "mintupdate",
        "discovernotifier",
        "org.kde.discover.notifier",
        "pk-update-icon",
        "dnf-automatic",
        "checkupdates",
        "opensuse-updater",
    ];
    if DEDICATED_NOTIFIERS
        .iter()
        .any(|k| app.contains(k) || de.contains(k) || ti.contains(k))
    {
        return true;
    }

    let mentions_update = combined.contains("update")
        || combined.contains("upgrade")
        || combined.contains("güncelle")
        || combined.contains("aktualisier")
        || combined.contains("mise à jour")
        || combined.contains("actualizaci");

    const STORE_AND_DISTRO_APPS: &[&str] = &[
        "cachyos",
        "discover",
        "org.kde.discover",
        "plasma-discover",
        "gnome-software",
        "org.gnome.software",
        "pamac",
        "octopi",
        "bauh",
        "dnfdragora",
        "packagekit",
        "apper",
        "yast",
        "pop-shop",
        "cosmic-store",
        "pacman",
        "yay",
        "paru",
        "apt",
        "dnf",
        "zypper",
        "xbps",
        "apk",
        "plasma_workspace",
    ];
    if mentions_update
        && STORE_AND_DISTRO_APPS
            .iter()
            .any(|k| app.contains(k) || de.contains(k))
    {
        return true;
    }

    const STRONG_PHRASES: &[&str] = &[
        "system update",
        "system updates",
        "updates available",
        "update available",
        "packages can be upgraded",
        "package updates",
        "pending updates",
        "cachyos update",
        "arch linux update",
        "sistem güncelleme",
        "güncelleme mevcut",
        "güncellemeler mevcut",
        "güncelleme var",
        "güncellenebilir paket",
        "paket güncelleme",
    ];
    STRONG_PHRASES.iter().any(|p| ti.contains(p) || bo.contains(p))
}

pub fn is_update_action(action_key: &str, action_label: &str) -> bool {
    let key = action_key.trim().to_lowercase();
    let lbl = action_label.trim().to_lowercase();

    for reject in [
        "dismiss", "cancel", "later", "ignore", "close", "skip", "settings", "configure",
        "changelog", "details", "kapat", "iptal", "sonra", "ertele", "yoksay", "ayarlar",
        "ayrıntı", "detay", "hayır", "no",
    ] {
        if key == reject || key.contains(reject) || lbl == reject || lbl.contains(reject) {
            return false;
        }
    }

    if key == "default" || key.is_empty() {
        return true;
    }

    for accept in [
        "update", "upgrade", "install", "apply", "run", "now", "yes", "ok", "start",
        "güncelle", "yükle", "kur", "şimdi", "evet", "tamam", "başlat", "action",
    ] {
        if key.contains(accept) || lbl.contains(accept) {
            return true;
        }
    }

    // Numeric action keys like "0" / "1" used by notify-send / kdialog when not rejected above.
    key.chars().all(|c| c.is_ascii_digit())
}

pub fn verify_sudo_password(password: &str) -> Result<(), &'static str> {
    let sudo = which_bin("sudo").ok_or("sudo_not_found")?;
    let mut child = Command::new(sudo)
        .env("LC_ALL", "C")
        .env_remove("SUDO_ASKPASS")
        .args(["-S", "-k", "-p", "", "-v"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "sudo_not_found")?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = writeln!(stdin, "{password}");
        let _ = stdin.flush();
    }
    let status = child.wait().map_err(|_| "sudo_wrong_password")?;
    if status.success() {
        Ok(())
    } else {
        Err("sudo_wrong_password")
    }
}

fn update_log_path() -> PathBuf {
    if let Ok(rt) = env::var("XDG_RUNTIME_DIR") {
        if !rt.trim().is_empty() {
            return PathBuf::from(rt).join("dynais-distro-update.log");
        }
    }
    let uid = unsafe { libc::geteuid() };
    PathBuf::from(format!("/tmp/dynais-distro-update-{uid}.log"))
}

fn read_last_error_line(log_path: &PathBuf) -> String {
    let Ok(text) = fs::read_to_string(log_path) else {
        return String::new();
    };
    text.lines()
        .rev()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("===") && !l.starts_with("[sudo]"))
        .unwrap_or("")
        .chars()
        .take(140)
        .collect()
}

pub fn run_background_update(plan: &DistroUpdatePlan, password: &str) -> Result<(), String> {
    let log_path = update_log_path();
    let log_file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .mode(0o600)
        .open(&log_path)
        .map_err(|e| format!("Log error: {e}"))?;
    let stderr_file = log_file
        .try_clone()
        .map_err(|e| format!("Log clone error: {e}"))?;

    let mut cmd = if plan.needs_sudo {
        let sudo = which_bin("sudo").ok_or_else(|| "sudo not found".to_string())?;
        let mut c = Command::new(sudo);
        c.env("LC_ALL", "C")
            .env_remove("SUDO_ASKPASS")
            .args(["-S", "-k", "-p", "", "--", &plan.program])
            .args(&plan.args)
            .stdin(Stdio::piped());
        c
    } else {
        let mut c = Command::new(&plan.program);
        c.env("LC_ALL", "C")
            .args(&plan.args)
            .stdin(Stdio::null());
        c
    };

    cmd.stdout(Stdio::from(log_file))
        .stderr(Stdio::from(stderr_file));

    let mut child = cmd.spawn().map_err(|e| format!("Spawn error: {e}"))?;
    if plan.needs_sudo {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = writeln!(stdin, "{password}");
            let _ = stdin.flush();
        }
    }

    let status = child.wait().map_err(|e| format!("Wait error: {e}"))?;
    if !status.success() {
        let detail = read_last_error_line(&log_path);
        return Err(if detail.is_empty() {
            format!("Exit code {}", status.code().unwrap_or(-1))
        } else {
            detail
        });
    }

    // Best-effort Flatpak update if flatpak is installed (user/system non-interactive).
    if let Some(flatpak) = which_bin("flatpak") {
        if let Ok(fp_log) = OpenOptions::new().create(true).append(true).open(&log_path) {
            if let Ok(fp_err) = fp_log.try_clone() {
                let _ = Command::new(flatpak)
                    .env("LC_ALL", "C")
                    .args(["update", "-y", "--noninteractive"])
                    .stdin(Stdio::null())
                    .stdout(Stdio::from(fp_log))
                    .stderr(Stdio::from(fp_err))
                    .status();
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_cachyos_and_other_distro_update_notifications() {
        assert!(is_system_update_notification(
            "cachy-update",
            "cachy-update",
            "CachyOS Update",
            "12 packages available"
        ));
        assert!(is_system_update_notification(
            "Discover",
            "org.kde.discover.notifier",
            "Updates available",
            "5 packages can be upgraded"
        ));
        assert!(is_system_update_notification(
            "GNOME Software",
            "org.gnome.Software",
            "Yazılım Güncellemeleri Mevcut",
            "3 güncelleme mevcut"
        ));
        assert!(is_system_update_notification(
            "notify-send",
            "",
            "Sistem Güncellemesi",
            "14 güncellenebilir paket"
        ));
        // Reject own notifications & third-party app updates & finished messages
        assert!(!is_system_update_notification(
            "DynaIS",
            "dev.dynais.Overlay",
            "System Updated",
            "All packages updated"
        ));
        assert!(!is_system_update_notification(
            "Discord",
            "discord",
            "Update available",
            "Restart Discord to update"
        ));
        assert!(!is_system_update_notification(
            "cachy-update",
            "cachy-update",
            "CachyOS Update",
            "System is up to date"
        ));
    }

    #[test]
    fn filters_update_vs_dismiss_actions() {
        assert!(is_update_action("default", ""));
        assert!(is_update_action("update", "Update"));
        assert!(is_update_action("0", "Güncelle"));
        assert!(is_update_action("upgrade", "Install Updates"));
        assert!(!is_update_action("dismiss", "Kapat"));
        assert!(!is_update_action("later", "Remind me later"));
        assert!(!is_update_action("settings", "Ayarlar"));
    }

    #[test]
    fn builds_non_interactive_plans_across_distros() {
        let cachy = parse_os_release("NAME=\"CachyOS Linux\"\nID=cachyos\nID_LIKE=arch\n");
        let p = build_plan_with(&cachy, |b| (b == "pacman").then(|| "/usr/bin/pacman".into())).unwrap();
        assert_eq!(p.distro_label, "CachyOS Linux (pacman)");
        assert_eq!(p.args, vec!["-Syu", "--noconfirm"]);

        let ubuntu = parse_os_release("NAME=\"Ubuntu\"\nID=ubuntu\nID_LIKE=debian\n");
        let p = build_plan_with(&ubuntu, |b| match b {
            "apt-get" => Some("/usr/bin/apt-get".into()),
            "sh" => Some("/bin/sh".into()),
            _ => None,
        })
        .unwrap();
        assert_eq!(p.distro_label, "Ubuntu (apt)");
        assert!(p.args[1].contains("DEBIAN_FRONTEND=noninteractive"));
        assert!(p.args[1].contains("full-upgrade"));

        let fedora = parse_os_release("NAME=\"Fedora Linux\"\nID=fedora\n");
        let p = build_plan_with(&fedora, |b| (b == "dnf5").then(|| "/usr/bin/dnf5".into())).unwrap();
        assert_eq!(p.distro_label, "Fedora Linux (dnf5)");
        assert_eq!(p.args, vec!["upgrade", "-y", "--refresh"]);

        let tw = parse_os_release("NAME=\"openSUSE Tumbleweed\"\nID=opensuse-tumbleweed\n");
        let p = build_plan_with(&tw, |b| (b == "zypper").then(|| "/usr/bin/zypper".into())).unwrap();
        assert_eq!(p.args, vec!["--non-interactive", "dup", "--auto-agree-with-licenses"]);

        let leap = parse_os_release("NAME=\"openSUSE Leap\"\nID=opensuse-leap\n");
        let p = build_plan_with(&leap, |b| (b == "zypper").then(|| "/usr/bin/zypper".into())).unwrap();
        assert_eq!(p.args, vec!["--non-interactive", "up", "--auto-agree-with-licenses"]);
    }
}
