//! Read-only, unprivileged CLI activity observer. The idle worker blocks in
//! poll(2); only an execution candidate or a running operation triggers sampling.
use crate::progress::Task;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::CString;
use std::fs;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::{ffi::OsStrExt, fs::MetadataExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

mod pacman;
mod transfer;
mod update;
use transfer::Transfer;
pub(crate) use update::{show_package, Update};

const COMMANDS: &[&str] = &[
    "cp", "mv", "rm", "rsync", "gio", "pacman", "yay", "paru", "apt", "apt-get", "aptitude", "nala",
    "dnf", "dnf5", "dnf4", "dnf-3", "microdnf", "yum", "zypper", "xbps-install", "apk", "eopkg",
    "nixos-rebuild", "rpm-ostree", "emerge", "flatpak", "snap",
];
const GRACE: Duration = Duration::from_millis(2500);
const SAMPLE: Duration = Duration::from_millis(700);
const TERMINAL: Duration = Duration::from_secs(3);

pub(crate) fn writeback_pending(path: &Path) -> Option<bool> { transfer::writeback_pending(path) }

#[derive(Clone)]
struct Entry { ppid: i32, start: u64, comm: String, zombie: bool, exit_status: Option<i32> }

fn entry(pid: i32) -> Option<Entry> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let (_, rest) = stat.split_once('(')?;
    let (comm, fields) = rest.rsplit_once(") ")?;
    let mut f = fields.split_whitespace();
    let zombie = matches!(f.next()?, "X" | "Z" | "x");
    let ppid = f.next()?.parse().ok()?;
    let start = f.nth(17)?.parse().ok()?;
    let exit_status = if zombie { f.nth(29).and_then(|s| s.parse().ok()) } else { None };
    Some(Entry { ppid, start, comm: comm.into(), zombie, exit_status })
}

// The front ends of these commands fork single-threaded transfer/package helpers.
// Running work is sampled using just this bounded subtree.
fn descendants(pid: i32, out: &mut Vec<i32>, depth: usize) {
    if depth >= 6 || out.len() >= 96 { return; }
    let Ok(children) = fs::read_to_string(format!("/proc/{pid}/task/{pid}/children")) else { return };
    for child in children.split_whitespace().filter_map(|p| p.parse::<i32>().ok()) {
        if out.len() >= 96 { break; }
        if !out.contains(&child) { out.push(child); descendants(child, out, depth + 1); }
    }
}

fn pid_fd(pid: i32) -> Option<OwnedFd> {
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0_u32) };
    (fd >= 0).then(|| unsafe { OwnedFd::from_raw_fd(fd as i32) })
}

fn exit_code(fd: &OwnedFd) -> Option<i32> {
    // Newer pidfs exposes the retained wait status even when the real parent
    // immediately reaped the process. Older kernels fail cleanly with ENOTTY.
    let mut info: libc::pidfd_info = unsafe { std::mem::zeroed() };
    info.mask = u64::from(libc::PIDFD_INFO_EXIT);
    let rc = unsafe { libc::ioctl(fd.as_raw_fd(), libc::PIDFD_GET_INFO, &mut info) };
    (rc == 0 && info.mask & u64::from(libc::PIDFD_INFO_EXIT) != 0).then_some(info.exit_code)
}

fn terminal(status: Option<i32>, command: &str) -> &'static str {
    if let Some(s) = status {
        if libc::WIFEXITED(s) {
            return match libc::WEXITSTATUS(s) {
                0 => "completed",
                102 if command == "zypper" => "completed",
                130 => "cancelled",
                20 if command == "rsync" => "cancelled",
                _ => "failed",
            };
        }
        if libc::WIFSIGNALED(s) {
            return if matches!(libc::WTERMSIG(s), libc::SIGINT | libc::SIGQUIT | libc::SIGTERM | libc::SIGHUP) { "cancelled" } else { "failed" };
        }
    }
    "ended"
}

struct Candidate { command: String, args: Vec<String>, kind: &'static str, phase: &'static str }

