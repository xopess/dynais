#!/usr/bin/env python3
"""Run under dbus-run-session in an isolated test account or container."""
import os
import signal
import socket
import stat
import subprocess
import sys
import tempfile
import time
from pathlib import Path

def request(path, command):
    with socket.socket(socket.AF_UNIX) as client:
        client.settimeout(1)
        client.connect(str(path))
        client.sendall(command + b"\n")
        return client.recv(4096).strip()

def ready(path, command, previous=None):
    deadline = time.monotonic() + 12
    while time.monotonic() < deadline:
        try:
            reply = request(path, command)
            if reply and reply != previous:
                assert stat.S_IMODE(path.stat().st_mode) == 0o600
                return reply
        except OSError:
            pass
        time.sleep(.05)
    raise TimeoutError(str(path))

def run(bindir, home):
    env = dict(os.environ, HOME=str(home), XDG_CURRENT_DESKTOP="DynaISTest",
               XDG_RUNTIME_DIR=str(home), XDG_CONFIG_HOME=str(home/"config"),
               XDG_CACHE_HOME=str(home/"cache"), XDG_DATA_HOME=str(home/"data"),
               QT_QUICK_BACKEND="software", DYNAIS_SOFTWARE="1")
    if not env.get("WAYLAND_DISPLAY") and not env.get("DISPLAY"):
        env.update(QT_QPA_PLATFORM="offscreen", DYNAIS_FORCE_XDG="1", XDG_SESSION_TYPE="tty")
    cfg = home/"config/dynais"
    cfg.mkdir(parents=True)
    (cfg/"config.toml").write_text("auto_update = false\nisland_sudo_prompt = false\n")
    d, s = home/"dynais.sock", home/"dynais-settings.sock"
    procs = []
    try:
        for exe in ("dynais", "dynais-settings"):
            procs.append(subprocess.Popen([bindir/exe], env=env))
        version = ready(d, b"VERSION")
        assert request(d, b"OPEN_SUDO_UPDATE") == b"ERR"
        assert ready(s, b"RAISE:") == b"OK"
        assert request(s, b"RESTART") == b"ERR"
        with socket.socket(socket.AF_UNIX) as slow:
            slow.connect(str(d))
            slow.sendall(b"PI")
            assert request(d,b"PING") == b"PONG"
            slow.sendall(b"NG\n")
            assert slow.recv(64) == b"PONG\n"
        assert request(d,b"NOTIFY\ta\tb\tc") == b"ERR"
        for _ in range(3):
            for _ in range(10):
                assert request(d,b"NOTIFY\tDynaIS\tTest") == b"OK"
                assert request(s,b"RAISE:") == b"OK"
            assert request(d,b"RESTART") == b"OK"
            version = ready(d, b"VERSION", version)
        for proc, sig in zip(procs, (signal.SIGTERM, signal.SIGINT)):
            proc.send_signal(sig)
            rc = proc.wait(12)
            assert rc == 0, (proc.args, rc)
        assert not d.exists() and not s.exists()
        print("PASS  daemon, settings, IPC, 3 restarts, SIGTERM, SIGINT")
    finally:
        for proc in procs:
            if proc.poll() is None:
                proc.kill()
                proc.wait()

if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        run(Path(sys.argv[1]).resolve(), Path(tmp))
