#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
echo "[DynaIS] Installing dependencies for openSUSE Tumbleweed / Leap..."

sudo zypper --non-interactive install \
    python3 python3-pyside6 python3-dbus-python layer-shell-qt6 \
    NetworkManager bluez wireplumber pulseaudio-utils brightnessctl iproute2 dbus-1

bash "${ROOT_DIR}/scripts/install-files.sh"
