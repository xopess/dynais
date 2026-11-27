#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
echo "[DynaIS] Installing dependencies for Debian / Ubuntu / Linux Mint / Pop!_OS..."

sudo apt-get update
sudo apt-get install -y \
    python3 python3-dbus python3-pip \
    network-manager bluez wireplumber pulseaudio-utils brightnessctl iproute2 dbus

# Try distro PySide6 + layer-shell-qt6 packages first; fall back to pip for PySide6 if unavailable
sudo apt-get install -y qml6-module-org-kde-layershell liblayershellqtinterface6 2>/dev/null || true

if ! python3 -c "import PySide6" >/dev/null 2>&1; then
    if ! sudo apt-get install -y python3-pyside6.qtcore python3-pyside6.qtgui python3-pyside6.qtqml python3-pyside6.qtquick python3-pyside6.qtwidgets python3-pyside6.qtdbus 2>/dev/null; then
        echo "[DynaIS] Installing PySide6 via pip (--break-system-packages --user)..."
        python3 -m pip install --user --break-system-packages PySide6
    fi
fi

bash "${ROOT_DIR}/scripts/install-files.sh"
