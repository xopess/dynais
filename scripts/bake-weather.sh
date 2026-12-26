#!/usr/bin/env bash
# Developer tool only. Run in a Qt 6 session with a hardware scene graph.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
"${CXX:-c++}" -std=c++17 -fPIC scripts/bake-weather.cpp $(pkg-config --cflags --libs Qt6Quick) -o "$tmp/bake"
cd crates/dynais-daemon/qml
mkdir -p weather
"${QT_QSB:-$(pkg-config --variable=bindir Qt6Core)/qsb}" --qt6 --qsbversion 64 -o weather.frag.qsb weather.frag
QT_SCALE_FACTOR=1 "$tmp/bake"
