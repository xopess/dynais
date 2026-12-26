#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
CXX=${CXX:-c++}
CXXFLAGS=${CXXFLAGS:-}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cpp=crates/dynais-daemon/cpp
mocbin=$(pkg-config --variable=libexecdir Qt6Core)/moc
"$mocbin" "$cpp/clipboard_source.h" -o "$tmp/moc.cpp"
# shellcheck disable=SC2086
"$CXX" -std=c++17 -fPIC $CXXFLAGS tests/productivity.cpp "$tmp/moc.cpp" "$cpp/clipboard_source.cpp" \
    $(pkg-config --cflags --libs Qt6Core Qt6Gui Qt6DBus Qt6Network) -o "$tmp/productivity"
"$tmp/productivity"
echo 'PASS clipboard policy, raster bounds, Tailscale response limits and node filtering'
