use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};

use crate::progress::Task;
use crate::progress_proc::Update;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistroUpdatePlan {
    pub distro_label: String,
    pub manager: &'static str,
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
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let val = v.trim().trim_matches('"').trim_matches('\'').to_string();
        match k.trim() {
            "PRETTY_NAME" => pretty = val,
            "NAME" => info.name = val,
            "ID" => info.id = val.to_lowercase(),
            "ID_LIKE" => info.id_like = val.to_lowercase(),
            _ => {}
        }
    }
    if info.name.is_empty() || (!pretty.is_empty() && info.name.eq_ignore_ascii_case("linux")) {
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

    let preferred = os
        .id
        .split_whitespace()
        .chain(os.id_like.split_whitespace())
        .find_map(|id| match id {
            "arch" | "cachyos" | "manjaro" | "endeavouros" => Some("pacman"),
            "debian" | "ubuntu" | "linuxmint" | "pop" => Some("apt-get"),
            "fedora" | "rhel" | "nobara" | "centos" => Some("rpm"),
            "suse" | "opensuse" | "opensuse-tumbleweed" | "opensuse-leap" => Some("zypper"),
            "void" => Some("xbps-install"),
            "alpine" => Some("apk"),
            "solus" => Some("eopkg"),
            "nixos" => Some("nixos-rebuild"),
            _ => None,
        });
    if std::path::Path::new("/run/ostree-booted").exists() {
        return find_bin("rpm-ostree").map(|x| ostree_plan(distro, x));
    }
    let mut find_bin = |name: &str| {
        if preferred
            .is_some_and(|p| p != name && !(p == "rpm" && matches!(name, "dnf5" | "dnf" | "yum")))
        {
            None
        } else {
            find_bin(name)
        }
    };
    if let Some(pacman) = find_bin("pacman") {
        return Some(DistroUpdatePlan {
            distro_label: format!("{distro} (pacman)"),
            manager: "pacman",
            program: pacman,
            args: vec!["-Syu".into(), "--noconfirm".into()],
            needs_sudo: true,
        });
    }
    if let Some(apt_get) = find_bin("apt-get") {
        return Some(DistroUpdatePlan {
            distro_label: format!("{distro} (apt)"),
            manager: "apt-get",
            program: apt_get,
            args: vec![
                "-y".into(),
                "-o".into(),
                "Dpkg::Options::=--force-confdef".into(),
                "-o".into(),
                "Dpkg::Options::=--force-confold".into(),
                "full-upgrade".into(),
            ],
            needs_sudo: true,
        });
    }
    if let Some(dnf5) = find_bin("dnf5") {
        return Some(DistroUpdatePlan {
            distro_label: format!("{distro} (dnf5)"),
            manager: "dnf5",
            program: dnf5,
            args: vec!["upgrade".into(), "-y".into(), "--refresh".into()],
            needs_sudo: true,
        });
    }
    if let Some(dnf) = find_bin("dnf") {
        return Some(DistroUpdatePlan {
            distro_label: format!("{distro} (dnf)"),
            manager: "dnf",
            program: dnf,
            args: vec!["upgrade".into(), "-y".into(), "--refresh".into()],
            needs_sudo: true,
        });
    }
    if let Some(yum) = find_bin("yum") {
        return Some(DistroUpdatePlan {
            distro_label: format!("{distro} (yum)"),
            manager: "yum",
            program: yum,
            args: vec!["update".into(), "-y".into()],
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
            manager: "zypper",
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
            manager: "xbps-install",
            program: xbps,
            args: vec!["-Suy".into()],
            needs_sudo: true,
        });
    }
    if let Some(apk) = find_bin("apk") {
        return Some(DistroUpdatePlan {
            distro_label: format!("{distro} (apk)"),
            manager: "apk",
            program: apk,
            args: vec![
                "upgrade".into(),
                "--available".into(),
                "--no-interactive".into(),
            ],
            needs_sudo: true,
        });
    }
    if let Some(eopkg) = find_bin("eopkg") {
        return Some(DistroUpdatePlan {
            distro_label: format!("{distro} (eopkg)"),
            manager: "eopkg",
            program: eopkg,
            args: vec!["upgrade".into(), "-y".into()],
            needs_sudo: true,
        });
    }
    if let Some(nixos) = find_bin("nixos-rebuild") {
        return Some(DistroUpdatePlan {
            distro_label: format!("{distro} (nixos-rebuild)"),
            manager: "nixos-rebuild",
            program: nixos,
            args: vec!["switch".into(), "--upgrade".into()],
            needs_sudo: true,
        });
    }
    find_bin("rpm-ostree").map(|program| ostree_plan(distro, program))
}

