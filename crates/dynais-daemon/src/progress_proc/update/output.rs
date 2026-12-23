use super::{package_name, packages, show_package, Task};
use std::fs::File;
use std::os::unix::fs::FileExt;
use std::path::Path;

pub(super) struct Log {
    file: File,
    offset: u64,
    partial: Vec<u8>,
}

impl Log {
    pub(super) fn new(file: File, offset: u64) -> Self {
        Self {
            file,
            offset,
            partial: Vec::new(),
        }
    }

    pub(super) fn tail(path: &Path) -> Option<Self> {
        let file = File::open(path).ok()?;
        let meta = file.metadata().ok()?;
        meta.is_file().then_some(Self::new(file, meta.len()))
    }

    pub(super) fn poll(&mut self, finished: bool, mut line: impl FnMut(&str)) {
        let Ok(meta) = self.file.metadata() else {
            return;
        };
        if meta.len() < self.offset {
            self.offset = 0;
            self.partial.clear();
        }
        if meta.len().saturating_sub(self.offset) > 65536 {
            self.offset = meta.len() - 65536;
            self.partial.clear();
        }
        let mut bytes = [0; 8192];
        for _ in 0..8 {
            let Ok(n) = self.file.read_at(&mut bytes, self.offset) else {
                break;
            };
            if n == 0 {
                break;
            }
            self.offset += n as u64;
            for &b in &bytes[..n] {
                if matches!(b, b'\r' | b'\n') {
                    if let Ok(s) = std::str::from_utf8(&self.partial) {
                        line(s);
                    }
                    self.partial.clear();
                } else if self.partial.len() < 4096 {
                    self.partial.push(b);
                }
            }
        }
        if finished && !self.partial.is_empty() {
            if let Ok(s) = std::str::from_utf8(&self.partial) {
                line(s);
            }
            self.partial.clear();
        }
    }
}

#[derive(Default)]
pub(super) struct Report {
    pub installed: bool,
    pub restart: bool,
}

fn after<'a>(text: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    prefixes
        .iter()
        .find_map(|prefix| text.strip_prefix(prefix))
        .map(str::trim_start)
}

fn counted(line: &str) -> Option<(u64, u64, &str)> {
    let (left, right) = if line.starts_with('[') {
        ('[', ']')
    } else {
        ('(', ')')
    };
    let (counts, rest) = line.strip_prefix(left)?.split_once(right)?;
    let (i, n) = counts.split_once('/')?;
    let (i, n) = (i.trim().parse().ok()?, n.trim().parse().ok()?);
    (i > 0 && i <= n).then_some((i, n, rest.trim_start_matches([' ', ':'])))
}

fn apt(line: &str) -> Option<(&'static str, &str)> {
    if let Some(row) = after(line, &["Get:", "İndir:", "Al:"]) {
        // Get:1 URI suite/component arch package [arch] version [size]
        let mut fields = row.split_ascii_whitespace();
        fields.next()?.parse::<u32>().ok()?;
        let uri = fields.next()?;
        if !uri.contains(':') {
            return None;
        }
        fields.next()?;
        let arch = fields.next()?;
        if matches!(
            arch,
            "InRelease" | "Release" | "Packages" | "Sources" | "Translation-en"
        ) {
            return None;
        }
        let name = fields.next()?;
        let version_or_arch = fields.next()?;
        if version_or_arch.starts_with('[')
            || matches!(
                name,
                "Packages" | "Sources" | "Contents" | "DEP-11" | "Components"
            )
            || name.starts_with("Translation-")
        {
            return None;
        }
        return Some(("download", package_name(name)?));
    }
    if let Some(text) = after(line, &["Unpacking ", "Setting up "]) {
        return Some(("install", package_name(text)?));
    }
    // dpkg.log: date time action [state] package:arch ...
    let mut words = line.split_ascii_whitespace();
    if words.next()?.len() != 10 || words.next()?.len() != 8 {
        return None;
    }
    match words.next()? {
        "upgrade" | "install" | "configure" => (),
        "status" if words.next()? == "installed" => (),
        _ => return None,
    }
    Some(("install", package_name(words.next()?)?))
}

fn rpm_label(text: &str) -> Option<&str> {
    let file = text
        .split_ascii_whitespace()
        .next()?
        .trim_end_matches([':', ',']);
    let stem = file.strip_suffix(".rpm").unwrap_or(file);
    let stem = stem
        .split_once(':')
        .filter(|(epoch, _)| epoch.bytes().all(|b| b.is_ascii_digit()))
        .map_or(stem, |(_, name)| name);
    package_name(packages::rpm_name(stem).unwrap_or(stem))
}

