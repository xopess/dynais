use super::{descendants, Task};
use crate::progress::{location, Location};
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileTypeExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::Instant;

pub(super) struct Transfer {
    command: String,
    sources: Vec<PathBuf>,
    destination: Option<PathBuf>,
    single: bool,
    target_dir: bool,
    previous: Option<(PathBuf, u64, Instant)>,
}

// Separate option values from operands. Ambiguous invocations still get an activity card.
fn operands(args: &[String], rsync: bool) -> Option<(Vec<&str>, Option<&str>, bool)> {
    let mut files = Vec::new();
    let mut target = None;
    let mut target_file = false;
    let mut it = args.iter();
    let mut literal = false;
    while let Some(a) = it.next() {
        if literal || a == "-" || !a.starts_with('-') {
            files.push(a.as_str());
        } else if a == "--" {
            literal = true;
        } else if !rsync && (a == "-t" || a == "--target-directory") {
            target = Some(it.next()?.as_str());
        } else if !rsync && a.starts_with("--target-directory=") {
            target = a.split_once('=').map(|(_, value)| value);
        } else if !rsync && a.starts_with("-t") && a.len() > 2 {
            target = Some(&a[2..]);
        } else if a == "-T" && !rsync || a == "--no-target-directory" {
            target_file = true;
        } else if matches!(a.as_str(), "--suffix" | "-S") && !rsync
            || rsync && matches!(a.as_str(), "--bwlimit" | "--block-size" | "--rsh" | "--rsync-path" | "--exclude" | "--include" | "--filter" | "--exclude-from" | "--include-from" | "--max-size" | "--min-size" | "--timeout" | "--contimeout" | "--port" | "--partial-dir" | "--temp-dir" | "--backup-dir" | "--chmod" | "--chown" | "--out-format" | "--log-file" | "--log-file-format" | "--remote-option" | "--compress-level" | "--info" | "--debug" | "--stop-after" | "--stop-at" | "-B" | "-e" | "-f" | "-M" | "-T" | "-@") {
            it.next()?;
        } else if rsync && (a.starts_with("--files-from") || a.starts_with("--compare-dest") || a.starts_with("--copy-dest") || a.starts_with("--link-dest") || a == "--server" || a == "--list-only" || a == "--dry-run" || !a.starts_with("--") && a.contains('n')) {
            return None;
        } else if a.starts_with("--") && !a.contains('=') {
            // Unknown long options may consume the next argument.
            if !matches!(a.as_str(), "--archive" | "--recursive" | "--verbose" | "--progress" | "--human-readable" | "--inplace" | "--partial" | "--append" | "--append-verify" | "--update" | "--compress" | "--delete" | "--delete-after" | "--delete-before" | "--delete-during" | "--stats" | "--whole-file" | "--protect-args" | "--ignore-existing" | "--relative" | "--links" | "--perms" | "--times" | "--devices" | "--specials" | "--no-clobber" | "--force" | "--interactive" | "--preserve" | "--dereference" | "--no-dereference" | "--one-file-system" | "--reflink" | "--backup" | "--remove-destination") {
                return None;
            }
        }
    }
    Some((files, target, target_file))
}

fn remote(path: &str) -> bool {
    path.find(':').is_some_and(|colon| !path[..colon].contains('/')) || path.contains("://")
}

fn display_remote(path: &str) -> String {
    // Hide the optional user/password portion of remote rsync operands.
    let without_scheme = path.strip_prefix("rsync://").unwrap_or(path);
    let authority_end = without_scheme.find('/').unwrap_or(without_scheme.len());
    let authority = &without_scheme[..authority_end];
    format!("{}{}", authority.rsplit('@').next().unwrap_or(""), &without_scheme[authority_end..])
}

