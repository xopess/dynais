#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
CXX="${CXX:-c++}"
CXXFLAGS="${CXXFLAGS:-}"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cpp=crates/dynais-daemon/cpp
mocbin=$(pkg-config --variable=libexecdir Qt6Core)/moc
"$mocbin" "$cpp/lyric_strip.h" -o "$tmp/moc.cpp"
# shellcheck disable=SC2086
"$CXX" -std=c++17 -fPIC $CXXFLAGS tests/lyric_strip.cpp "$tmp/moc.cpp" "$cpp/lyric_strip.cpp" \
    $(pkg-config --cflags --libs Qt6Core Qt6Test Qt6Concurrent) -o "$tmp/lyrics"
"$tmp/lyrics"
echo 'PASS lyrics consent, stale reply, seek, rate, pause, hide, opt-out'
# shellcheck disable=SC2086
"$CXX" -std=c++17 $CXXFLAGS tests/spectrum.cpp -o "$tmp/spectrum"
"$tmp/spectrum"
echo 'PASS FFT tones, anti-phase, silence, clipped and non-finite audio, 4/14/32 bands'