fn rpm<'a>(line: &'a str, text: &'a str) -> Option<(&'static str, &'a str)> {
    if let Some((_, fields)) = line.split_once("|install|") {
        return Some(("install", package_name(fields.split('|').next()?.trim())?));
    }
    if let Some(pkg) = after(
        text,
        &[
            "Retrieving package ",
            "Retrieving: ",
            "Downloading: ",
            "Downloading ",
        ],
    ) {
        if pkg.starts_with("Packages") || pkg.starts_with("metadata") {
            return None;
        }
        return Some(("download", rpm_label(pkg)?));
    }
    if let Some(pkg) = after(
        text,
        &[
            "Installing:",
            "Upgrading:",
            "Updating:",
            "Installing ",
            "Upgrading ",
            "Updating ",
            "Reinstalling ",
        ],
    ) {
        // DNF also uses "Installing:" in the transaction proposal and "Updating and loading repositories".
        let pkg = pkg.trim_start_matches(':').trim_start();
        if pkg.starts_with("and loading")
            || pkg.starts_with("repositories")
            || pkg.starts_with("metadata")
            || pkg.ends_with(':')
        {
            return None;
        }
        return Some(("install", rpm_label(pkg)?));
    }
    for mark in ["Installed: ", "Updated: ", "Upgraded: ", "Reinstalled: "] {
        if let Some((_, pkg)) = line.split_once(mark) {
            return Some(("install", rpm_label(pkg)?));
        }
    }
    let first = text.split_ascii_whitespace().next()?;
    if first.ends_with(".rpm") || (line.starts_with('[') && packages::rpm_name(first).is_some()) {
        return Some(("download", rpm_label(first)?));
    }
    None
}

fn package_event<'a>(
    manager: &str,
    line: &'a str,
    text: &'a str,
) -> Option<(&'static str, &'a str)> {
    match manager {
        "pacman" | "yay" | "paru" => {
            if let Some(file) = line.strip_suffix(" downloading...") {
                return Some((
                    "download",
                    packages::pacman_name(file).and_then(package_name)?,
                ));
            }
            let pkg = after(
                text,
                &["upgrading ", "installing ", "downgrading ", "reinstalling "],
            )?;
            Some(("install", package_name(pkg.trim_end_matches("..."))?))
        }
        "apt" | "apt-get" | "aptitude" | "nala" => apt(line),
        "dnf" | "dnf5" | "dnf4" | "dnf-3" | "yum" | "microdnf" | "zypper" => rpm(line, text),
        "apk" => {
            let action = line.split_once(") ").map_or(text, |(_, action)| action);
            let pkg = after(
                action,
                &["Upgrading ", "Installing ", "Downgrading ", "Reinstalling "],
            )?;
            Some(("install", package_name(pkg)?))
        }
        "xbps-install" => {
            let token = text.split_ascii_whitespace().next()?.trim_end_matches(':');
            let phase = if token.ends_with(".xbps") || text.contains(" downloading") {
                "download"
            } else if text.contains(" updating ")
                || text.contains(" unpacking ")
                || text.contains(" configuring ")
                || text.contains(" updated successfully")
            {
                "install"
            } else {
                return None;
            };
            Some((
                phase,
                package_name(packages::versioned_name(token).unwrap_or(token))?,
            ))
        }
        "eopkg" => {
            if let Some(pkg) = after(text, &["Downloading ", "Fetching "]) {
                let token = pkg.split_ascii_whitespace().next()?;
                let name = if token.ends_with(".eopkg") {
                    packages::archive_name(token)?
                } else {
                    package_name(token)?
                };
                return Some(("download", name));
            }
            let pkg = after(text, &["Upgrading ", "Installing ", "Setting up "])?;
            Some(("install", package_name(pkg.trim_end_matches("..."))?))
        }
        "nixos-rebuild" => {
            let (phase, path) = if let Some(path) = line.strip_prefix("copying path '") {
                ("download", path)
            } else {
                ("install", line.strip_prefix("building '")?)
            };
            Some((phase, packages::nix_name(path.split('\'').next()?)?))
        }
        "rpm-ostree" => {
            if let Some(pkg) = after(
                text,
                &["Upgraded: ", "Added: ", "Installing: ", "Upgrading: "],
            ) {
                return Some(("install", rpm_label(pkg)?));
            }
            // rpm-ostree lists changes as "kernel 6.11-1 -> 6.11-2".
            let (before, _) = text.split_once(" -> ")?;
            let (name, version) = before.split_once(' ')?;
            if !version.trim_start().as_bytes().first()?.is_ascii_digit() {
                return None;
            }
            Some(("install", package_name(name)?))
        }
        "flatpak" => {
            let pkg = after(text, &["Updating ", "Installing "])?;
            let pkg = pkg.split_once(": ").map_or(pkg, |(_, app)| app);
            let reference = pkg.split_once("...").map_or(pkg, |(head, _)| head);
            let reference = after(reference, &["app/", "runtime/"]).unwrap_or(reference);
            let name = package_name(reference.split('/').next()?)?;
            name.contains('.').then_some(("install", name))
        }
        "snap" => {
            let pkg = line.strip_prefix("Download snap \"")?.split('"').next()?;
            Some(("download", package_name(pkg)?))
        }
        "emerge" => {
            let (_, pkg) = line
                .split_once(") ")
                .filter(|_| line.contains("emerg") || line.contains("Merging"))?;
            let name = pkg.split_ascii_whitespace().next()?.split_once('/')?.1;
            Some((
                "install",
                package_name(packages::versioned_name(name).unwrap_or(name))?,
            ))
        }
        _ => None,
    }
}

