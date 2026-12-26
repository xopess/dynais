#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export HOME="$tmp" XDG_RUNTIME_DIR="$tmp" XDG_CONFIG_HOME="$tmp/config" XDG_CACHE_HOME="$tmp/cache"
unset DISPLAY WAYLAND_DISPLAY WAYLAND_SOCKET
cpp=crates/dynais-daemon/cpp
"$(pkg-config --variable=libexecdir Qt6Core)/moc" "$cpp/studio.h" -o "$tmp/meta.cpp"
c++ -fPIC -std=c++20 -DDYNAIS_HAVE_XCB -I"$cpp" "$cpp/studio.cpp" "$tmp/meta.cpp" tests/studio.cpp \
    $(pkg-config --cflags --libs Qt6Gui Qt6Concurrent Qt6DBus Qt6Test xcb) -o "$tmp/studio"
cat > "$tmp/gst-launch-1.0" <<'MOCK'
#!/bin/bash
set -eu
for arg in "$@";do
    case "$arg" in
        fd=*) fd=$(cut -d= -f2 <<<"$arg");;
        location=*) output=$(cut -d= -f2- <<<"$arg");;
    esac
done
test "$(readlink "/proc/$$/fd/$fd")" = "$HOME/input.png"
cp "$HOME/input.png" "$output"
MOCK
chmod 700 "$tmp/gst-launch-1.0"
ffmpeg -loglevel error -f lavfi -i color=c=blue:s=16x16 -frames:v 1 "$tmp/input.png"
dbus-run-session -- bash -eu -c '
    export DBUS_SYSTEM_BUS_ADDRESS="$DBUS_SESSION_BUS_ADDRESS"
    python3 tests/studio-portal.py > "$HOME/portal.log" 2>&1 & portal=$!
    kwin_wayland --virtual --width 1280 --height 960 -s isolated-test > "$HOME/kwin.log" 2>&1 & kw=$!
    trap "kill $portal $kw 2>/dev/null || true" EXIT
    for i in {1..80}; do [[ -S "$HOME/isolated-test" && -f "$HOME/mock-ready" ]] && break; sleep 0.1; done
    test -f "$HOME/mock-ready" || { cat "$HOME/portal.log";exit 1; }
    WAYLAND_DISPLAY=isolated-test Xwayland -geometry 800x600 -displayfd 3 -nolisten tcp 3>"$HOME/id" > "$HOME/x.log" 2>&1 & x=$!
    trap "kill $portal $kw $x 2>/dev/null || true" EXIT
    for i in {1..80}; do [[ -s "$HOME/id" ]] && break; sleep 0.1; done
    test -s "$HOME/id" || { tail "$HOME/x.log";exit 1; }
    export DISPLAY=":$(cat "$HOME/id")" QT_QPA_PLATFORM=xcb PATH="$HOME:$PATH"
    timeout 70 "$HOME/studio" || { cat "$HOME/portal.log";exit 1; }
'
