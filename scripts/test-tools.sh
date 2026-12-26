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
"${CXX:-c++}" -std=c++17 -fPIC -shared tests/tools.cpp $(pkg-config --cflags --libs Qt6Quick Qt6Test) -o "$tmp/desk.so"
cat > "$tmp/pactl" <<'MOCK'
#!/bin/sh
case "$1" in
--format=json)
    printf '%s\n' '[{"index":11,"mute":false,"volume":{"left":{"value":30000}},"properties":{"application.name":"DynaIS Test","application.process.id":"14","object.serial":"20"}}]';;
set-sink-input-volume)
    [ "$2" = 11 ] && touch "$HOME/volume-changed";;
set-sink-input-mute)
    [ "$2" = 11 ] && [ "$3" = 1 ] && touch "$HOME/mute-changed";;
subscribe) exec sleep 80;;
*) exit 1;;
esac
MOCK
echo -e '#!/bin/bash\nprintf "1,2 1x1\\n"' > "$tmp/slurp"
echo -e '#!/bin/bash\nexec cp "$HOME/input.png" "${!#}"' > "$tmp/grim"
echo -e '#!/bin/bash\nexec ffmpeg -nostdin -loglevel error -re -f lavfi -i color=c=blue:s=160x90:r=12 -c:v libvpx "${!#}"' > "$tmp/wf-recorder"
chmod 700 "$tmp"/{pactl,grim,slurp,wf-recorder}
ffmpeg -loglevel error -f lavfi -i color=c=0x224466:s=16x16,format=rgb24 -frames:v 1 "$tmp/input.png"
for mock in brightnessctl wpctl powerprofilesctl;do
    printf '#!/bin/sh\necho "$0 $*" >> "$HOME/controls"\n' > "$tmp/$mock"
    chmod 700 "$tmp/$mock"
done
rc=0
dbus-run-session -- bash -eu -c '
    export DBUS_SYSTEM_BUS_ADDRESS="$DBUS_SESSION_BUS_ADDRESS"
    python3 tests/studio-portal.py & desktop=$!
    python3 tests/tools-player.py first & first=$!
    python3 tests/tools-player.py second & second=$!
    trap "kill $first $second $desktop 2>/dev/null || true" EXIT
    # The compositor socket can be ready before the private portal has
    # claimed its bus name. Start KWin only after the mock owns that name.
    for i in {1..80}; do [[ -f "$HOME/mock-ready" ]] && break; sleep 0.1; done
    test -f "$HOME/mock-ready" || { echo "Test portal did not start" >&2; exit 1; }
    kwin_wayland --virtual --width 1920 --height 1080 -s dynais-desk-test > "$HOME/kwin.log" 2>&1 &
    kw=$!
    trap "kill $kw $first $second $desktop 2>/dev/null || true; wait $kw || true" EXIT
    for i in {1..80}; do [[ -S "$HOME/dynais-desk-test" ]] && break; sleep 0.1; done
    test -S "$HOME/dynais-desk-test" || { cat "$HOME/kwin.log" >&2; exit 1; }
    export WAYLAND_DISPLAY=dynais-desk-test QT_QPA_PLATFORM=wayland QT_QUICK_BACKEND=software DYNAIS_SOFTWARE=1

    export PATH="$HOME:$PATH"
    rc=0
    timeout 75 env LD_PRELOAD="$HOME/desk.so" "$1" || rc=$?
    timeout 35 env LD_PRELOAD="$HOME/desk.so" "$1-settings" || rc=$?
    exit "$rc"
' test "${3:-target/release/dynais}" || rc=$?
if [[ -n "${DESK_SHOTS:-}" ]]; then
    mkdir -p "$DESK_SHOTS"
    cp "$tmp"/*.png "$DESK_SHOTS/"
fi
exit "$rc"