pub(super) fn parse_line(task: &mut Task, line: &str) -> Report {
    let line = line.trim();
    let mut report = Report::default();
    let manager = task.manager.as_deref().unwrap_or("");
    if line.starts_with(":: Retrieving packages") || line.starts_with("Downloading Packages:") {
        task.phase = "download".into();
    }
    if let Some(pct) = line
        .strip_prefix("Progress: [")
        .and_then(|s| s.split_once('%'))
        .and_then(|(s, _)| s.trim().parse::<u8>().ok())
        .filter(|v| *v <= 100)
    {
        task.percent = Some(f64::from(pct));
    }
    if line.contains("Reboot is required")
        || line.starts_with("Reboot required")
        || line.contains("System restart required")
        || line.contains("System reboot required")
        || line.contains("Run \"systemctl reboot\"")
        || line.contains("Run 'systemctl reboot'")
    {
        report.restart = true;
    }
    let count = counted(line);
    let text = count.map_or(line, |(_, _, rest)| rest);
    if let Some((phase, name)) = package_event(manager, line, text) {
        show_package(task, phase, name);
        report.installed = phase == "install";
        if let Some((i, n, _)) = count {
            task.total_items = Some(n);
            task.done_items = Some(i - 1);
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_manager_output_and_native_journals() {
        for (manager, line, phase, name) in [
            ("apt-get", "Get:7 http://mirror/debian stable/main amd64 libssl3 amd64 3.0 [2 MB]", "download", "libssl3"),
            ("apt", "2026-12-21 13:20:19 status installed libc6:amd64 2.40", "install", "libc6:amd64"),
            ("nala", "Unpacking systemd (258) over (257) ...", "install", "systemd"),
            ("dnf", "(1/5): kernel-core-6.1-2.fc39.x86_64.rpm 1 MB/s", "download", "kernel-core"),
            ("dnf5", "[ 1/10] libgcc-0:14.1.1-6.fc41.x86_64 100%", "download", "libgcc"),
            ("dnf5", "[ 3/10] Upgrading libgcc-0:14.1.1-6.fc41.x86_64", "install", "libgcc"),
            ("yum", "Dec 10 00:30:00 Updated: 1:openssl-libs-1.0-1.el7.x86_64", "install", "openssl-libs"),
            ("zypper", "Retrieving package libfoo-2.0-1.x86_64 (1/2)", "download", "libfoo"),
            ("zypper", "2026-12-21 13:20:19|install|libfoo|2.0-1|x86_64|", "install", "libfoo"),
            ("xbps-install", "libfoo-1.2_3.x86_64.xbps: 100%", "download", "libfoo"),
            ("xbps-install", "libfoo-1.2_3: unpacking ...", "install", "libfoo"),
            ("apk", "(2/5) Upgrading musl (1.2 -> 1.3)", "install", "musl"),
            ("eopkg", "Upgrading firefox from 1 to 2", "install", "firefox"),
            ("rpm-ostree", "  kernel-core 6.11-1 -> 6.11-2", "install", "kernel-core"),
            ("nixos-rebuild", "copying path '/nix/store/0123456789abcdef0123456789abcdef-firefox-140.0' from 'https://cache.nixos.org'...", "download", "firefox-140.0"),
            ("emerge", "1000: >>> emerge (1 of 2) sys-apps/foo-bar-1.2 to /", "install", "foo-bar"),
            ("flatpak", "Updating app/org.example.App/x86_64/stable", "install", "org.example.App"),
            ("snap", "Download snap \"firefox\" (123)", "download", "firefox"),
        ] {
            let mut task = Task { manager: Some(manager.into()), ..Task::default() };
            parse_line(&mut task, line);
            assert_eq!((task.phase.as_str(),task.name.as_str()), (phase, name), "{manager}: {line}");
        }
    }

    #[test]
    fn no_changes_and_repository_metadata_are_not_package_installs() {
        for (manager, line) in [
            (
                "apt-get",
                "Get:1 https://mirror/debian stable InRelease [123 kB]",
            ),
            (
                "apt-get",
                "Get:2 https://mirror/debian stable/main amd64 Packages [123 kB]",
            ),
            ("dnf5", "Updating and loading repositories:"),
            ("rpm-ostree", "No upgrade available."),
            ("apk", "OK: 50 MiB in 28 packages"),
            ("pacman", "core downloading..."),
        ] {
            let mut task = Task {
                manager: Some(manager.into()),
                ..Task::default()
            };
            let report = parse_line(&mut task, line);
            assert!(
                !report.installed && !report.restart && task.name.is_empty(),
                "{line}"
            );
        }
    }
}
