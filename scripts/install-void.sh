#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
echo "[DynaIS] Installing Rust & Qt6 dependencies for Void Linux..."

sudo xbps-install -Sy \
    rust cargo base-devel pkg-config \
    qt6-base-devel qt6-declarative-devel qt6-wayland layer-shell-qt \
    libX11-devel libXfixes-devel \
    NetworkManager bluez wireplumber pulseaudio-utils brightnessctl iproute2 dbus glib

bash "${ROOT_DIR}/scripts/install-files.sh"