fn ostree_plan(distro: &str, program: String) -> DistroUpdatePlan {
    DistroUpdatePlan {
        distro_label: format!("{distro} (rpm-ostree)"),
        manager: "rpm-ostree",
        program,
        args: vec!["upgrade".into()],
        needs_sudo: false,
    }
}

const SYSTEM_PATH: &str =
    "/run/wrappers/bin:/run/current-system/sw/bin:/usr/bin:/usr/sbin:/bin:/sbin";
fn trusted_path(path: &std::path::Path, depth: u8) -> bool {
    if depth > 24 || !path.is_absolute() {
        return false;
    }
    let mut here = PathBuf::from("/");
    for part in path.components() {
        use std::path::Component::*;
        match part {
            RootDir | CurDir => continue,
            ParentDir => {
                here.pop();
                continue;
            }
            Normal(v) => here.push(v),
            _ => return false,
        }
        let Ok(meta) = fs::symlink_metadata(&here) else {
            return false;
        };
        if meta.uid() != 0 {
            return false;
        }
        if meta.is_symlink() {
            let Ok(link) = fs::read_link(&here) else {
                return false;
            };
            let target = here
                .parent()
                .unwrap_or(std::path::Path::new("/"))
                .join(link);
            if !trusted_path(&target, depth + 1) {
                return false;
            }
            let Ok(real) = target.canonicalize() else {
                return false;
            };
            here = real;
        } else if meta.mode() & 0o022 != 0 {
            return false;
        }
    }
    true
}
pub(crate) fn trusted(name: &str) -> Option<PathBuf> {
    if name.contains('/') || name.is_empty() {
        return None;
    }
    std::env::split_paths(SYSTEM_PATH)
        .map(|dir| dir.join(name))
        .find(|p| {
            trusted_path(p, 0)
                && p.metadata()
                    .is_ok_and(|m| m.is_file() && m.mode() & 0o111 != 0)
        })
}

pub fn detect_distro_update_plan() -> Option<DistroUpdatePlan> {
    let os = read_os_release();
    let mut found = Vec::new();
    // Unknown distributions may have several unrelated package managers.
    build_plan_with(&os, |b| {
        found.push(b.to_owned());
        None
    });
    let paths: Vec<_> = found.iter().filter(|n| trusted(n).is_some()).collect();
    if paths.len() > 1
        && !paths
            .iter()
            .all(|x| matches!(x.as_str(), "dnf5" | "dnf" | "yum"))
    {
        return None;
    }
    build_plan_with(&os, |b| {
        trusted(b).map(|p| p.to_string_lossy().into_owned())
    })
}

// Only invoked from a local terminal. The authenticator reads its own tty.
// No privilege password passes through QML, JSON, stdin pipes or daemon IPC.
pub fn terminal_update() -> Result<(), String> {
    use std::io::IsTerminal;
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        return Err("Interactive terminal required".into());
    }
    let p = detect_distro_update_plan().ok_or("No unambiguous trusted package manager")?;
    println!("{}  {} {}", p.distro_label, p.program, p.args.join(" "));
    print!("Sistem güncellensin mi? / Update system? [y/N] ");
    std::io::stdout().flush().map_err(|e| e.to_string())?;
    let mut choice = String::new();
    std::io::stdin()
        .read_line(&mut choice)
        .map_err(|e| e.to_string())?;
    if !matches!(choice.trim(), "y" | "Y" | "e" | "E") {
        return Ok(());
    }
    let step = |args: &[String]| -> Result<(), String> {
        let mut c = if p.needs_sudo && unsafe { libc::geteuid() } != 0 {
            let auth = trusted("sudo")
                .or_else(|| trusted("doas"))
                .ok_or("sudo/doas unavailable")?;
            let mut c = Command::new(&auth);
            if auth.ends_with("sudo") {
                c.arg("--");
            }
            c.arg(&p.program);
            c
        } else {
            Command::new(&p.program)
        };
        if p.needs_sudo {
            c.env_clear()
                .env("PATH", SYSTEM_PATH)
                .env("LC_ALL", "C")
                .current_dir("/");
        }
        let status = c.args(args).status().map_err(|e| e.to_string())?;
        if !status.success() && !(p.manager == "zypper" && status.code() == Some(102)) {
            return Err(format!("{}: {status}", p.manager));
        }
        Ok(())
    };
    if p.manager == "apt-get" {
        step(&["update".into()])?;
    }
    step(&p.args)?;
    if let Some(fp) = trusted("flatpak") {
        let status = Command::new(fp)
            .args(["update", "-y", "--noninteractive"])
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            return Err(format!("System updated, Flatpak failed: {status}"));
        }
    }
    Ok(())
}

