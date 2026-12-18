#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
echo "[DynaIS] Installing Rust & Qt6 dependencies for openSUSE Tumbleweed / Leap..."

sudo zypper --non-interactive install \
    cargo rust gcc-c++ pkg-config \
    qt6-base-devel qt6-declarative-devel qt6-declarative-imports qt6-wayland layer-shell-qt6 \
    libX11-devel libXfixes-devel \
    NetworkManager bluez wireplumber pulseaudio-utils brightnessctl iproute2 dbus-1 glib2-tools \
    libxcb-devel wayland-devel qt6-wayland-devel glib2-devel libQt6Svg6 layer-shell-qt6-imports \
    xwayland xrandr xprop xset wlr-randr upower xdg-utils

bash "${ROOT_DIR}/scripts/install-files.sh"