fn cmdline(pid: i32, comm: &str) -> Option<Candidate> {
    // Interpreted package managers retain their script's name in comm on Linux.
    let interpreter = ["python", "sh", "bash", "dash", "perl", "ruby", "busybox", "coreutils", "uutils"];
    if !COMMANDS.contains(&comm) && !interpreter.iter().any(|n| comm == *n || *n == "python" && comm.starts_with("python")) { return None; }
    let raw = fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let mut args = raw.split(|&b| b == 0).map(|s| String::from_utf8_lossy(s).into_owned()).collect::<Vec<_>>();
    if raw.ends_with(&[0]) { args.pop(); }
    let first = Path::new(args.first()?).file_name()?.to_str()?;
    let index = if COMMANDS.contains(&first) { 0 } else if interpreter.iter().any(|n| first == *n || *n == "python" && first.starts_with("python")) { 1 } else { return None };
    let program = Path::new(args.get(index)?).file_name()?.to_str()?.to_owned();
    if !COMMANDS.contains(&program.as_str()) { return None; }
    let mut args = args.split_off(index + 1);
    let (command, kind, phase) = match program.as_str() {
        "gio" => {
            let op = args.first()?.as_str();
            let (c, phase) = match op {
                "copy" => ("gio-copy", "copy"), "move" => ("gio-move", "move"),
                "remove" => ("rm", "delete"), "trash" => ("trash", "trash"),
                _ => return None,
            };
            args.remove(0);
            if args.iter().any(|a| matches!(a.as_str(), "--help" | "--version")) { return None; }
            if c == "trash" && args.iter().any(|a| matches!(a.as_str(), "--list" | "-l" | "--restore")) { return None; }
            let phase = if c == "trash" && args.iter().any(|a| a == "--empty") { "delete" } else { phase };
            (c.to_string(), "transfer", phase)
        }
        "rm" if !args.is_empty() && !args.iter().any(|s| matches!(s.as_str(), "--help" | "--version")) =>
            (program, "transfer", "delete"),
        "rsync" | "cp" | "mv" => {
            if args.len() < 2 || args.iter().any(|s| matches!(s.as_str(), "--help" | "--version") || program == "rsync" && (matches!(s.as_str(), "--server" | "--daemon" | "--list-only" | "--dry-run") || s.starts_with('-') && !s.starts_with("--") && s.contains('n'))) { return None; }
            let phase = if program == "mv" { "move" } else { "copy" };
            (program, "transfer", phase)
        }
        _ if update::is_upgrade(&program, &args) => (program, "update", "update"),
        _ => return None,
    };
    if kind == "transfer" && fs::metadata(format!("/proc/{pid}")).ok()?.uid() != unsafe {libc::getuid()} { return None; }
    Some(Candidate { command, args, kind, phase })
}

enum Source { Transfer(Transfer), Removal, Update(Update) }
struct Activity {
    command: String, task: Task, source: Source, fd: Option<OwnedFd>,
    first: Instant, visible: bool, ended: Option<Instant>, flushing: Option<Instant>,
    restart_pending: bool,
}

fn update_result(phase: &'static str, committed: bool, changed: bool) -> (&'static str, bool) {
    // A root-owned process may not expose its exit code. Never override a known failure.
    let phase = if phase == "ended" && committed { "completed" } else { phase };
    (phase, (committed || changed) && phase == "completed")
}

#[test]
fn updates_require_commit_or_success_with_package_changes() {
    assert_eq!(terminal(Some(102 << 8), "zypper"), "completed");
    assert_eq!(terminal(Some(102 << 8), "apt-get"), "failed");
    assert_eq!(update_result("ended", true, false), ("completed", true));
    assert!(update_result("completed", true, false).1);
    assert!(update_result("completed", false, true).1);
    assert!(!update_result("ended", false, true).1);
    assert!(!update_result("completed", false, false).1);
    for phase in ["cancelled", "failed"] {
        assert_eq!(update_result(phase, true, false), (phase, false));
    }
}

