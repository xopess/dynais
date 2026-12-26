#!/usr/bin/env bash
# Optional runtime services: UDisks2 (udisks2) for removable media and
# libpulse-simple.so.0 for timer sounds. Neither is required to start DynaIS.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
echo "[DynaIS] Installing Rust & Qt6 dependencies for Arch / CachyOS / Manjaro / EndeavourOS..."

sudo pacman -S --needed --noconfirm \
    rust gcc pkgconf qt6-base qt6-declarative qt6-wayland layer-shell-qt \
    libx11 libxfixes networkmanager bluez-utils wireplumber libpulse brightnessctl iproute2 dbus glib2 \
    libxcb wayland glib2-devel qt6-svg \
    xorg-xwayland xorg-xrandr xorg-xprop xorg-xset wlr-randr upower xdg-utils

# Optional metadata support. A missing development package must not prevent installation.
if [[ -z ${DYNAIS_NO_PIPEWIRE+x} ]] && ! pkg-config --exists libpipewire-0.3; then
    sudo pacman -S --needed --noconfirm libpipewire || echo "[DynaIS] PipeWire headers unavailable. Using the audio fallback when possible." >&2
fi

bash "${ROOT_DIR}/scripts/install-files.sh"
