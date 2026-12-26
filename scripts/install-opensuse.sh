#!/usr/bin/env bash
# Optional runtime services: UDisks2 (udisks2) for removable media and
# libpulse-simple.so.0 for timer sounds. Neither is required to start DynaIS.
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

# Optional metadata support. A missing development package must not prevent installation.
if [[ -z ${DYNAIS_NO_PIPEWIRE+x} ]] && ! pkg-config --exists libpipewire-0.3; then
    sudo zypper --non-interactive install pipewire-devel || echo "[DynaIS] PipeWire headers unavailable. Using the audio fallback when possible." >&2
fi

bash "${ROOT_DIR}/scripts/install-files.sh"