impl Activity {
    fn new(pid: i32, start: u64, c: Candidate, now: Instant) -> Self {
        let mut task = Task { key: format!("proc:{pid}:{start}"), kind: c.kind.into(), name: c.command.clone(), phase: c.phase.into(), ..Task::default() };
        let source = match c.phase {
            "delete" | "trash" => Source::Removal,
            _ if c.kind == "transfer" => Source::Transfer(Transfer::new(pid, &c.command, &c.args, &mut task)),
            _ => {
                task.manager = Some(std::mem::take(&mut task.name));
                Source::Update(Update::external(pid, &c.command, &c.args))
            }
        };
        Self { command:c.command, task, source, fd:pid_fd(pid), first:now, visible:false, ended:None, flushing:None, restart_pending: false }
    }

    fn tick(&mut self, pid: i32, start: u64, now: Instant) -> bool {
        if let Some(done) = self.ended {
            let elapsed = now.duration_since(done);
            // Let the last package names remain visible before the notification takes the island.
            self.task.restart_notice = self.restart_pending && elapsed >= SAMPLE;
            return elapsed < TERMINAL;
        }
        let current = entry(pid).filter(|s| s.start == start);
        if self.flushing.is_none() && current.as_ref().is_some_and(|s| !s.zombie) {
            match &mut self.source {
                Source::Transfer(f) => f.sample(pid, &mut self.task, now),
                Source::Update(u) => u.sample(pid, &mut self.task),
                Source::Removal => {},
            }
            self.visible |= now.duration_since(self.first) >= GRACE;
            return true;
        }
        let status = self.fd.as_ref().and_then(exit_code).or_else(|| current.and_then(|s| s.exit_status));
        let mut phase = if self.flushing.is_some() { "completed" } else { terminal(status, &self.command) };
        if let Source::Update(update) = &mut self.source {
            let (committed, changed) = update.finish(&mut self.task);
            let reboot_required = self.command == "zypper"
                && status.is_some_and(|s| libc::WIFEXITED(s) && libc::WEXITSTATUS(s) == 102);
            (phase, self.restart_pending) = update_result(phase, committed || reboot_required, changed);
            self.visible |= self.restart_pending;
        }
        if !self.visible { return false; }
        self.task.rate = None;
        self.task.eta = None;
        if phase == "completed" {
            if let Source::Transfer(source) = &self.source {
                match source.pending() {
                    Some(false) => {}
                    Some(true) if now.duration_since(*self.flushing.get_or_insert(now)) < Duration::from_secs(300) => {
                        self.task.phase = "flushing".into();
                        return true;
                    }
                    _ => phase = "ended",
                }
            }
        }
        self.task.phase = phase.into();
        self.ended = Some(now);
        true
    }
}

type Active = BTreeMap<(i32,u64), Activity>;
fn discover(active: &mut Active, now: Instant) {
    let Ok(procs) = fs::read_dir("/proc") else { return };
    let mut table = HashMap::new();
    let mut candidates = HashMap::new();
    for e in procs.flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<i32>().ok()) else {continue};
        let Some(info) = entry(pid) else { continue };
        if !info.zombie {
            if let Some(c) = cmdline(pid, &info.comm) { candidates.insert(pid, c); }
        }
        table.insert(pid, info);
    }
    let groups: HashMap<_,_> = candidates.iter().map(|(&pid,c)| (pid,c.kind)).collect();
    for (pid, c) in candidates {
        let Some(info) = table.get(&pid) else { continue };
        if active.contains_key(&(pid,info.start)) { continue; }
        if c.kind == "update" && crate::distro_update::owns_process(pid) { continue; }
        // A top-level yay/paru owns its pacman transaction and a local rsync owns its receiver.
        let mut parent = info.ppid;
        let mut nested = false;
        for _ in 0..32 {
            // A daemon-owned update already publishes its own authenticated
            // stage. Do not duplicate it via the passive /proc observer.
            if c.kind == "update" && crate::distro_update::owns_process(parent) { nested = true; break; }
            if groups.get(&parent) == Some(&c.kind) { nested = true; break; }
            let Some(i) = table.get(&parent) else {break};
            if parent <= 1 {break;}
            parent = i.ppid;
        }
        // Package-manager runs from a terminal use the normal observer.
        if !nested {
            active.insert((pid, info.start), Activity::new(pid, info.start, c, now));
        }
    }
}

