#!/usr/bin/env python3
"""Run under a private dbus-run-session with the daemon binary as argument."""
import hashlib
import os
from pathlib import Path
import re
import runpy
import signal
import subprocess
import sys
import tempfile
import time

ipc = runpy.run_path(str(Path(__file__).with_name("p0-smoke.py")))
request, ready = ipc["request"], ipc["ready"]


def deadline(pid, expected):
    # CLOCK_BOOTTIME one-shot. An interval of (0, 0) rules out a repeating tick.
    until = time.monotonic() + 3
    while time.monotonic() < until:
        for fd in Path(f"/proc/{pid}/fdinfo").iterdir():
            try:
                state = fd.read_text()
            except FileNotFoundError:
                continue
            if not re.search(r"clockid:\s+7\b", state):
                continue
            left = re.search(r"it_value:\s+\((\d+),", state)
            if left and expected - 8 <= int(left[1]) <= expected:
                assert re.search(r"it_interval:\s+\(0,\s*0\)", state)
                return
        time.sleep(.03)
    raise AssertionError(f"no CLOCK_BOOTTIME deadline near {expected}s")


def run(binary, home):
    env = dict(os.environ, HOME=str(home), XDG_CURRENT_DESKTOP="DynaISTest",
               XDG_RUNTIME_DIR=str(home), XDG_CONFIG_HOME=str(home/"config"),
               XDG_CACHE_HOME=str(home/"cache"), XDG_DATA_HOME=str(home/"data"),
               DYNAIS_FORCE_XDG="1", QT_QPA_PLATFORM="offscreen", XDG_SESSION_TYPE="tty",
               DYNAIS_SOFTWARE="1", QT_QUICK_BACKEND="software")
    for key in ("DISPLAY", "WAYLAND_DISPLAY", "NIRI_SOCKET", "HYPRLAND_INSTANCE_SIGNATURE", "SWAYSOCK"):
        env.pop(key, None)
    sock = home/"dynais.sock"
    cfg = home/"config/dynais/config.toml"
    cfg.parent.mkdir(parents=True)
    last = home/"cache/dynais/last_update_check"
    last.parent.mkdir(parents=True)
    stamp = str(int(time.time()))
    last.write_text(stamp)
    cfg.write_text("auto_update = false\n")
    proc = subprocess.Popen([binary], env=env)
    try:
        assert ready(sock, b"PING") == b"PONG"
        deadline(proc.pid, 0)
        for hours in (24, 1, 720, 0):
            previous = hashlib.sha256(cfg.read_bytes()).hexdigest().encode()
            pending = cfg.with_suffix(".new")
            pending.write_text(f"auto_update = {str(bool(hours)).lower()}\n"
                               f"update_check_interval_hours = {hours or 1}\n"
                               f"slider_timeout_ms = {1000 + hours}\n")
            revision = hashlib.sha256(pending.read_bytes()).hexdigest().encode()
            pending.replace(cfg)
            # Deliberately no debounce sleep. Never accept a superseded revision.
            prefix = b"PREVIEW\t"
            assert request(sock, prefix + previous + b"\tVOLUME\t41") == b"ERR"
            assert request(sock, prefix + revision + b"\tVOLUME\t42") == b"OK"
            for cmd in (b"RESTART", b"SEARCH\tunsafe", b"PREVIEW"):
                assert request(sock, prefix + revision + b"\t" + cmd) == b"ERR"
            deadline(proc.pid, hours * 3600)
        assert last.read_text() == stamp
        proc.send_signal(signal.SIGTERM)
        assert proc.wait(8) == 0
        print("PASS revision-bound previews and one-shot deadlines off/24/1/720/off")
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        run(Path(sys.argv[1]).resolve(), Path(tmp))
