use dynais_core::ipc::{self, WatchResult};
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::{
    ffi::OsStrExt,
    fs::PermissionsExt,
    net::{UnixListener, UnixStream},
    process::ExitStatusExt,
};
use std::process::{Command, Stdio};
use std::time::Duration;
use tempfile::TempDir;

fn fixture() -> (TempDir, Command) {
    let d = tempfile::tempdir().unwrap();
    std::fs::set_permissions(d.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_dynais-ctl"));
    cmd.env("XDG_RUNTIME_DIR", d.path())
        .current_dir(d.path())
        .args(["watch", "--"]);
    (d, cmd)
}

#[test]
fn preserves_argv_stdio_and_exit_without_daemon() {
    let (dir, mut cmd) = fixture();
    let raw = OsStr::from_bytes(b"\xff");
    let mut child = cmd
        .args([
            "/bin/sh",
            "-c",
            r#"cat; printf '%s%s' "$1" "$2"; echo x >> runs; echo error >&2; exit 7"#,
            "test",
            "a b $HOME ğ",
        ])
        .arg(raw)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"in:").unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(7));
    assert_eq!(out.stdout, ["in:a b $HOME ğ".as_bytes(), b"\xff"].concat());
    assert_eq!(out.stderr, b"error\n");
    assert_eq!(std::fs::read(dir.path().join("runs")).unwrap(), b"x\n");
    let (_d, mut missing) = fixture();
    assert_eq!(
        missing
            .arg("./does-not-exist")
            .output()
            .unwrap()
            .status
            .code(),
        Some(127)
    );
}

#[test]
fn only_basename_and_result_cross_socket() {
    let (d, mut cmd) = fixture();
    let listener = UnixListener::bind(d.path().join("dynais.sock")).unwrap();
    let out = cmd
        .env("TEST_SECRET", "hidden")
        .args(["/bin/echo", "private"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(out.stdout, b"private\n");
    listener.set_nonblocking(true).unwrap();
    let mut wire = String::new();
    listener
        .accept()
        .unwrap()
        .0
        .read_to_string(&mut wire)
        .unwrap();
    let elapsed = wire
        .strip_prefix("WATCH\techo\nEXIT\t0\t")
        .unwrap()
        .strip_suffix('\n')
        .unwrap();
    assert!(elapsed.parse::<u64>().is_ok());
}

#[test]
fn survives_daemon_disconnect_and_forwards_term() {
    let (d, mut cmd) = fixture();
    let listener = UnixListener::bind(d.path().join("dynais.sock")).unwrap();
    let mut child = cmd
        .args(["/bin/sh", "-c", "echo ready; exec sleep 10"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert_eq!(line, "ready\n");
    listener.set_nonblocking(true).unwrap();
    drop(listener.accept().unwrap());
    drop(listener);
    assert_eq!(unsafe { libc::kill(child.id() as _, libc::SIGTERM) }, 0);
    assert_eq!(child.wait().unwrap().signal(), Some(libc::SIGTERM));
}

#[test]
fn watches_are_independent_and_lost_peers_are_removed() {
    let (d, _) = fixture();
    let path = d.path().join("dynais.sock");
    let server = UnixListener::bind(&path).unwrap();
    server.set_nonblocking(true).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let thread = std::thread::spawn(move || {
        ipc::serve_with_watches(
            server,
            |cmd| {
                assert_eq!(cmd, "RESTART");
                Some("OK".into())
            },
            || {},
            |e| tx.send((e.id, e.result)).unwrap(),
        )
    });
    let recv = || rx.recv_timeout(Duration::from_secs(3)).unwrap();
    let mut a = UnixStream::connect(&path).unwrap();
    let mut b = UnixStream::connect(&path).unwrap();
    a.write_all(b"WATCH\tone\n").unwrap();
    let (id1, None) = recv() else { panic!() };
    b.write_all(b"WATCH\ttwo\nEXIT\t7\t100\n").unwrap();
    let (id2, None) = recv() else { panic!() };
    assert_ne!(id1, id2);
    assert_eq!(recv(), (id2, Some(WatchResult::Exit(7))));
    drop(a);
    assert_eq!(recv(), (id1, Some(WatchResult::Lost)));
    let mut c = UnixStream::connect(&path).unwrap();
    c.write_all(b"WATCH\tthree\n").unwrap();
    let (id3, None) = recv() else { panic!() };
    c.write_all(b"EXIT\t999\t1\n").unwrap();
    assert_eq!(recv(), (id3, Some(WatchResult::Lost)));
    assert_eq!(ipc::request(&path, "RESTART").unwrap(), "OK");
    thread.join().unwrap();
}
