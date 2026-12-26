#!/usr/bin/env bash
# Use only a throwaway Wayland session. Private calendar, notifications and tools.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export HOME="$tmp" DESK_TEST_DIR="$tmp" XDG_RUNTIME_DIR="$tmp" XDG_CONFIG_HOME="$tmp/config"
export XDG_CACHE_HOME="$tmp/cache" XDG_STATE_HOME="$tmp/state" XDG_DATA_HOME="$tmp/data"
export XDG_CURRENT_DESKTOP=DynaISTest XDG_SESSION_TYPE=wayland QT_FORCE_STDERR_LOGGING=1
unset DISPLAY WAYLAND_DISPLAY WAYLAND_SOCKET
mkdir -p "$XDG_CONFIG_HOME/dynais"
printf 'auto_update = false\nclipboard_history = true\nreduce_motion = true\ncc_close_on_outside_click = false\nlanguage = "%s"\nscale_pct = %s\n' \
    "${1:-tr}" "${2:-100}" > "$XDG_CONFIG_HOME/dynais/config.toml"
"${CXX:-c++}" -std=c++17 -fPIC -shared tests/horizon.cpp $(pkg-config --cflags --libs Qt6Quick Qt6Test) -o "$tmp/desk.so"
rc=0
dbus-run-session -- bash -eu -c '
    export DBUS_SYSTEM_BUS_ADDRESS="$DBUS_SESSION_BUS_ADDRESS"
    /usr/bin/python3 tests/horizon-notify.py &
    notice=$!
    kwin_wayland --virtual --width 1920 --height 1080 -s dynais-desk-test > "$HOME/kwin.log" 2>&1 &
    kw=$!
    trap "kill $kw $notice 2>/dev/null || true; wait $kw || true" EXIT
    for i in {1..80}; do [[ ! -S "$HOME/dynais-desk-test" ]] || break; sleep 0.1; done
    test -S "$HOME/dynais-desk-test"
    export WAYLAND_DISPLAY=dynais-desk-test QT_QPA_PLATFORM=wayland QT_QUICK_BACKEND=software DYNAIS_SOFTWARE=1
    cp tests/horizon-display.py "$HOME/kscreen-doctor"
    chmod 700 "$HOME/kscreen-doctor"
    export PATH="$HOME:$PATH"
    timeout 75 env LD_PRELOAD="$HOME/desk.so" "$1"
' test "${3:-target/release/dynais}" || rc=$?
if [[ -n "${DESK_SHOTS:-}" ]]; then
    mkdir -p "$DESK_SHOTS"
    cp "$tmp"/*.png "$DESK_SHOTS/"
fi
exit "$rc"
