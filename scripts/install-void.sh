#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
echo "[DynaIS] Installing dependencies for Void Linux..."

sudo xbps-install -Sy \
    python3 python3-PySide6 python3-dbus layer-shell-qt \
    NetworkManager bluez wireplumber brightnessctl iproute2 dbus

bash "${ROOT_DIR}/scripts/install-files.sh"
