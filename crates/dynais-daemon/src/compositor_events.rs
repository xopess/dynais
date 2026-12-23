//! Wake the display worker on focus / fullscreen changes, not on an idle tick.
use crate::{desktop_actions, WatchInput};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;

pub fn subscribe(mut refresh: impl FnMut()) -> bool {
    if let Some(socket) = desktop_actions::hypr_socket(true) {
        refresh();
        let _ = hypr_events(WatchInput(socket), refresh);
        return true;
    }
    if let Some(socket) = desktop_actions::session_socket("SWAYSOCK") {
        return sway_events(socket, refresh).is_ok();
    }
    false
}

fn hypr_events(reader: impl Read, mut refresh: impl FnMut()) -> io::Result<()> {
    let mut reader = BufReader::new(reader);
    let mut line = Vec::new();
    loop {
        line.clear();
        if reader.by_ref().take(65536).read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        if line.last() != Some(&b'\n') {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let kind = line.split(|&b| b == b'>').next().unwrap_or_default();
        if matches!(
            kind,
            b"activewindowv2" | b"fullscreen" | b"focusedmon" | b"workspace" | b"closewindow"
        ) {
            refresh();
        }
    }
}

fn sway_events(mut socket: UnixStream, mut refresh: impl FnMut()) -> io::Result<()> {
    let request = br#"["window","workspace"]"#;
    socket.write_all(b"i3-ipc")?;
    socket.write_all(&(request.len() as u32).to_ne_bytes())?;
    socket.write_all(&2u32.to_ne_bytes())?;
    socket.write_all(request)?;
    let mut reader = WatchInput(socket);
    let mut header = [0u8; 14];
    let mut data = Vec::new();
    loop {
        if let Err(e) = reader.read_exact(&mut header) {
            return if e.kind() == io::ErrorKind::UnexpectedEof {
                Ok(())
            } else {
                Err(e)
            };
        }
        let size = u32::from_ne_bytes([header[6], header[7], header[8], header[9]]) as usize;
        if &header[..6] != b"i3-ipc" || size > 4 * 1024 * 1024 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        data.resize(size, 0);
        reader.read_exact(&mut data)?;
        let body: serde_json::Value = serde_json::from_slice(&data)?;
        if body["success"] == false {
            return Err(io::ErrorKind::Unsupported.into());
        }
        if body["success"] == true
            || matches!(
                body["change"].as_str(),
                Some("focus" | "fullscreen_mode" | "close" | "move" | "empty")
            )
        {
            refresh();
        }
    }
}

#[test]
fn hypr_ignores_title_and_unrelated_events() {
    let mut n = 0;
    hypr_events(
        &b"windowtitle>>a\nactivewindowv2>>b\nfullscreen>>1\nconfigreloaded>>\nfullscreen>>0\n"[..],
        || n += 1,
    )
    .unwrap();
    assert_eq!(n, 3);
}

/// Blocking observer. C++ calls back synchronously and does not retain the context.
pub fn x11(mut apply: impl FnMut(bool, &str, u32)) -> bool {
    use dynais_core::boundary;
    use std::ffi::{c_char, c_void, CStr};
    type Callback = extern "C" fn(*mut c_void, bool, *const c_char, u32);
    extern "C" {
        fn qt_watch_x11_fullscreen(stop: i32, ctx: *mut c_void, report: Callback) -> bool;
    }
    extern "C" fn report<F: FnMut(bool, &str, u32)>(
        ctx: *mut c_void,
        fs: bool,
        name: *const c_char,
        pid: u32,
    ) {
        boundary::callback(|| {
            if ctx.is_null() || name.is_null() {
                return;
            }
            let apply = unsafe { &mut *ctx.cast::<F>() };
            let class = unsafe { CStr::from_ptr(name) }.to_string_lossy();
            apply(fs, &class, pid);
        });
    }
    fn run<F: FnMut(bool, &str, u32)>(apply: &mut F) -> bool {
        unsafe {
            qt_watch_x11_fullscreen(
                boundary::stop_fd(),
                std::ptr::from_mut(apply).cast(),
                report::<F>,
            )
        }
    }
    run(&mut apply)
}

// Header-free builds can still observe an X11 desktop through xprop. Keep
// one root subscription and replace the per-window subscription on focus.
pub fn xprop_events(mut refresh: impl FnMut()) {
    use std::{
        os::fd::AsRawFd,
        process::{Child, Command, Stdio},
    };
    struct Spy(Child);
    impl Drop for Spy {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let Some(bin) = dynais_core::desktop::which_bin("xprop") else {
        return;
    };
    let spy = |args: &[&str]| {
        Command::new(&bin)
            .arg("-spy")
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()
            .map(Spy)
    };
    let Some(mut root) = spy(&["-root", "_NET_ACTIVE_WINDOW"]) else {
        return;
    };
    let Some(root_out) = root.0.stdout.as_mut() else {
        return;
    };
    let mut child: Option<Spy> = None;
    let mut buf = [0; 4096];
    loop {
        let fd = child
            .as_ref()
            .and_then(|s| s.0.stdout.as_ref())
            .map_or(-1, AsRawFd::as_raw_fd);
        let mut fds =
            [dynais_core::boundary::stop_fd(), root_out.as_raw_fd(), fd].map(|fd| libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            });
        if unsafe { libc::poll(fds.as_mut_ptr(), 3, -1) } < 0 {
            if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return;
        }
        if fds[0].revents != 0 {
            return;
        }
        if fds[1].revents != 0 {
            let Ok(n @ 1..) = root_out.read(&mut buf) else {
                return;
            };
            let text = String::from_utf8_lossy(&buf[..n]);
            let id = text
                .lines()
                .last()
                .and_then(|s| s.split_once("0x"))
                .and_then(|(_, n)| u32::from_str_radix(n.trim(), 16).ok());
            child = id
                .filter(|&n| n > 0)
                .and_then(|n| spy(&["-id", &n.to_string(), "_NET_WM_STATE"]));
        } else if fds[2].revents != 0
            && !child
                .as_mut()
                .and_then(|s| s.0.stdout.as_mut())
                .is_some_and(|out| out.read(&mut buf).is_ok_and(|n| n > 0))
        {
            child = None;
        }
        refresh();
    }
}

#[test]
fn sway_uses_framed_window_notifications() {
    let (client, mut compositor) = UnixStream::pair().unwrap();
    let producer = std::thread::spawn(move || {
        let mut header = [0u8; 14];
        compositor.read_exact(&mut header).unwrap();
        assert_eq!(&header[0..6], b"i3-ipc");
        assert_eq!(&header[10..14], &2u32.to_ne_bytes());
        let mut payload = vec![0; u32::from_ne_bytes(header[6..10].try_into().unwrap()) as usize];
        compositor.read_exact(&mut payload).unwrap();
        assert_eq!(payload, br#"["window","workspace"]"#);
        for body in [
            r#"{"success":true}"#,
            r#"{"change":"focus"}"#,
            r#"{"change":"title"}"#,
            r#"{"change":"fullscreen_mode"}"#,
        ] {
            header[6..10].copy_from_slice(&(body.len() as u32).to_ne_bytes());
            compositor.write_all(&header).unwrap();
            compositor.write_all(body.as_bytes()).unwrap();
        }
    });
    let mut count = 0;
    sway_events(client, || count += 1).unwrap();
    producer.join().unwrap();
    assert_eq!(count, 3);
}
