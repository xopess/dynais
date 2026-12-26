#!/usr/bin/env python3
"""Exercise the user installer with a fake systemctl and no host installation."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]


def executable(path, body):
    path.write_text("#!/bin/sh\nset -eu\n" + body)
    path.chmod(0o755)


def package_tools(base):
    # Use a closed PATH so no system package tool can be called.
    scripts = base / "scripts"
    scripts.mkdir()
    executable(scripts / "install-files.sh", "exit 0")
    tools = base / "tools"
    tools.mkdir()
    for program in ("bash", "dirname"):
        (tools / program).symlink_to(shutil.which(program))
    log = base / "package.log"
    env = dict(os.environ, PATH=str(tools), PACKAGE_LOG=str(log))
    for distro, tool in [("alpine", "apk"), ("void", "xbps-install")]:
        script = ROOT / f"scripts/install-{distro}.sh"
        launcher = scripts / script.name
        shutil.copy(script, launcher)
        for available in ("doas", "sudo", None):
            for name in [tool, "sudo", "doas"]:
                (tools / name).unlink(missing_ok=True)
            for name in filter(None, [tool, available]):
                executable(tools / name, 'printf "%s %s\\n" "$0" "$*" > "$PACKAGE_LOG"')
            log.unlink(missing_ok=True)
            result = subprocess.run(["bash", launcher], env=env, capture_output=True)
            if os.geteuid() == 0:
                assert result.returncode == 0 and log.read_text().startswith(str(tools / tool) + " ")
            elif available:
                assert result.returncode == 0
                assert log.read_text().startswith(f"{tools}/{available} {tool} ")
            else:
                assert result.returncode != 0 and not log.exists()
        print(f"PASS  isolated {distro} package tool selection (uid {os.geteuid()})")


def run(base, name):
    home = base / name
    for name in ("bin", "scripts", "packaging", "tools"):
        (base / name).mkdir()
    for file in (ROOT / "packaging").glob("*.desktop"):
        shutil.copy(file, base / "packaging")
    shutil.copy(ROOT / "packaging/dynais.service", base / "packaging")
    installer = base / "scripts/install-files.sh"
    shutil.copy(ROOT / "scripts/install-files.sh", installer)
    for binary in ("dynais", "dynais-ctl", "dynais-settings"):
        executable(base / "bin" / binary, 'echo "$0" > "$HOME/started"\n')
    home.mkdir()
    executable(base / "tools/systemctl", """
echo "$*" >> "$HOME/systemctl.log"
case "$*" in
    "--user status") exit 1 ;;
    "--user show-environment") exit "$BUS_STATUS" ;;
esac
""")
    env = dict(os.environ, HOME=str(home), PATH=f"{base}/tools:/usr/bin:/bin",
               XDG_DATA_HOME=str(home / ".local/share"), BUS_STATUS="0")
    log = home / "systemctl.log"
    subprocess.run(["bash", installer], env=env, check=True)
    assert log.read_text().splitlines() == [
        "--user show-environment", "--user daemon-reload",
        "--user enable dynais.service", "--user restart dynais.service",
    ]
    # Test the installed unit, including its ordering on Plasma. Pulling
    # Plasma into a non-KDE session would break desktop-independent startup.
    unit = (home / ".config/systemd/user/dynais.service").read_text().splitlines()
    def values(key):
        return {word for line in unit if line.startswith(key + "=")
                for word in line.split("=", 1)[1].split()}
    assert "plasma-workspace.target" in values("After")
    assert "plasma-workspace.target" not in values("Wants") | values("Requires")
    assert "graphical-session.target" in values("WantedBy") & values("PartOf")
    assert values("ConditionEnvironment") == {"|WAYLAND_DISPLAY", "|DISPLAY"}
    print("PASS  display guards and Plasma startup ordering without a Plasma dependency")
    log.unlink()
    subprocess.run(["bash", installer], env=dict(env, BUS_STATUS="1"), check=True)
    assert log.read_text().splitlines() == ["--user show-environment"]
    for file, binary in [("dev.dynais.Overlay.desktop", "dynais"),
                         ("dynais-settings.desktop", "dynais-settings")]:
        entry = home / ".local/share/applications" / file
        subprocess.run(["desktop-file-validate", entry], check=True)
        started = home / "started"
        started.unlink(missing_ok=True)
        subprocess.run(["gio", "launch", entry], env=env, check=True)
        for _ in range(100):
            if started.exists() and started.read_text().strip() == str(home / ".local/bin" / binary):
                break
            time.sleep(.02)
        else:
            raise AssertionError(f"Failed to launch {entry}")
    print("PASS  degraded and missing user bus, both desktop launchers without ~/.local/bin in PATH")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        package_tools(Path(tmp))
    for name in ("Home with spaces & $literal", "Home with 50%"):
        with tempfile.TemporaryDirectory() as tmp:
            run(Path(tmp), name)
