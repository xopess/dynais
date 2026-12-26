//! The shell launches the supervisor, which shares its terminal and process
//! group with the command. The daemon only observes this connection.
use dynais_core::{config::socket_path, ipc};
use std::ffi::{OsStr, OsString};
use std::io::{self, Write};
use std::os::fd::FromRawFd;
use std::os::unix::{
    ffi::OsStrExt,
    net::UnixStream,
    process::{CommandExt, ExitStatusExt},
};
use std::path::Path;
use std::process::{self, Command};
use std::time::Instant;

fn connect(program: &OsStr) -> Option<UnixStream> {
    let path = socket_path();
    let bytes = path.as_os_str().as_bytes();
    // A full daemon accept queue must not hold up the command.
    let mut addr: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    if bytes.len() >= addr.sun_path.len() {
        return None;
    }
    addr.sun_family = libc::AF_UNIX as _;
    for (dst, &src) in addr.sun_path.iter_mut().zip(bytes) {
        *dst = src as _;
    }
    let fd = unsafe {
        libc::socket(
            libc::AF_UNIX,
            libc::SOCK_STREAM | libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK,
            0,
        )
    };
    if fd < 0 {
        return None;
    }
    let mut stream = unsafe { UnixStream::from_raw_fd(fd) };
    if unsafe {
        libc::connect(
            fd,
            (&raw const addr).cast(),
            std::mem::size_of_val(&addr) as _,
        )
    } != 0
    {
        return None;
    }
    ipc::verify(&stream).ok()?;
    let label = Path::new(program)
        .file_name()
        .and_then(OsStr::to_str)
        .filter(|name| ipc::watch_name(name))
        .unwrap_or("dynais-ctl");
    stream
        .write_all(format!("WATCH\t{label}\n").as_bytes())
        .ok()?;
    Some(stream)
}

fn finish(stream: Option<UnixStream>, kind: &str, code: i32, start: Instant) {
    if let Some(mut s) = stream {
        let _ =
            s.write_all(format!("{kind}\t{code}\t{}\n", start.elapsed().as_millis()).as_bytes());
    }
}

pub fn run(program: OsString, args: impl Iterator<Item = OsString>) -> ! {
    // Block before spawn so SIGCHLD cannot be lost between try_wait and
    // sigwaitinfo. Only the wrapper waits on these signals.
    let mut mask: libc::sigset_t = unsafe { std::mem::zeroed() };
    let mut old: libc::sigset_t = unsafe { std::mem::zeroed() };
    unsafe {
        libc::sigemptyset(&mut mask);
        for sig in [
            libc::SIGCHLD,
            libc::SIGINT,
            libc::SIGHUP,
            libc::SIGTERM,
            libc::SIGQUIT,
        ] {
            libc::sigaddset(&mut mask, sig);
        }
        libc::signal(libc::SIGCHLD, libc::SIG_DFL);
        if libc::sigprocmask(libc::SIG_BLOCK, &mask, &mut old) != 0 {
            process::exit(125);
        }
    }
    let channel = connect(&program);
    let start = Instant::now();
    let mut command = Command::new(&program);
    command.args(args);
    // Only async-signal-safe syscalls between fork and exec.
    unsafe {
        command.pre_exec(move || {
            if libc::sigprocmask(libc::SIG_SETMASK, &old, std::ptr::null_mut()) != 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(err) => {
            let code = if err.kind() == io::ErrorKind::NotFound {
                127
            } else {
                126
            };
            finish(channel, "FAILED", code, start);
            eprintln!("dynais-ctl watch: {err}");
            process::exit(code);
        }
    };
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => process::exit(125),
            _ => {}
        }
        let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
        let sig = unsafe { libc::sigwaitinfo(&mask, &mut info) };
        // Terminal-generated interrupts already reach the foreground group.
        if sig > 0 && sig != libc::SIGCHLD && info.si_code != libc::SI_KERNEL {
            unsafe {
                libc::kill(child.id() as _, sig);
            }
        }
    };
    if let Some(sig) = status.signal() {
        finish(channel, "SIGNAL", sig, start);
        unsafe {
            libc::signal(sig, libc::SIG_DFL);
            libc::sigemptyset(&mut mask);
            libc::sigaddset(&mut mask, sig);
            libc::sigprocmask(libc::SIG_UNBLOCK, &mask, std::ptr::null_mut());
            libc::raise(sig);
        }
        process::exit(128 + sig);
    }
    let code = status.code().unwrap_or(125);
    finish(channel, "EXIT", code, start);
    process::exit(code);
}
