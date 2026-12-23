use super::pacman::Transaction;
use super::{descendants, Task};
use std::fs::{self, File, OpenOptions};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::time::SystemTime;

mod output;
mod packages;
use output::{parse_line, Log};
pub(super) use packages::Cache;

pub(super) fn is_upgrade(command: &str, args: &[String]) -> bool {
    if args.iter().any(|a| {
        matches!(
            a.as_str(),
            "--help"
                | "--version"
                | "--assumeno"
                | "--pretend"
                | "--list"
                | "--check-only"
                | "--no-act"
                | "--dry-run"
                | "--simulate"
                | "--print"
                | "--print-uris"
                | "--download-metadata"
                | "--check"
                | "--dump-solver"
                | "--print-format"
        ) || a.starts_with("--print-format=")
    }) {
        return false;
    }
    let mut values = Vec::new();
    let mut flags = Vec::new();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        if matches!(
            arg.as_str(),
            "-o" | "-c"
                | "--option"
                | "--config-file"
                | "--config"
                | "--root"
                | "--installroot"
                | "--sysroot"
                | "--cachedir"
                | "--dbpath"
                | "--logfile"
                | "--configdir"
                | "--releasever"
                | "--setopt"
                | "--arch"
                | "--branch"
                | "--installation"
        ) {
            it.next();
        } else if arg.starts_with('-') {
            flags.push(arg.as_str());
        } else {
            values.push(arg.as_str());
        }
    }
    let short = |c: char| {
        flags
            .iter()
            .any(|s| !s.starts_with("--") && s[1..].contains(c))
    };
    let flag = |f: &str| flags.contains(&f);
    let cmd = values.first().copied().unwrap_or("");
    match command {
        "pacman" | "yay" | "paru" => {
            (args.is_empty() && command != "pacman")
                || ((short('S') || flag("--sync"))
                    && (short('u') || flag("--sysupgrade"))
                    && !short('p')
                    && !short('i')
                    && !short('s')
                    && !short('l'))
        }
        "apt" | "apt-get" | "aptitude" | "nala" => {
            !short('s')
                && matches!(
                    cmd,
                    "upgrade" | "full-upgrade" | "dist-upgrade" | "safe-upgrade"
                )
        }
        "dnf" | "dnf5" | "dnf4" | "dnf-3" | "yum" | "microdnf" => {
            matches!(
                cmd,
                "upgrade"
                    | "update"
                    | "upgrade-minimal"
                    | "distro-sync"
                    | "distrosync"
                    | "offline-upgrade"
            ) || cmd == "system-upgrade" && values.get(1) == Some(&"download")
        }
        "zypper" => matches!(cmd, "up" | "update" | "dup" | "dist-upgrade" | "patch"),
        "xbps-install" => !short('n') && (short('u') || flag("--update")),
        "apk" => !short('s') && cmd == "upgrade",
        "eopkg" => matches!(cmd, "up" | "upgrade") && !flag("--dry-run"),
        "nixos-rebuild" => {
            matches!(cmd, "switch" | "boot")
                && (flag("--upgrade") || flag("--upgrade-all") || flag("--flake"))
        }
        "rpm-ostree" => matches!(cmd, "upgrade" | "update") && !flag("--preview"),
        "emerge" => {
            (short('u') || flag("--update")) && !short('p') && !flag("--fetchonly") && !short('f')
        }
        "snap" => {
            cmd == "refresh"
                && !flags
                    .iter()
                    .any(|s| s.starts_with("--hold") || *s == "--unhold" || *s == "--time")
        }
        "flatpak" => matches!(cmd, "update" | "upgrade"),
        _ => false,
    }
}

pub(super) fn package_name(text: &str) -> Option<&str> {
    let name = text
        .trim()
        .split_ascii_whitespace()
        .next()?
        .trim_end_matches([':', ',']);
    (!name.is_empty()
        && name.len() <= 256
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".:_+-@".contains(&b)))
    .then_some(name)
}

pub(crate) fn show_package(task: &mut Task, phase: &str, name: &str) {
    if name.is_empty() || name.len() > 256 || name.contains([',', '\n', '\r']) {
        return;
    }
    let mut names = vec![name];
    if task.phase == phase {
        names.extend(
            task.name
                .split(", ")
                .filter(|s| !s.is_empty() && *s != name)
                .take(2),
        );
    }
    task.name = names.join(", ");
    task.phase = phase.into();
}

