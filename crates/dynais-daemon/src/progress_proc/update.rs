use super::{descendants, Task};
use std::fs::{self, File, OpenOptions};
use std::os::unix::fs::{FileExt, OpenOptionsExt};
use std::path::Path;

pub(super) fn is_upgrade(command: &str, args: &[String]) -> bool {
    if args.iter().any(|a| matches!(a.as_str(), "--help" | "--version" | "--assumeno" | "--dry-run" | "--simulate" | "--print" | "--print-uris" | "--download-metadata" | "--check" | "--dump-solver" | "--print-format") || a.starts_with("--print-format=")) { return false; }
    let mut values = Vec::new();
    let mut flags = Vec::new();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        if matches!(arg.as_str(), "-o" | "-c" | "--option" | "--config-file" | "--config" | "--root" | "--installroot" | "--sysroot" | "--cachedir" | "--dbpath" | "--logfile" | "--configdir" | "--releasever" | "--setopt" | "--arch" | "--branch" | "--installation") {
            it.next();
        } else if arg.starts_with('-') {
            flags.push(arg.as_str());
        } else {
            values.push(arg.as_str());
        }
    }
    let short = |c: char| flags.iter().any(|s| !s.starts_with("--") && s[1..].contains(c));
    let flag = |f: &str| flags.contains(&f);
    let cmd = values.first().copied().unwrap_or("");
    match command {
        "pacman" | "yay" | "paru" => {
            (args.is_empty() && command != "pacman") ||
                ((short('S') || flag("--sync")) && (short('u') || flag("--sysupgrade")) && !short('p') && !short('i') && !short('s') && !short('l'))
        }
        "apt" | "apt-get" => !short('s') && matches!(cmd, "upgrade" | "full-upgrade" | "dist-upgrade" | "safe-upgrade"),
        "dnf" | "dnf5" | "dnf-3" | "yum" => matches!(cmd, "upgrade" | "update" | "upgrade-minimal" | "distro-sync" | "distrosync" | "offline-upgrade") || cmd == "system-upgrade" && values.get(1) == Some(&"download"),
        "zypper" => matches!(cmd, "up" | "update" | "dup" | "dist-upgrade" | "patch"),
        "xbps-install" => !short('n') && (short('u') || flag("--update")),
        "apk" => !short('s') && cmd == "upgrade",
        "flatpak" => matches!(cmd, "update" | "upgrade"),
        _ => false,
    }
}

fn package_name(text: &str) -> Option<&str> {
    let name = text.trim().split_ascii_whitespace().next()?.trim_end_matches([':', ',']);
    (!name.is_empty() && name.len() <= 256 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b".:_+-@".contains(&b))).then_some(name)
}

fn apply_line(task: &mut Task, line: &str) {
    let line = line.trim();
    if line.starts_with(":: Retrieving packages") || line.starts_with("Downloading Packages:") || line.starts_with("Get:") && line.as_bytes().get(4).is_some_and(u8::is_ascii_digit) {
        task.phase = "download".into();
    } else if let Some(name) = line.strip_prefix("Unpacking ").or_else(|| line.strip_prefix("Setting up ")).and_then(package_name) {
        task.phase = "install".into();
        task.name = name.into();
    } else if let Some((counts, text)) = line.strip_prefix('(').and_then(|s| s.split_once(") ")) {
        let Some((i, n)) = counts.split_once('/') else { return };
        let (Ok(i), Ok(n)) = (i.parse::<u64>(), n.parse::<u64>()) else { return };
        let Some(name) = ["upgrading ", "installing ", "downgrading ", "reinstalling "].iter().find_map(|p| text.strip_prefix(p)).and_then(package_name) else { return };
        if i == 0 || i > n { return; }
        task.name = name.into();
        task.phase = "install".into();
        task.total_items = Some(n);
        task.done_items = Some(i-1);
    } else if let Some(percent) = line.strip_prefix("Progress: [").and_then(|s| s.split_once('%')).and_then(|(s, _)| s.trim().parse::<u8>().ok()).filter(|v| *v <= 100) {
        task.percent = Some(f64::from(percent));
    }
}

