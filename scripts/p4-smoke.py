#!/usr/bin/env python3
"""Run in a private dbus-run-session. No token or network access is needed."""
import hashlib
import json
import os
from pathlib import Path
import runpy
import signal
import stat
import subprocess
import sys
import tempfile
import time

ipc = runpy.run_path(str(Path(__file__).with_name("p0-smoke.py")))


def fixture(data, local=False):
    name = "offline" if local else "demo"
    directory = data / "widgets" / name
    directory.mkdir(mode=0o700, parents=True, exist_ok=True)
    directory.parent.chmod(0o700)
    source = dict(kind="ipc", feed="build") if local else dict(
        kind="https", url="https://api.example.org/status", refresh_seconds=30, auth="bearer")
    view = dict(template="progress", icon="server", color="#38BDF8", title="$.status",
                subtitle="$.detail", progress="$.percent")
    manifest = dict(schema=1, id=name, version="1.0.0", name="Example", source=source, view=view)
    raw = json.dumps(manifest)
    grant = dict(version="1.0.0", sha256=hashlib.sha256(raw.encode()).hexdigest(),
                 domain="ipc:build" if local else "api.example.org",
                 fields="$.status,$.detail,$.percent", bearer=not local)
    record = dict(raw=raw, approval=grant, repo="example/widgets", commit="a"*40,
                  enabled=True, generation="c"*32)
    path = directory / "install.json"
    path.write_text(json.dumps(record))
    path.chmod(0o600)
    return path


def run(bindir, home):
    env = dict(os.environ, HOME=str(home), XDG_CURRENT_DESKTOP="DynaISTest",
               XDG_RUNTIME_DIR=str(home), XDG_CONFIG_HOME=str(home/"config"),
               XDG_CACHE_HOME=str(home/"cache"), XDG_DATA_HOME=str(home/"data"),
               XDG_STATE_HOME=str(home/"state"), XDG_SESSION_TYPE="tty",
               DYNAIS_FORCE_XDG="1", QT_QPA_PLATFORM="offscreen", DYNAIS_SOFTWARE="1",
               QT_QUICK_BACKEND="software")
    for key in ("DISPLAY", "WAYLAND_DISPLAY", "SWAYSOCK", "HYPRLAND_INSTANCE_SIGNATURE"):
        env.pop(key, None)
    cfg = home/"config/dynais"
    cfg.mkdir(parents=True)
    (cfg/"config.toml").write_text("auto_update = false\n")
    path = fixture(home/"data/dynais")
    other = fixture(home/"data/dynais", True)
    before = other.read_bytes()
    sock = home/"dynais.sock"

    def ctl(*args, data=b"", ok=True):
        cmd = subprocess.run([bindir/"dynais-ctl", *args], env=env, input=data,
                             timeout=4, capture_output=True)
        assert (cmd.returncode == 0) == ok, (args, cmd.returncode, cmd.stderr)
        return cmd.stdout

    def rows():
        return json.loads(ctl("activity", "list"))

    assert b"api.example.org" in ctl("widget", "list")
    secret = b"test-only-private-token"
    ctl("widget", "secret", "demo", data=secret + b"\n")
    assert stat.S_IMODE((path.parent/"secret.json").stat().st_mode) == 0o600
    assert secret not in ctl("widget", "list")
    ctl("backup", str(home/"manual.json"))
    assert secret not in (home/"manual.json").read_bytes()
    ctl("widget", "clear-secret", "demo")
    assert not (path.parent/"secret.json").exists()
    proc = subprocess.Popen([bindir/"dynais"], env=env, stderr=subprocess.PIPE)
    try:
        assert ipc["ready"](sock, b"PING") == b"PONG"
        assert not rows()
        a = ctl("activity", "create", "--title", "Derleme", "--subtitle", "<b>test</b>").strip().decode()
        assert len(a) == 32 and rows() == [a]
        key = home / f"dynais-activity-{a}.key"
        assert stat.S_IMODE(key.stat().st_mode) == 0o600
        ctl("activity", "update", a, "--progress", "65")
        ctl("activity", "update", a, "--progress", "101", ok=False)
        for bad in (b"ACTIVITY\t1\tcreate\t--title\tbad\t--exec\tx",
                    b"ACTIVITY\t1\tremove\t" + a.encode() + b"\twrong",
                    b"ACTIVITY\t2\tlist", b"WIDGETS_RELOAD\tother"):
            assert ipc["request"](sock, bad) == b"ERR"
        ctl("activity", "remove", a)
        assert not key.exists()
        ctl("activity", "create", "--title", "Short", "--ttl", "1")
        assert len(rows()) == 1
        time.sleep(1.1)
        assert rows() == []
        job = ctl("activity", "create", "--title", "Job").strip().decode()
        ctl("activity", "finish", job)
        ctl("activity", "update", job, "--progress", "80", ok=False)
        sample = b'{"status":"Building","detail":"Local","percent":42}'
        ctl("widget", "feed", "offline", "wrong", data=sample, ok=False)
        ctl("widget", "feed", "offline", "build", data=sample)
        ctl("widget", "disable", "demo")
        assert not json.loads(path.read_bytes())["enabled"]
        ctl("widget", "enable", "demo")
        ctl("open", "widgets")
        time.sleep(.4)
        ctl("widget", "remove", "demo")
        assert not path.parent.exists()
        assert other.read_bytes() == before
        ctl("widget", "disable", "offline")
        ctl("widget", "feed", "offline", "build", data=sample, ok=False)
        ctl("widget", "remove", "offline")
        ctl("widget", "feed", "offline", "build", data=sample, ok=False)
        assert not ctl("widget", "list")
        assert ctl("ping") == b"PONG\n"
        proc.send_signal(signal.SIGTERM)
        assert proc.wait(10) == 0
        log = proc.stderr.read().decode(errors="replace")
        assert secret.decode() not in log
        assert not any(s in log for s in ("WidgetMenu.qml", "LocalCards.qml", "ReferenceError", "TypeError")), log
        print("PASS  activity IPC, expiry, private widget storage, worker, backup and removal")
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        run(Path(sys.argv[1]).resolve(), Path(tmp))