impl Transfer {
    pub(super) fn new(pid: i32, command: &str, args: &[String], task: &mut Task) -> Self {
        let mut result = Self { command: command.into(), sources: Vec::new(), destination: None, target_dir: false, single: false, previous: None };
        let Some((mut operands, target, target_file)) = operands(args, command == "rsync") else { return result };
        let Some(dest) = target.or_else(|| operands.pop()) else { return result };
        if operands.is_empty() { return result; }
        let is_remote = |operand: &str| match command {
            "rsync" => remote(operand),
            "gio-copy" | "gio-move" => location(operand) == Location::Remote,
            _ => false,
        };
        let remote_source = operands.iter().all(|operand| is_remote(operand));
        let remote_dest = is_remote(dest);
        if task.phase == "copy" {
            if remote_source && !remote_dest { task.phase = "download".into(); }
            if remote_dest && operands.iter().all(|operand| !is_remote(operand)) { task.phase = "upload".into(); }
        }
        let Ok(cwd) = fs::read_link(format!("/proc/{pid}/cwd")) else { return result };
        if remote_dest {
            task.destination = if command == "rsync" { Some(display_remote(dest)) } else { None };
        } else {
            let path = cwd.join(dest);
            result.target_dir = !target_file && (target.is_some() || path.is_dir() || dest.ends_with('/'));
            task.destination = Some(path.to_string_lossy().into_owned());
            result.destination = Some(path);
        }
        if operands.len() == 1 {
            let operand = operands[0];
            let name = if is_remote(operand) { operand.split(['?', '#']).next().unwrap_or("").rsplit([':', '/']).next() } else { Path::new(operand).file_name().and_then(|n| n.to_str()) };
            if let Some(name) = name.filter(|s| !s.is_empty()) { task.name = name.into(); }
        }
        if operands.len() > 256 || operands.iter().any(|s| is_remote(s)) { return result; }
        result.sources = operands.into_iter().map(|s| cwd.join(s)).collect();
        if result.sources.len() == 1 {
            if let Ok(meta) = fs::metadata(&result.sources[0]) {
                result.single = meta.is_file();
                if result.single {
                    task.total_bytes = Some(meta.len());
                    task.total_items = Some(1);
                }
            }
        } else if command != "rsync" {
            let sum = result.sources.iter().try_fold(0_u64, |acc, p| {
                let m = fs::metadata(p).ok()?;
                if m.is_file() { acc.checked_add(m.len()) } else { None }
            });
            if sum.is_some() { task.total_items = Some(result.sources.len() as u64); }
            task.total_bytes = sum;
        }
        result
    }

    fn target_path(&self, source: &Path) -> Option<PathBuf> {
        let dest = self.destination.as_ref()?;
        if self.target_dir { Some(dest.join(source.file_name()?)) } else { Some(dest.clone()) }
    }

    fn matches_destination(&self, path: &Path) -> bool {
        let Some(dest) = &self.destination else { return false };
        if self.single {
            let Some(exact) = self.target_path(&self.sources[0]) else { return false };
            if path == exact { return true; }
            return self.command == "rsync" && path.parent() == exact.parent()
                && exact.file_name().zip(path.file_name()).is_some_and(|(base, found)| {
                    let name = found.to_string_lossy();
                    name.strip_prefix('.').and_then(|s| s.strip_prefix(base.to_string_lossy().as_ref()))
                        .and_then(|s| s.strip_prefix('.')).is_some_and(|suffix| suffix.len() == 6 && suffix.bytes().all(|b| b.is_ascii_alphanumeric()))
                });
        }
        path == dest || path.starts_with(dest)
    }

