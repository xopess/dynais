#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
echo "[DynaIS] Installing dependencies for Arch / CachyOS / Manjaro / EndeavourOS..."

sudo pacman -S --needed --noconfirm \
    python pyside6 python-dbus layer-shell-qt \
    networkmanager bluez-utils wireplumber brightnessctl iproute2 dbus

bash "${ROOT_DIR}/scripts/install-files.sh"
