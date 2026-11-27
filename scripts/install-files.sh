#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="${HOME}/.local/bin"
SHARE_DIR="${HOME}/.local/share/dynais"
APP_DIR="${HOME}/.local/share/applications"
SYSTEMD_DIR="${HOME}/.config/systemd/user"

echo "[DynaIS] Installing binaries and shared modules..."
mkdir -p "${BIN_DIR}" "${SHARE_DIR}" "${APP_DIR}" "${SYSTEMD_DIR}"

install -m 755 "${ROOT_DIR}/src/dynais" "${BIN_DIR}/dynais"
install -m 755 "${ROOT_DIR}/src/dynais-settings" "${BIN_DIR}/dynais-settings"
install -m 755 "${ROOT_DIR}/src/dynais-ctl" "${BIN_DIR}/dynais-ctl"
install -m 644 "${ROOT_DIR}/src/dynais_core.py" "${SHARE_DIR}/dynais_core.py"
install -m 644 "${ROOT_DIR}/src/dynais_i18n.py" "${SHARE_DIR}/dynais_i18n.py"

install -m 644 "${ROOT_DIR}/packaging/dynais-settings.desktop" "${APP_DIR}/dynais-settings.desktop"
install -m 644 "${ROOT_DIR}/packaging/dev.dynais.Overlay.desktop" "${APP_DIR}/dev.dynais.Overlay.desktop"
install -m 644 "${ROOT_DIR}/packaging/dynais.service" "${SYSTEMD_DIR}/dynais.service"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "${APP_DIR}" >/dev/null 2>&1 || true
fi

if command -v systemctl >/dev/null 2>&1 && systemctl --user status >/dev/null 2>&1; then
    echo "[DynaIS] Enabling and starting systemd user service..."
    systemctl --user daemon-reload
    systemctl --user enable --now dynais.service
    systemctl --user restart dynais.service
else
    echo "[DynaIS] systemd user session not active; start manually with: ${BIN_DIR}/dynais &"
fi

echo "[DynaIS] Installation complete! Run 'dynais-settings' to customize."
