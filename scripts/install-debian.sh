#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
echo "[DynaIS] Installing Rust & Qt6 dependencies for Debian / Ubuntu / Linux Mint / Pop!_OS..."

sudo apt-get update
sudo apt-get install -y \
    cargo rustc build-essential pkg-config \
    qt6-base-dev qt6-declarative-dev qt6-wayland \
    libx11-dev libxfixes-dev \
    qml6-module-qtquick qml6-module-qtquick-window qml6-module-qtquick-controls \
    qml6-module-qtquick-layouts qml6-module-qtquick-templates \
    network-manager bluez wireplumber pulseaudio-utils brightnessctl iproute2 dbus libglib2.0-bin

# QtQuick.Effects and KDE LayerShell packages (available on Ubuntu 24.04+ / Debian 13+; graceful fallback on older releases)
sudo apt-get install -y qml6-module-qtquick-effects 2>/dev/null || true
sudo apt-get install -y qml6-module-org-kde-layershell liblayershellqtinterface6 2>/dev/null || true

bash "${ROOT_DIR}/scripts/install-files.sh"
