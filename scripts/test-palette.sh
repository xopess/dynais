#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export HOME="$tmp" XDG_RUNTIME_DIR="$tmp" XDG_CONFIG_HOME="$tmp/config" XDG_CACHE_HOME="$tmp/cache"
export XDG_STATE_HOME="$tmp/state" XDG_DATA_HOME="$tmp/data" XDG_CURRENT_DESKTOP=DynaISTest
export QT_FORCE_STDERR_LOGGING=1 QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software DYNAIS_FORCE_XDG=1 DYNAIS_SOFTWARE=1 XDG_SESSION_TYPE=tty
unset DISPLAY WAYLAND_DISPLAY WAYLAND_SOCKET
mkdir -p "$XDG_CONFIG_HOME/dynais" "$XDG_DATA_HOME/dynais/backups"
cat > "$XDG_DATA_HOME/dynais/backups/dynais_test.json" <<'BACKUP'
{"app":"dynais","format_version":2,"config":{"confirm_power_commands":false,"slash_commands":[{"name":"testimport","icon":"","description":"Test","command":"true","confirm":false}]}}
BACKUP
# No user systemd instance is present in the throwaway D-Bus session.
cat > "$tmp/systemd-run" <<'WRAPPER'
#!/bin/sh
[ "$1" = --user ] && [ "$2" = --scope ] && [ "$3" = --collect ] && [ "$4" = -- ] || exit 1
shift 4
[ "$1" = /bin/sh ] && [ "$2" = -c ] && [ "$3" = true ] || exit 2
"$@" && printf x >> "$HOME/demo-runs"
WRAPPER
chmod +x "$tmp/systemd-run"
export PATH="$tmp:$PATH"
cat > "$XDG_CONFIG_HOME/dynais/config.toml" <<'CONFIG'
auto_update = false
cc_close_on_outside_click = false
reduce_motion = true
slash_commands = "[{\"name\":\"demo\",\"description\":\"Demo\",\"icon\":\"★\",\"command\":\"true\",\"confirm\":true}]"
CONFIG
printf 'language = "%s"\nscale_pct = %s\n' "${1:-tr}" "${2:-100}" >> "$XDG_CONFIG_HOME/dynais/config.toml"
"${CXX:-c++}" -std=c++17 -fPIC -shared tests/slash_palette.cpp $(pkg-config --cflags --libs Qt6Quick Qt6Test Qt6Widgets) -o "$tmp/palette.so"
for bin in dynais dynais-settings; do
    dbus-run-session -- bash -c 'export DBUS_SYSTEM_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS
        exec timeout 30 env LD_PRELOAD="$1" "$2"' test "$tmp/palette.so" "${3:-target/release}/$bin"
done
