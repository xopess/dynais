#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
echo "[DynaIS] Installing dependencies for Alpine Linux..."

sudo apk add --no-cache \
    python3 py3-pyside6 py3-dbus layer-shell-qt \
    networkmanager bluez wireplumber brightnessctl iproute2 dbus

bash "${ROOT_DIR}/scripts/install-files.sh"