struct Watch {
    fd: OwnedFd,
    directories: HashMap<i32, PathBuf>,
    files: HashMap<i32, PathBuf>,
}
impl Watch {
    fn add(fd: &OwnedFd, path: &Path, mask: u32) -> Option<i32> {
        let p = CString::new(path.as_os_str().as_bytes()).ok()?;
        let wd = unsafe { libc::inotify_add_watch(fd.as_raw_fd(), p.as_ptr(), mask) };
        (wd >= 0).then_some(wd)
    }
    fn new() -> Option<Self> {
        let mut paths: Vec<_> = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect())
            .unwrap_or_default();
        paths.extend(
            [
                "/bin",
                "/usr/bin",
                "/sbin",
                "/usr/sbin",
                "/usr/local/bin",
                "/usr/local/sbin",
            ]
            .map(PathBuf::from),
        );
        Self::from_paths(paths)
    }
    fn from_paths(paths: Vec<PathBuf>) -> Option<Self> {
        let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
        if fd < 0 {
            return None;
        }
        let fd = unsafe { OwnedFd::from_raw_fd(fd) };
        let mut unique = HashSet::new();
        let mut watch = Self {
            fd,
            directories: HashMap::new(),
            files: HashMap::new(),
        };
        for path in paths {
            if !path.is_absolute() {
                continue;
            }
            let Ok(real) = fs::canonicalize(&path) else {
                continue;
            };
            if real == Path::new("/nix/store") || !unique.insert(real.clone()) {
                continue;
            }
            // Immutable store outputs need no directory watch. Still watch
            // individual executables reached via Nix profile symlinks.
            if !real.starts_with("/nix/store") {
                if let Some(wd) = Self::add(&watch.fd, &path, libc::IN_MOVED_TO | libc::IN_CREATE) {
                    watch.directories.insert(wd, path.clone());
                }
            }
            for cmd in COMMANDS {
                watch.track(path.join(cmd));
            }
        }
        Some(watch)
    }
    fn track(&mut self, path: PathBuf) {
        if !path.is_file() {
            return;
        }
        if let Some(wd) = Self::add(
            &self.fd,
            &path,
            libc::IN_OPEN | libc::IN_DELETE_SELF | libc::IN_MOVE_SELF,
        ) {
            self.files.insert(wd, path);
        }
    }
    fn events(&mut self) -> io::Result<bool> {
        let mut bytes = [0_u8; 16384];
        let mut discover = false;
        let mut refresh = HashSet::new();
        let mut overflow = false;
        loop {
            let n =
                unsafe { libc::read(self.fd.as_raw_fd(), bytes.as_mut_ptr().cast(), bytes.len()) };
            if n < 0 {
                let e = io::Error::last_os_error();
                if e.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                if e.kind() == io::ErrorKind::WouldBlock {
                    break;
                }
                return Err(e);
            }
            if n == 0 {
                break;
            }
            let mut pos = 0;
            while pos + std::mem::size_of::<libc::inotify_event>() <= n as usize {
                let event = unsafe {
                    std::ptr::read_unaligned(bytes.as_ptr().add(pos).cast::<libc::inotify_event>())
                };
                pos += std::mem::size_of::<libc::inotify_event>();
                let end = pos + event.len as usize;
                if end > n as usize {
                    break;
                }
                if event.mask & libc::IN_Q_OVERFLOW != 0 {
                    overflow = true;
                } else if let Some(dir) = self.directories.get(&event.wd) {
                    let raw = bytes[pos..end]
                        .split(|&b| b == 0)
                        .next()
                        .unwrap_or_default();
                    if let Some(cmd) = COMMANDS.iter().find(|s| s.as_bytes() == raw) {
                        refresh.insert(dir.join(cmd));
                    }
                    if event.mask & libc::IN_IGNORED != 0 {
                        self.directories.remove(&event.wd);
                    }
                } else {
                    discover |= event.mask & libc::IN_OPEN != 0;
                    if event.mask & (libc::IN_IGNORED | libc::IN_MOVE_SELF) != 0 {
                        if let Some(path) = self.files.remove(&event.wd) {
                            if event.mask & libc::IN_IGNORED == 0 {
                                unsafe {
                                    libc::inotify_rm_watch(self.fd.as_raw_fd(), event.wd);
                                }
                            }
                            refresh.insert(path);
                        }
                    }
                }
                pos = end;
            }
        }
        if overflow {
            // The only case where the affected paths are unknown.
            if let Some(new) = Self::new() {
                *self = new;
            }
            return Ok(true);
        }
        for path in refresh {
            self.track(path);
        }
        Ok(discover)
    }
}

