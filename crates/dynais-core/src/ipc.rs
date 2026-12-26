//! Local protocol. Only WATCH may retain a bounded, unprivileged session.
use std::os::fd::AsRawFd;
use std::os::unix::{
    fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    net::{UnixListener, UnixStream},
};
use std::{
    fs,
    io::{self, BufRead, Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
const MAX: usize = 4096;
const CLIENTS: usize = 32;
fn private(path: &Path) -> bool {
    path.is_absolute()
        && fs::symlink_metadata(path).is_ok_and(|m| {
            m.is_dir() && m.uid() == unsafe { libc::geteuid() } && m.mode() & 0o777 == 0o700
        })
}
pub fn runtime() -> io::Result<PathBuf> {
    let uid = unsafe { libc::geteuid() };
    if let Some(p) = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| private(p))
    {
        return Ok(p);
    }
    let run = PathBuf::from(format!("/run/user/{uid}"));
    if private(&run) {
        return Ok(run);
    }
    let tmp = fs::symlink_metadata("/tmp")?;
    if !tmp.is_dir() || tmp.uid() != 0 || tmp.mode() & 0o1000 == 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let p = PathBuf::from(format!("/tmp/dynais-{uid}"));
    match fs::DirBuilder::new().mode(0o700).create(&p) {
        Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
        _ => {}
    }
    if !private(&p) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(p)
}
pub fn verify(s: &UnixStream) -> io::Result<()> {
    let mut c: libc::ucred = unsafe { std::mem::zeroed() };
    let mut n = std::mem::size_of_val(&c) as libc::socklen_t;
    let rc = unsafe {
        libc::getsockopt(
            s.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&mut c as *mut libc::ucred).cast(),
            &mut n,
        )
    };
    if rc != 0 || n as usize != std::mem::size_of_val(&c) || c.uid != unsafe { libc::geteuid() } {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}
pub fn lock(path: &Path) -> io::Result<fs::File> {
    let f = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_CLOEXEC | libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    let m = f.metadata()?;
    if !m.is_file() || m.uid() != unsafe { libc::geteuid() } || m.nlink() != 1 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(f)
}
/// Only before any threads start, with the matching instance lock held.
pub fn bind(path: &Path) -> io::Result<UnixListener> {
    use std::os::unix::fs::FileTypeExt;
    if !path.parent().is_some_and(private) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    if let Ok(m) = fs::symlink_metadata(path) {
        if !m.file_type().is_socket() || m.uid() != unsafe { libc::geteuid() } {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        match UnixStream::connect(path) {
            Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => fs::remove_file(path)?,
            _ => return Err(io::ErrorKind::AddrInUse.into()),
        }
    }
    let old = unsafe { libc::umask(0o177) };
    let res = UnixListener::bind(path);
    unsafe {
        libc::umask(old);
    }
    let s = res?;
    if fs::symlink_metadata(path)?.permissions().mode() & 0o777 != 0o600 {
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }
    s.set_nonblocking(true)?;
    Ok(s)
}
pub fn field_ok(s: &str) -> bool {
    !s.contains(['\t', '\n', '\r', '\0'])
}
pub fn request(path: &Path, cmd: &str) -> io::Result<String> {
    if cmd.len() >= MAX || cmd.contains(['\n', '\r', '\0']) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut s = UnixStream::connect(path)?;
    verify(&s)?;
    let timeout = Some(Duration::from_millis(800));
    s.set_read_timeout(timeout)?;
    s.set_write_timeout(timeout)?;
    writeln!(s, "{cmd}")?;
    let mut line = String::new();
    io::BufReader::new(s.take(MAX as u64)).read_line(&mut line)?;
    if !line.ends_with('\n') || line.starts_with("ERR") {
        return Err(io::ErrorKind::InvalidData.into());
    }
    line.pop();
    Ok(line)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchResult {
    Exit(u8),
    Signal(u8),
    Failed(u8),
    Lost,
}

fn completion(s: &str) -> Option<(WatchResult, u64)> {
    let mut fields = s.split('\t');
    let kind = fields.next()?;
    let code = fields.next()?.parse().ok()?;
    let ms = fields.next()?.parse::<u64>().ok()?;
    if fields.next().is_some() || ms > 36_500 * 86_400_000 {
        return None;
    }
    let status = match kind {
        "EXIT" => WatchResult::Exit(code),
        "SIGNAL" if (1..=64).contains(&code) => WatchResult::Signal(code),
        "FAILED" if matches!(code, 126 | 127) => WatchResult::Failed(code),
        _ => return None,
    };
    Some((status, ms))
}

pub fn watch_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 96
        && !matches!(name, "." | "..")
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || " ._-+".contains(c))
}

struct Watching {
    id: u64,
    name: String,
    started: Instant,
}
pub struct WatchEvent<'a> {
    pub id: u64,
    pub name: &'a str,
    pub result: Option<WatchResult>,
    pub elapsed_ms: u64,
}

struct Client {
    stream: UnixStream,
    buf: Vec<u8>,
    until: Instant,
    watch: Option<Watching>,
}
pub fn serve(
    listener: UnixListener,
    handler: impl FnMut(&str) -> Option<String>,
    restart: impl Fn(),
) {
    serve_inner(listener, handler, restart, None);
}

