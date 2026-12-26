#!/usr/bin/env bash
# Use a throwaway D-Bus session and Qt window. No access to the desktop clipboard.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
for header in bridge_shim.h live_desktop.h; do
    sed -E 's/^([[:space:]]*)private:/\1public:/' "crates/dynais-daemon/cpp/$header" > "$tmp/$header"
done
"${CXX:-c++}" -std=c++17 -fPIC -shared -I"$tmp" tests/card_geometry.cpp \
    $(pkg-config --cflags --libs Qt6Quick Qt6Test Qt6DBus) -o "$tmp/geometry.so"
export HOME="$tmp" XDG_RUNTIME_DIR="$tmp" XDG_CONFIG_HOME="$tmp/config" XDG_CACHE_HOME="$tmp/cache"
export XDG_STATE_HOME="$tmp/state" XDG_DATA_HOME="$tmp/data" XDG_CURRENT_DESKTOP=DynaISTest
mkdir -p "$XDG_CONFIG_HOME/dynais"
printf 'auto_update = false\ncc_close_on_outside_click = false\n' > "$XDG_CONFIG_HOME/dynais/config.toml"
unset DISPLAY WAYLAND_DISPLAY WAYLAND_SOCKET
export GEOMETRY_QML="$PWD/tests/CardGeometry.qml"
export QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software DYNAIS_FORCE_XDG=1 DYNAIS_SOFTWARE=1 XDG_SESSION_TYPE=tty
dbus-run-session -- bash -c 'export DBUS_SYSTEM_BUS_ADDRESS="$DBUS_SESSION_BUS_ADDRESS"; exec env LD_PRELOAD="$1" "$2"' \
    test "$tmp/geometry.so" "${1:-target/release/dynais}"