pub fn is_system_update_notification(
    app_name: &str,
    desktop_entry: &str,
    title: &str,
    body: &str,
) -> bool {
    let app = format!(
        "{} {}",
        app_name.to_ascii_lowercase(),
        desktop_entry.to_ascii_lowercase()
    );
    const IGNORED_APPS: &[&str] = &[
        "firefox", "chromium", "chrome", "brave", "vivaldi", "zen", "discord", "vesktop",
        "telegram", "slack", "steam", "spotify", "code", "vscodium", "obs", "dynais",
    ];
    if IGNORED_APPS.iter().any(|bad| app.contains(bad)) {
        return false;
    }
    const UPDATE_APPS: &[&str] = &[
        "cachy-update",
        "arch-update",
        "eos-update",
        "pamac",
        "octopi",
        "discover",
        "plasma-discover",
        "gnome-software",
        "update-notifier",
        "update-manager",
        "mintupdate",
        "dnfdragora",
        "packagekit",
        "pk-update",
        "garuda-update",
        "yay",
        "paru",
    ];
    let text = format!("{} {}", title.to_lowercase(), body.to_lowercase());
    if UPDATE_APPS.iter().any(|u| app.contains(u)) {
        return text.contains("updat")
            || text.contains("upgrad")
            || text.contains("güncelle")
            || text.contains("paket")
            || text.contains("package")
            || text.contains("available")
            || text.contains("pending");
    }
    false
}

pub fn is_update_action(action_key: &str, action_label: &str) -> bool {
    let key = action_key.trim().to_lowercase();
    let lbl = action_label.trim().to_lowercase();
    let combined = format!("{key} {lbl}");
    const DISMISS_WORDS: &[&str] = &[
        "cancel", "dismiss", "close", "later", "ignore", "skip", "iptal", "kapat", "sonra",
        "yoksay",
    ];
    if DISMISS_WORDS.iter().any(|w| combined.contains(w)) {
        return false;
    }
    if key == "default" {
        return true;
    }
    const UPDATE_WORDS: &[&str] = &[
        "update", "upgrade", "install", "apply", "güncelle", "yükle", "kur",
    ];
    UPDATE_WORDS.iter().any(|w| combined.contains(w))
}