pub fn serve_with_watches(
    listener: UnixListener,
    handler: impl FnMut(&str) -> Option<String>,
    restart: impl Fn(),
    mut watch: impl FnMut(WatchEvent<'_>),
) {
    serve_inner(listener, handler, restart, Some(&mut watch));
}

fn serve_inner(
    listener: UnixListener,
    mut handler: impl FnMut(&str) -> Option<String>,
    restart: impl Fn(),
    mut notify: Option<&mut dyn FnMut(WatchEvent<'_>)>,
) {
    let mut peers = Vec::<Client>::new();
    let mut poll = Vec::with_capacity(CLIENTS + 1);
    loop {
        poll.clear();
        let push = |fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        poll.push(push(listener.as_raw_fd()));
        poll.extend(peers.iter().map(|p| push(p.stream.as_raw_fd())));
        poll.push(push(crate::boundary::stop_fd()));
        let timeout = peers
            .iter()
            .filter(|p| p.watch.is_none())
            .map(|p| {
                p.until
                    .saturating_duration_since(Instant::now())
                    .as_millis() as i32
                    + 1
            })
            .min()
            .unwrap_or(-1);
        if unsafe { libc::poll(poll.as_mut_ptr(), poll.len() as _, timeout) } < 0 {
            if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return;
        }
        if poll[peers.len() + 1].revents != 0 {
            return;
        }
        for i in (0..peers.len()).rev() {
            if peers[i].watch.is_none() && peers[i].until <= Instant::now() {
                peers.swap_remove(i);
                continue;
            }
            if poll[i + 1].revents == 0 {
                continue;
            }
            // Reserve the majority of client slots for short control requests.
            let has_room = peers.iter().filter(|p| p.watch.is_some()).count() < 12;
            let p = &mut peers[i];
            let mut data = [0; MAX];
            match p.stream.read(&mut data) {
                Ok(n) if n > 0 && p.buf.len() + n <= MAX => p.buf.extend_from_slice(&data[..n]),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => continue,
                _ => p.buf.clear(),
            }
            let mut retained = false;
            let lost = |w: &Watching| WatchEvent {
                id: w.id,
                name: "",
                result: Some(WatchResult::Lost),
                elapsed_ms: w.started.elapsed().as_millis() as u64,
            };
            loop {
                let Some(end) = p.buf.iter().position(|v| *v == b'\n') else {
                    if p.buf.is_empty() {
                        if let (Some(w), Some(cb)) = (&p.watch, notify.as_mut()) {
                            cb(lost(w));
                        }
                        break;
                    }
                    // Incomplete handshakes retain the original one-shot deadline.
                    break;
                };
                let cmd = std::str::from_utf8(&p.buf[..end])
                    .ok()
                    .filter(|v| !v.contains(['\r', '\0']));
                if let Some(w) = &p.watch {
                    let reply = cmd.filter(|_| end + 1 == p.buf.len()).and_then(completion);
                    if let Some(cb) = notify.as_mut() {
                        if let Some((result, elapsed_ms)) = reply {
                            cb(WatchEvent {
                                id: w.id,
                                name: &w.name,
                                result: Some(result),
                                elapsed_ms,
                            });
                        } else {
                            cb(lost(w));
                        }
                    }
                    p.buf.clear();
                    break;
                }
                if let (Some(name), Some(cb)) =
                    (cmd.and_then(|v| v.strip_prefix("WATCH\t")), notify.as_mut())
                {
                    use ring::rand::{SecureRandom, SystemRandom};
                    let mut bytes = [0; 8];
                    if !has_room
                        || !watch_name(name)
                        || SystemRandom::new().fill(&mut bytes).is_err()
                    {
                        p.buf.clear();
                        break;
                    }
                    let id = u64::from_ne_bytes(bytes);
                    cb(WatchEvent {
                        id,
                        name,
                        result: None,
                        elapsed_ms: 0,
                    });
                    p.watch = Some(Watching {
                        id,
                        name: name.to_owned(),
                        started: Instant::now(),
                    });
                    p.buf.drain(..=end);
                    if p.buf.is_empty() {
                        retained = true;
                        break;
                    }
                    continue;
                }
                if let Some(cmd) = cmd.filter(|_| end + 1 == p.buf.len()) {
                    let reply = handler(cmd).unwrap_or_else(|| "ERR".into());
                    let _ = p.stream.write_all(format!("{reply}\n").as_bytes());
                    if cmd == "RESTART" && reply == "OK" {
                        drop(listener);
                        restart();
                        return;
                    }
                }
                p.buf.clear();
                break;
            }
            if !p.buf.is_empty() || retained {
                continue;
            }
            peers.swap_remove(i);
        }
        if poll[0].revents != 0 {
            for _ in 0..CLIENTS {
                let Ok((s, _)) = listener.accept() else { break };
                if peers.len() < CLIENTS && verify(&s).is_ok() && s.set_nonblocking(true).is_ok() {
                    peers.push(Client {
                        stream: s,
                        buf: Vec::new(),
                        until: Instant::now() + Duration::from_millis(1500),
                        watch: None,
                    });
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn split_frame_does_not_block_ping() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("sock");
        let l = UnixListener::bind(&path).unwrap();
        l.set_nonblocking(true).unwrap();
        let t = std::thread::spawn(move || {
            serve(
                l,
                |s| Some(if s == "PING" { "PONG" } else { "OK" }.into()),
                || {},
            )
        });
        let mut s = UnixStream::connect(&path).unwrap();
        s.write_all(b"PI").unwrap();
        assert_eq!(request(&path, "PING").unwrap(), "PONG");
        s.write_all(b"NG\n").unwrap();
        let mut b = [0; 5];
        s.read_exact(&mut b).unwrap();
        assert_eq!(&b, b"PONG\n");
        assert!(request(&path, "PING\nRESTART").is_err());
        request(&path, "RESTART").unwrap();
        t.join().unwrap();
    }
}