    pub(super) fn sample(&mut self, pid: i32, task: &mut Task, now: Instant) {
        let mut pids = vec![pid];
        if self.command == "rsync" { descendants(pid, &mut pids, 0); }
        let mut found = None;
        'processes: for child in pids {
            let Ok(fds) = fs::read_dir(format!("/proc/{child}/fd")) else { continue };
            for f in fds.flatten().take(256) {
                let Ok(path) = fs::read_link(f.path()) else { continue };
                if !path.is_absolute() || !self.matches_destination(&path) { continue; }
                let Ok(info) = fs::read_to_string(format!("/proc/{child}/fdinfo/{}", f.file_name().to_string_lossy())) else { continue };
                let flags = info.lines().find_map(|s| u64::from_str_radix(s.strip_prefix("flags:")?.trim(), 8).ok());
                if !flags.is_some_and(|v| v & libc::O_ACCMODE as u64 != 0) { continue; }
                let Some(pos) = info.lines().find_map(|s| s.strip_prefix("pos:")?.trim().parse::<u64>().ok()) else { continue };
                let Ok(meta) = fs::metadata(f.path()) else { continue };
                if !meta.is_file() { continue; }
                found = Some((path, pos));
                break 'processes;
            }
        }
        // A closed fd or an intervening rename gives no current rate.
        task.rate = None;
        task.eta = None;
        if let Some((path, pos)) = found {
            if !self.single { task.name = path.file_name().unwrap_or_default().to_string_lossy().into_owned(); }
            if let Some((old_path, old_pos, then)) = &self.previous {
                let elapsed = now.duration_since(*then).as_secs_f64();
                if old_path == &path && pos >= *old_pos && elapsed > 0.0 {
                    task.rate = Some((pos - old_pos) as f64 / elapsed);
                }
            }
            if self.single && task.total_bytes.is_some_and(|n| pos <= n) {
                task.done_bytes = Some(pos);
                let total = task.total_bytes.unwrap_or(0);
                if total > 0 { task.percent = Some(100.0 * pos as f64 / total as f64); }
                task.eta = task.rate.filter(|r| *r > 0.0).map(|r| ((total - pos) as f64 / r).ceil() as u64);
                task.done_items = Some(0);
            }
            self.previous = Some((path, pos, now));
        } else {
            self.previous = None;
        }
    }

    // An unobservable target or a directory tree cannot yield a durability claim.
    pub(super) fn pending(&self) -> Option<bool> {
        if self.sources.is_empty() || !self.single && self.sources.len() == 1 { return None; }
        let mut seen = HashSet::new();
        for source in &self.sources {
            let path = self.target_path(source)?;
            if seen.insert(path.clone()) && super::writeback_pending(&path)? { return Some(true); }
        }
        Some(false)
    }
}

// cachestat(2) only observes the target inode; it never requests writeback.
// The common syscall table numbers apply to these Linux architectures.
pub(super) fn writeback_pending(path: &Path) -> Option<bool> {
    #[cfg(any(all(target_arch="x86_64", target_pointer_width="64"), target_arch="x86", target_arch="aarch64", target_arch="arm", target_arch="riscv64", target_arch="s390x", target_arch="powerpc64", target_arch="loongarch64"))]
    {
        let meta = fs::symlink_metadata(path).ok()?;
        if !meta.is_file() || meta.file_type().is_block_device() { return None; }
        let file = OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY).open(path).ok()?;
        if !file.metadata().ok()?.is_file() { return None; }
        let range = [0_u64; 2];
        let mut stat = [0_u64; 5];
        let rc = unsafe { libc::syscall(451, file.as_raw_fd(), range.as_ptr(), stat.as_mut_ptr(), 0_u32) };
        (rc == 0).then(|| stat[1] != 0 || stat[2] != 0)
    }
    #[cfg(not(any(all(target_arch="x86_64", target_pointer_width="64"), target_arch="x86", target_arch="aarch64", target_arch="arm", target_arch="riscv64", target_arch="s390x", target_arch="powerpc64", target_arch="loongarch64")))]
    { let _ = path; None }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direction_changes_copy_labels_only_for_remote_endpoints() {
        for (command, src, dest, phase, expected) in [
            ("rsync", "host:/file", "/tmp/file", "copy", "download"),
            ("rsync", "/tmp/file", "host:/file", "copy", "upload"),
            ("gio-copy", "https://example.invalid/file", "/tmp/file", "copy", "download"),
            ("gio-move", "/tmp/file", "sftp://example.invalid/file", "move", "move"),
            ("cp", "literal:name", "/tmp/file", "copy", "copy"),
        ] {
            let mut task = Task { phase: phase.into(), ..Task::default() };
            Transfer::new(std::process::id() as i32, command, &[src.into(), dest.into()], &mut task);
            assert_eq!(task.phase, expected);
        }
    }
    #[test]
    fn option_operands_and_remote_credentials() {
        let args = ["--bwlimit", "128", "--", "one file", "two"].map(str::to_string);
        assert_eq!(operands(&args, true), Some((vec!["one file", "two"], None, false)));
        let args = ["-t", "/tmp/dest", "--", "-file"].map(str::to_string);
        assert_eq!(operands(&args, false), Some((vec!["-file"], Some("/tmp/dest"), false)));
        assert_eq!(display_remote("rsync://user:password@host/module/file"), "host/module/file");
    }
}