pub fn start(emit: impl Fn(Vec<Task>) + Send + 'static) {
    crate::session_worker(move || {
        let Some(mut watch) = Watch::new() else {return};
        let mut active = Active::new();
        let mut next_search = Some(Instant::now());
        let mut next_sample = Instant::now();
        let mut last = Vec::new();
        loop {
            let now = Instant::now();
            if next_search.is_some_and(|t| now >= t) {
                discover(&mut active, now);
                next_search = None;
            }
            if !active.is_empty() && now >= next_sample {
                active.retain(|&(p,s), a| a.tick(p,s,now));
                let snapshot: Vec<_> = active.values().filter(|a| a.visible).map(|a| a.task.clone()).collect();
                if last != snapshot { last = snapshot.clone(); emit(snapshot); }
                next_sample = now + SAMPLE;
            }
            let deadline = next_search.into_iter().chain((!active.is_empty()).then_some(next_sample)).min();
            let timeout = deadline.map(|t| t.saturating_duration_since(Instant::now()).as_millis().min(i32::MAX as u128) as i32 + 1).unwrap_or(-1);
            let mut fds = [watch.fd.as_raw_fd(),dynais_core::boundary::stop_fd()]
                .map(|fd|libc::pollfd { fd, events:libc::POLLIN, revents:0 });
            let rc = unsafe {libc::poll(fds.as_mut_ptr(),2,timeout)};
            if fds[1].revents!=0 {break;}
            let pfd=fds[0];
            if rc < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {continue;}
            if rc < 0 || pfd.revents & (libc::POLLHUP | libc::POLLNVAL | libc::POLLERR) != 0 {break;}
            if rc > 0 {
                match watch.events() {
                    Ok(true) => { next_search.get_or_insert_with(|| Instant::now() + Duration::from_millis(150)); }
                    Ok(false) => {}
                    Err(_) => break,
                }
            }
        }
    });
}

#[test]
fn command_replacement_repairs_only_its_watch() {
    let dir = std::env::temp_dir().join(format!("dynais-watch-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let cp = dir.join("cp");
    fs::write(&cp, []).unwrap();
    let mut watch = Watch::from_paths(vec![dir.clone(), dir.clone()]).unwrap();
    assert_eq!(watch.directories.len(), 1);
    assert_eq!(watch.files.len(), 1);
    for i in 0..20 {
        fs::write(dir.join(format!("unrelated-{i}")), []).unwrap();
    }
    assert!(!watch.events().unwrap());
    let tmp = dir.join("new");
    fs::write(&tmp, []).unwrap();
    fs::rename(tmp, &cp).unwrap();
    watch.events().unwrap();
    drop(fs::File::open(&cp).unwrap());
    assert!(watch.events().unwrap());
    assert_eq!(watch.files.len(), 1);
    fs::remove_dir_all(dir).unwrap();
}
