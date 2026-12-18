#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
echo "[DynaIS] Installing Rust & Qt6 dependencies for Arch / CachyOS / Manjaro / EndeavourOS..."

sudo pacman -S --needed --noconfirm \
    rust gcc pkgconf qt6-base qt6-declarative qt6-wayland layer-shell-qt \
    libx11 libxfixes networkmanager bluez-utils wireplumber libpulse brightnessctl iproute2 dbus glib2 \
    libxcb wayland glib2-devel qt6-svg \
    xorg-xwayland xorg-xrandr xorg-xprop xorg-xset wlr-randr upower xdg-utils

bash "${ROOT_DIR}/scripts/install-files.sh"