pub(crate) struct Update {
    logs: Vec<Log>,
    cache: Option<Cache>,
    transaction: Option<Transaction>,
    markers: Vec<(&'static str, Option<SystemTime>)>,
    install_seen: bool,
    restart_hint: bool,
    system_upgrade: bool,
}

fn modified(path: &str) -> Option<SystemTime> {
    fs::symlink_metadata(path).ok()?.modified().ok()
}

impl Update {
    fn new(command: &str, args: &[String]) -> Self {
        let pacman = matches!(command, "pacman" | "yay" | "paru");
        let system_upgrade = !matches!(command, "flatpak" | "snap")
            && !args.iter().any(|a| {
                matches!(
                    a.as_str(),
                    "--download-only"
                        | "--downloadonly"
                        | "--download"
                        | "--only-download"
                        | "--fetch-only"
                        | "--offline"
                        | "offline-upgrade"
                        | "system-upgrade"
                ) || (a.starts_with('-')
                    && !a.starts_with("--")
                    && match command {
                        "apt" | "apt-get" | "nala" | "aptitude" | "xbps-install" => a.contains('d'),
                        "pacman" | "yay" | "paru" => a.contains('w'),
                        _ => false,
                    })
            });
        let (journals, databases): (&[&str], &[&str]) = match command {
            "apt" | "apt-get" | "aptitude" | "nala" => {
                (&["/var/log/dpkg.log"], &["/var/lib/dpkg/status"])
            }
            "dnf" | "dnf5" | "dnf4" | "dnf-3" | "yum" | "microdnf" => (
                &[
                    "/var/log/dnf.rpm.log",
                    "/var/log/dnf5.log",
                    "/var/log/yum.log",
                ],
                &[
                    "/var/lib/rpm/rpmdb.sqlite",
                    "/usr/lib/sysimage/rpm/rpmdb.sqlite",
                    "/var/lib/rpm/Packages",
                ],
            ),
            "zypper" => (
                &["/var/log/zypp/history"],
                &[
                    "/var/lib/rpm/rpmdb.sqlite",
                    "/usr/lib/sysimage/rpm/rpmdb.sqlite",
                ],
            ),
            "apk" => (&["/var/log/apk.log"], &["/lib/apk/db/installed"]),
            "xbps-install" => (&[], &["/var/db/xbps/pkgdb-0.38.plist"]),
            "eopkg" => (
                &["/var/log/eopkg.log"],
                &["/var/lib/eopkg/package", "/var/lib/eopkg/history"],
            ),
            "nixos-rebuild" => (&[], &["/nix/var/nix/profiles/system"]),
            "rpm-ostree" => (
                &[],
                &["/sysroot/ostree/deploy", "/run/ostree/staged-deployment"],
            ),
            "emerge" => (&["/var/log/emerge.log"], &["/var/cache/edb/mtimedb"]),
            _ => (&[], &[]),
        };
        let logs = journals
            .iter()
            .filter_map(|path| Log::tail(Path::new(path)))
            .collect();
        let markers = databases
            .iter()
            .copied()
            .chain(["/run/reboot-required", "/run/reboot-needed"])
            .map(|path| (path, modified(path)))
            .collect();
        Self {
            logs,
            markers,
            system_upgrade,
            cache: Cache::new(command),
            transaction: pacman.then(Transaction::new),
            install_seen: false,
            restart_hint: false,
        }
    }

    pub(crate) fn managed(command: &str, args: &[String], file: File, offset: u64) -> Self {
        let mut update = Self::new(command, args);
        update.logs.insert(0, Log::new(file, offset));
        update
    }

    pub(super) fn external(pid: i32, command: &str, args: &[String]) -> Self {
        let mut update = Self::new(command, args);
        if let Some((file, offset)) = Self::redirected_output(pid) {
            update.logs.insert(0, Log::new(file, offset));
        }
        update
    }

    // Positional reads on regular files never consume terminal input or pipe data.
    fn redirected_output(pid: i32) -> Option<(File, u64)> {
        [1, 2].into_iter().find_map(|nr| {
            let path = format!("/proc/{pid}/fd/{nr}");
            if !fs::metadata(&path).ok()?.is_file() {
                return None;
            }
            let state = fs::read_to_string(format!("/proc/{pid}/fdinfo/{nr}")).ok()?;
            let offset = state
                .lines()
                .find_map(|s| s.strip_prefix("pos:")?.trim().parse().ok())?;
            let f = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOCTTY | libc::O_NONBLOCK)
                .open(path)
                .ok()?;
            f.metadata().ok()?.is_file().then_some((f, offset))
        })
    }

    pub(crate) fn sample(&mut self, pid: i32, task: &mut Task) {
        self.sample_files(task, false);
        if !matches!(
            task.manager.as_deref(),
            Some("apt" | "apt-get" | "nala" | "aptitude")
        ) {
            return;
        }
        let mut children = Vec::new();
        descendants(pid, &mut children, 0);
        for p in children {
            let Ok(raw) = fs::read(format!("/proc/{p}/cmdline")) else {
                continue;
            };
            let mut args = raw
                .split(|&b| b == 0)
                .filter_map(|x| std::str::from_utf8(x).ok())
                .filter(|s| !s.is_empty());
            let name = args.next().and_then(|s| Path::new(s).file_name()?.to_str());
            if name == Some("dpkg") {
                let mut action = false;
                for arg in args {
                    if matches!(arg, "--unpack" | "--configure" | "--install" | "-i") {
                        action = true;
                    } else if action && !arg.starts_with('-') {
                        if let Some(name) = Path::new(arg)
                            .file_name()
                            .and_then(|n| n.to_str())
                            .and_then(|n| n.split('_').next())
                            .and_then(package_name)
                        {
                            show_package(task, "install", name);
                        }
                        break;
                    }
                }
            }
        }
    }

