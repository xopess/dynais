#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
echo "[DynaIS] Installing Rust & Qt6 dependencies for Void Linux..."

elevate=()
if (( EUID != 0 )); then
    if command -v sudo >/dev/null 2>&1; then
        elevate=(sudo)
    elif command -v doas >/dev/null 2>&1; then
        elevate=(doas)
    else
        echo "[DynaIS] Install doas or sudo to install system dependencies." >&2
        exit 1
    fi
fi

"${elevate[@]}" xbps-install -Sy \
    rust cargo base-devel pkg-config \
    qt6-base-devel qt6-declarative-devel qt6-wayland layer-shell-qt \
    libX11-devel libXfixes-devel \
    NetworkManager bluez wireplumber pulseaudio-utils brightnessctl iproute2 dbus glib \
    libxcb-devel wayland-devel qt6-wayland-devel glib-devel qt6-svg \
    xorg-server-xwayland xrandr xprop xset wlr-randr upower xdg-utils

bash "${ROOT_DIR}/scripts/install-files.sh"
