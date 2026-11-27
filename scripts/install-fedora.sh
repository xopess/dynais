#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
echo "[DynaIS] Installing dependencies for Fedora / Nobara / RHEL..."

sudo dnf install -y \
    python3 python3-pyside6 python3-dbus layer-shell-qt \
    NetworkManager bluez wireplumber pulseaudio-utils brightnessctl iproute dbus-tools

bash "${ROOT_DIR}/scripts/install-files.sh"