    fn sample_files(&mut self, task: &mut Task, finished: bool) {
        if let Some(cache) = &mut self.cache {
            cache.sample(task);
        }
        for log in &mut self.logs {
            log.poll(finished, |line| {
                let report = parse_line(task, line);
                self.install_seen |= report.installed;
                self.restart_hint |= report.restart;
            });
        }
        if let Some(tx) = &mut self.transaction {
            tx.poll(|name| show_package(task, "install", name));
        }
    }

    // An explicit commit/marker is stronger than installation output alone.
    pub(crate) fn finish(&mut self, task: &mut Task) -> (bool, bool) {
        self.sample_files(task, true);
        if !self.system_upgrade {
            return (false, false);
        }
        if let Some(tx) = &self.transaction {
            return (tx.completed, false);
        }
        let changed = self.markers.iter().any(|(path, before)| {
            let after = modified(path);
            after.is_some() && after != *before
        });
        (
            changed || self.restart_hint,
            self.install_seen && task.manager.as_deref() != Some("nixos-rebuild"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detects_upgrades_and_rejects_queries_simulations_and_option_values() {
        for (name, args, expected) in [
            ("pacman", "-Syu", true),
            ("pacman", "-Qi", false),
            ("pacman", "-Syu --print", false),
            ("yay", "", true),
            ("paru", "-Syu", true),
            ("apt", "-o X=Y full-upgrade", true),
            ("apt-get", "-s dist-upgrade", false),
            ("apt", "list --upgradable", false),
            ("apt", "-o upgrade list", false),
            ("dnf", "--refresh upgrade", true),
            ("dnf5", "check-upgrade", false),
            ("zypper", "--non-interactive dup", true),
            ("rpm-ostree", "upgrade", true),
            ("rpm-ostree", "upgrade --check", false),
            ("eopkg", "up", true),
            ("emerge", "-avuDN @world", true),
            ("emerge", "-pvuD @world", false),
            ("nixos-rebuild", "switch --upgrade", true),
            ("nixos-rebuild", "dry-activate", false),
            ("snap", "refresh", true),
            ("snap", "refresh --list", false),
            ("yum", "update", true),
            ("xbps-install", "-Syu", true),
            ("xbps-install", "-Sun", false),
            ("apk", "upgrade", true),
            ("flatpak", "update", true),
        ] {
            let args: Vec<_> = args.split_ascii_whitespace().map(str::to_string).collect();
            assert_eq!(is_upgrade(name, &args), expected, "{name} {args:?}");
        }
    }
    #[test]
    fn split_lines_and_final_unterminated_lines_obey_the_transaction_boundary() {
        use std::io::Write;
        let path = std::env::temp_dir().join(format!("dynais-log-{}", std::process::id()));
        let mut file = File::create_new(&path).unwrap();
        writeln!(file, "Setting up stale-package (1.0)").unwrap();
        let offset = file.metadata().unwrap().len();
        let mut update = Update::managed("apt-get", &[], File::open(&path).unwrap(), offset);
        update.logs.truncate(1);
        update.markers.clear();
        update.cache = None;
        let mut task = Task {
            manager: Some("apt-get".into()),
            ..Task::default()
        };
        write!(file, "Get:3 https://mirror stable/main amd64 lib").unwrap();
        update.sample_files(&mut task, false);
        assert!(task.name.is_empty());
        write!(file, "foo amd64 1.0 [1 kB]\rSetting up libfoo (1.0)").unwrap();
        update.sample_files(&mut task, false);
        assert_eq!(task.name, "libfoo");
        assert_eq!(task.phase, "download");
        assert_eq!(update.finish(&mut task), (false, true));
        assert_eq!(task.phase, "install");
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn download_only_or_app_updates_do_not_request_a_system_restart() {
        for (manager, arg) in [
            ("apt-get", "--download-only"),
            ("dnf", "--downloadonly"),
            ("zypper", "--download-only"),
            ("pacman", "-Syuw"),
            ("flatpak", "update"),
            ("snap", "refresh"),
        ] {
            let mut update = Update::new(manager, &[arg.into()]);
            update.restart_hint = true;
            update.install_seen = true;
            assert_eq!(
                update.finish(&mut Task::default()),
                (false, false),
                "{manager}"
            );
        }
    }

    #[test]
    fn proves_only_the_fields_reported_in_output() {
        let mut t = Task {
            manager: Some("pacman".into()),
            ..Task::default()
        };
        parse_line(&mut t, ":: Retrieving packages...");
        assert_eq!(t.phase, "download");
        parse_line(&mut t, " linux-firmware-1-1-any downloading...");
        parse_line(&mut t, " mesa-2-1-x86_64_v4 downloading...");
        assert_eq!(t.name, "mesa, linux-firmware");
        parse_line(&mut t, "(2/10) upgrading linux-firmware  [####] 100%");
        assert_eq!(
            (t.done_items, t.total_items, t.percent),
            (Some(1), Some(10), None)
        );
        assert_eq!(t.name, "linux-firmware");
        parse_line(&mut t, "Progress: [ 37%]");
        assert_eq!(t.percent, Some(37.0));
        assert_eq!(t.eta, None);
    }
}
