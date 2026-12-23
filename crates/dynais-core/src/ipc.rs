//! Local, one-request-per-connection protocol shared by both applications.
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
struct Client {
    stream: UnixStream,
    buf: Vec<u8>,
    until: Instant,
}
pub fn serve(
    listener: UnixListener,
    mut handler: impl FnMut(&str) -> Option<String>,
    restart: impl Fn(),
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
            if peers[i].until <= Instant::now() {
                peers.swap_remove(i);
                continue;
            }
            if poll[i + 1].revents == 0 {
                continue;
            }
            let p = &mut peers[i];
            let mut data = [0; MAX];
            match p.stream.read(&mut data) {
                Ok(n) if n > 0 && p.buf.len() + n <= MAX => {
                    p.buf.extend_from_slice(&data[..n]);
                    if !p.buf.contains(&b'\n') {
                        continue;
                    }
                    if let Ok(line) = std::str::from_utf8(&p.buf) {
                        if let Some(cmd) = line
                            .strip_suffix('\n')
                            .filter(|v| !v.contains(['\r', '\0', '\n']))
                        {
                            let reply = handler(cmd).unwrap_or_else(|| "ERR".into());
                            let _ = p.stream.write_all(format!("{reply}\n").as_bytes());
                            if cmd == "RESTART" && reply == "OK" {
                                drop(listener);
                                restart();
                                return;
                            }
                        }
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => continue,
                _ => {}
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