pub fn passwordless_sudo_ready() -> bool {
    if unsafe { libc::geteuid() } == 0 {
        return true;
    }
    let Some(sudo) = trusted("sudo") else {
        return false;
    };
    Command::new(sudo)
        .env_clear()
        .env("PATH", SYSTEM_PATH)
        .env("LC_ALL", "C")
        .current_dir("/")
        .args(["-n", "true"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

pub fn verify_sudo_password(password: &str) -> Result<(), &'static str> {
    if password.is_empty() || password.contains(['\r', '\n', '\0']) {
        return Err("sudo_wrong_password");
    }
    let sudo = trusted("sudo").ok_or("sudo_not_found")?;
    let mut child = Command::new(sudo)
        .env_clear()
        .env("PATH", SYSTEM_PATH)
        .env("LC_ALL", "C")
        .current_dir("/")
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

fn open_private_update_log() -> Result<fs::File, String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let dir = dynais_core::config::cache_dir().join("updates");
    let _ = fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir);
    for _ in 0..16 {
        let path = dir.join(format!(
            "upd-{}-{}.log",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        match OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&path)
        {
            Ok(file) => {
                let _ = fs::remove_file(&path);
                return Ok(file);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("Could not allocate private update log".into())
}

pub fn run_background_update(plan: &DistroUpdatePlan, password: &str) -> Result<bool, String> {
    if plan.needs_sudo && !password.is_empty() && password.contains(['\r', '\n', '\0']) {
        return Err("Invalid password".into());
    }
    let needs_auth = plan.needs_sudo && unsafe { libc::geteuid() } != 0;
    let sudo_bin = if needs_auth {
        Some(trusted("sudo").ok_or_else(|| "sudo not found".to_string())?)
    } else {
        None
    };

    let run_step = |args: &[String], track_changes: bool| -> Result<bool, String> {
        let log = open_private_update_log()?;
        let log_out = log.try_clone().map_err(|e| e.to_string())?;
        let log_err = log.try_clone().map_err(|e| e.to_string())?;
        let mut cmd = if let Some(ref sudo) = sudo_bin {
            let mut c = Command::new(sudo);
            c.env_clear()
                .env("PATH", SYSTEM_PATH)
                .env("LC_ALL", "C")
                .current_dir("/");
            if password.is_empty() {
                c.args(["-n", "--", &plan.program]).stdin(Stdio::null());
            } else {
                c.args(["-S", "-k", "-p", "", "--", &plan.program])
                    .stdin(Stdio::piped());
            }
            c
        } else {
            let mut c = Command::new(&plan.program);
            c.stdin(Stdio::null());
            c
        };
        cmd.args(args).stdout(log_out).stderr(log_err);
        let observer = Update::managed(plan.manager, &[], log, 0);
        let mut child = cmd.spawn().map_err(|e| e.to_string())?;
        if sudo_bin.is_some() && !password.is_empty() {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = writeln!(stdin, "{password}");
                let _ = stdin.flush();
            }
        }
        let (status, changed) = follow_child(child, observer, plan.manager)?;
        if !status.success() && !(plan.manager == "zypper" && status.code() == Some(102)) {
            return Err(format!("{}: {status}", plan.manager));
        }
        Ok(track_changes && changed)
    };

    if plan.manager == "apt-get" {
        run_step(&["update".into()], false)?;
    }
    let restart = run_step(&plan.args, true)?;
    if let Some(fp) = trusted("flatpak") {
        let status = Command::new(fp)
            .args(["update", "-y", "--noninteractive"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            return Err(format!("System updated, Flatpak failed: {status}"));
        }
    }
    Ok(restart)
}

fn follow_child(
    mut child: Child,
    mut update: Update,
    manager: &str,
) -> Result<(ExitStatus, bool), String> {
    let mut task = Task {
        key: format!("managed:{}", child.id()),
        kind: "update".into(),
        manager: Some(manager.into()),
        phase: "update".into(),
        ..Task::default()
    };
    let status = child.wait().map_err(|e| e.to_string())?;
    let (committed, changed) = update.finish(&mut task);
    // ZYPPER_EXIT_INF_REBOOT_NEEDED is a successful transaction.
    let reboot_required = manager == "zypper" && status.code() == Some(102);
    Ok((
        status,
        reboot_required || (status.success() && (committed || changed)),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manager_matches_os_even_if_pacman_installed() {
        let os = parse_os_release("ID=ubuntu");
        assert_eq!(
            build_plan_with(&os, |s| Some(format!("/usr/bin/{s}")))
                .unwrap()
                .manager,
            "apt-get"
        );
        assert!(trusted("../sudo").is_none());
    }
    #[test]
    fn managed_updates_only_offer_restart_after_successful_changes() {
        use std::os::unix::fs::OpenOptionsExt;
        let path = std::env::temp_dir().join(format!("dynais-worker-{}", std::process::id()));
        for (line, exit, restart) in [
            ("Setting up libfoo (1.0)", 0, true),
            ("Setting up libfoo (1.0)", 1, false),
            ("0 upgraded, 0 newly installed", 0, false),
            (
                "Get:1 https://mirror stable/main amd64 libfoo amd64 1.0 [1 kB]",
                0,
                false,
            ),
        ] {
            let log = OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)
                .unwrap();
            fs::remove_file(&path).unwrap();
            let observer = Update::managed("apt-get", &[], log.try_clone().unwrap(), 0);
            let child = Command::new("sh")
                .args([
                    "-c",
                    "echo \"$1\"; exit \"$2\"",
                    "test",
                    line,
                    &exit.to_string(),
                ])
                .stdout(log)
                .spawn()
                .unwrap();
            let (status, actual) = follow_child(child, observer, "apt-get").unwrap();
            assert_eq!(status.code(), Some(exit));
            assert_eq!(actual, restart, "{line}");
        }
    }

    #[test]
    fn builds_non_interactive_plans_across_distros() {
        let cachy = parse_os_release("NAME=\"CachyOS Linux\"\nID=cachyos\nID_LIKE=arch\n");
        let p = build_plan_with(&cachy, |b| {
            (b == "pacman").then(|| "/usr/bin/pacman".into())
        })
        .unwrap();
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
        assert_eq!(p.program, "/usr/bin/apt-get");
        assert_eq!(p.args.last().unwrap(), "full-upgrade");

        let fedora = parse_os_release("NAME=\"Fedora Linux\"\nID=fedora\n");
        let p =
            build_plan_with(&fedora, |b| (b == "dnf5").then(|| "/usr/bin/dnf5".into())).unwrap();
        assert_eq!(p.distro_label, "Fedora Linux (dnf5)");
        assert_eq!(p.args, vec!["upgrade", "-y", "--refresh"]);

        let tw = parse_os_release("NAME=\"openSUSE Tumbleweed\"\nID=opensuse-tumbleweed\n");
        let p =
            build_plan_with(&tw, |b| (b == "zypper").then(|| "/usr/bin/zypper".into())).unwrap();
        assert_eq!(
            p.args,
            vec!["--non-interactive", "dup", "--auto-agree-with-licenses"]
        );

        let leap = parse_os_release("NAME=\"openSUSE Leap\"\nID=opensuse-leap\n");
        let p =
            build_plan_with(&leap, |b| (b == "zypper").then(|| "/usr/bin/zypper".into())).unwrap();
        assert_eq!(
            p.args,
            vec!["--non-interactive", "up", "--auto-agree-with-licenses"]
        );
    }
}
