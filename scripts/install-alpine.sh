#!/usr/bin/env bash
# Optional runtime services: UDisks2 (udisks2) for removable media and
# libpulse-simple.so.0 for timer sounds. Neither is required to start DynaIS.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
echo "[DynaIS] Installing Rust & Qt6 dependencies for Alpine Linux..."

elevate=()
if (( EUID != 0 )); then
    if command -v doas >/dev/null 2>&1; then
        elevate=(doas)
    elif command -v sudo >/dev/null 2>&1; then
        elevate=(sudo)
    else
        echo "[DynaIS] Install doas or sudo to install system dependencies." >&2
        exit 1
    fi
fi

"${elevate[@]}" apk add --no-cache \
    rust cargo build-base pkgconf \
    qt6-qtbase-dev qt6-qtdeclarative-dev qt6-qtwayland layer-shell-qt \
    libx11-dev libxfixes-dev \
    networkmanager bluez wireplumber pulseaudio-utils brightnessctl iproute2 dbus glib \
    libxcb-dev wayland-dev qt6-qtwayland-dev qt6-qtbase-x11 qt6-qtsvg glib-dev networkmanager-cli networkmanager-wifi iproute2-ss \
    xwayland xrandr xprop xset wlr-randr upower xdg-utils

# Optional metadata support. A missing development package must not prevent installation.
if [[ -z ${DYNAIS_NO_PIPEWIRE+x} ]] && ! pkg-config --exists libpipewire-0.3; then
    "${elevate[@]}" apk add --no-cache pipewire-dev || echo "[DynaIS] PipeWire headers unavailable. Using the audio fallback when possible." >&2
fi

bash "${ROOT_DIR}/scripts/install-files.sh"
