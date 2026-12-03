#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
echo "[DynaIS] Installing Rust & Qt6 dependencies for Alpine Linux..."

sudo apk add --no-cache \
    rust cargo build-base pkgconf \
    qt6-qtbase-dev qt6-qtdeclarative-dev qt6-qtwayland layer-shell-qt \
    libx11-dev libxfixes-dev \
    networkmanager bluez wireplumber pulseaudio-utils brightnessctl iproute2 dbus glib

bash "${ROOT_DIR}/scripts/install-files.sh"