// Only inspect ordinary, redirected output by positional read. Opening a terminal,
// consuming a pipe, or moving the package manager's own offset would interfere.
pub(super) struct Update {
    output: Option<(File, u64)>,
    partial: Vec<u8>,
}

impl Update {
    pub(super) fn new(pid: i32) -> Self {
        let output = [1, 2].into_iter().find_map(|nr| {
            let path = format!("/proc/{pid}/fd/{nr}");
            if !fs::metadata(&path).ok()?.is_file() { return None; }
            let state = fs::read_to_string(format!("/proc/{pid}/fdinfo/{nr}")).ok()?;
            let offset = state.lines().find_map(|s| s.strip_prefix("pos:")?.trim().parse().ok())?;
            let f = OpenOptions::new().read(true).custom_flags(libc::O_NOCTTY | libc::O_NONBLOCK).open(path).ok()?;
            f.metadata().ok()?.is_file().then_some((f, offset))
        });
        Self { output, partial: Vec::new() }
    }

    pub(super) fn sample(&mut self, pid: i32, task: &mut Task) {
        let mut children = Vec::new();
        descendants(pid, &mut children, 0);
        for p in children {
            let Ok(raw) = fs::read(format!("/proc/{p}/cmdline")) else { continue };
            let mut args = raw.split(|&b| b == 0).filter_map(|x| std::str::from_utf8(x).ok()).filter(|s| !s.is_empty());
            let name = args.next().and_then(|s| Path::new(s).file_name()?.to_str());
            if name == Some("dpkg") {
                let mut action = false;
                for arg in args {
                    if matches!(arg, "--unpack" | "--configure" | "--install" | "-i") { action = true; task.phase = "install".into(); }
                    else if action && !arg.starts_with('-') {
                        if let Some(name) = Path::new(arg).file_name().and_then(|n| n.to_str()).and_then(|n| n.split('_').next()).and_then(package_name) { task.name = name.into(); }
                        break;
                    }
                }
            }
        }
        let Some((file, offset)) = self.output.as_mut() else { return };
        let Ok(meta) = file.metadata() else { return };
        if meta.len() < *offset { *offset = 0; self.partial.clear(); }
        if meta.len().saturating_sub(*offset) > 32768 {
            *offset = meta.len() - 32768;
            self.partial.clear();
        }
        let mut bytes = [0; 8192];
        for _ in 0..4 {
            let Ok(n) = file.read_at(&mut bytes, *offset) else { break };
            if n == 0 { break; }
            *offset += n as u64;
            for b in &bytes[..n] {
                if matches!(*b, b'\r' | b'\n') {
                    if let Ok(s) = std::str::from_utf8(&self.partial) { apply_line(task, s); }
                    self.partial.clear();
                } else if self.partial.len() < 4096 { self.partial.push(*b); }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detects_upgrades_and_rejects_queries_simulations_and_option_values() {
        for (name,args, expected) in [
            ("pacman","-Syu", true), ("pacman","-Qi",false), ("pacman","-Syu --print",false),
            ("yay","",true), ("paru","-Syu",true), ("apt","-o X=Y full-upgrade",true),
            ("apt-get","-s dist-upgrade",false), ("apt","list --upgradable",false), ("apt","-o upgrade list",false),
            ("dnf","--refresh upgrade",true), ("dnf5","check-upgrade",false), ("zypper","--non-interactive dup",true),
            ("xbps-install","-Syu",true), ("xbps-install","-Sun",false), ("apk","upgrade",true), ("flatpak","update",true),
        ] {
            let args: Vec<_> = args.split_ascii_whitespace().map(str::to_string).collect();
            assert_eq!(is_upgrade(name, &args), expected, "{name} {args:?}");
        }
    }
    #[test]
    fn proves_only_the_fields_reported_in_output() {
        let mut t = Task::default();
        apply_line(&mut t, ":: Retrieving packages...");
        assert_eq!(t.phase, "download");
        apply_line(&mut t, "(2/10) upgrading linux-firmware  [####] 100%");
        assert_eq!((t.done_items,t.total_items,t.percent),(Some(1),Some(10),None));
        assert_eq!(t.name,"linux-firmware");
        apply_line(&mut t, "Progress: [ 37%]");
        assert_eq!(t.percent,Some(37.0));
        assert_eq!(t.eta,None);
    }
}
