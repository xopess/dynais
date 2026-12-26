#!/usr/bin/env bash
# Optional runtime services: UDisks2 (udisks2) for removable media and
# libpulse-simple.so.0 for timer sounds. Neither is required to start DynaIS.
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

# Optional metadata support. A missing development package must not prevent installation.
if [[ -z ${DYNAIS_NO_PIPEWIRE+x} ]] && ! pkg-config --exists libpipewire-0.3; then
    sudo dnf install -y pipewire-devel || echo "[DynaIS] PipeWire headers unavailable. Using the audio fallback when possible." >&2
fi

bash "${ROOT_DIR}/scripts/install-files.sh"
