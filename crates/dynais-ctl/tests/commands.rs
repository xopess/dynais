use std::{
    io::{BufRead, BufReader, Write},
    os::unix::{fs::PermissionsExt, net::UnixListener},
    process::Command,
    time::{Duration, Instant},
};
#[test]
fn ctl_uses_the_private_daemon_endpoint() {
    // ipc::runtime deliberately rejects directories with any group/other access.
    // Never allow this test to fall back to the desktop session's socket.
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir_in("/tmp")
        .unwrap();
    assert_eq!(
        std::fs::metadata(dir.path()).unwrap().permissions().mode() & 0o777,
        0o700
    );
    let path = dir.path().join("dynais.sock");
    let listener = UnixListener::bind(&path).unwrap();
    listener.set_nonblocking(true).unwrap();
    let run = || {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_dynais-ctl"));
        cmd.env("XDG_RUNTIME_DIR", dir.path())
            .env("XDG_CONFIG_HOME", dir.path());
        cmd
    };
    for (args, expected) in [
        (&["progress-preview"][..], "PROGRESS_PREVIEW\n"),
        (&["restart"], "RESTART\n"),
        (&["dnd-glow", "#123456"], "DND_GLOW\t#123456\n"),
    ] {
        let mut child = run().args(args).spawn().unwrap();
        let start = Instant::now();
        let mut stream = loop {
            if let Ok((conn, _)) = listener.accept() {
                break conn;
            }
            assert!(
                start.elapsed() < Duration::from_secs(5) && child.try_wait().unwrap().is_none()
            );
            std::thread::sleep(Duration::from_millis(2));
        };
        stream
            .set_read_timeout(Some(Duration::from_secs(1)))
            .unwrap();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        assert_eq!(line, expected);
        stream.write_all(b"OK\n").unwrap();
        assert!(child.wait().unwrap().success());
    }
    for args in [
        ["install-update", "other/repo"],
        ["restart", "extra"],
        ["dnd-glow", "red"],
        ["search", "x\nPING"],
    ] {
        assert!(!run().args(args).output().unwrap().status.success());
    }
    if option_env!("DYNAIS_RELEASE_KEY").is_none() {
        let status = run().arg("install-update").output().unwrap();
        assert!(!status.status.success());
        assert!(String::from_utf8_lossy(&status.stderr).contains("pinned release key"));
    }
    assert!(listener.accept().is_err());
}
