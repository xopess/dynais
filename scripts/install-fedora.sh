#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
echo "[DynaIS] Installing Rust & Qt6 dependencies for Fedora / Nobara / RHEL..."

sudo dnf install -y \
    cargo rust gcc-c++ pkgconf-pkg-config \
    qt6-qtbase-devel qt6-qtdeclarative-devel qt6-qtwayland layer-shell-qt \
    libX11-devel libXfixes-devel \
    NetworkManager bluez wireplumber pulseaudio-utils brightnessctl iproute dbus-tools glib2 \
    libxcb-devel wayland-devel qt6-qtwayland-devel glib2-devel qt6-qtsvg \
    xorg-x11-server-Xwayland xrandr xprop xset wlr-randr upower xdg-utils

bash "${ROOT_DIR}/scripts/install-files.sh"
