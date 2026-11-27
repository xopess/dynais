#!/usr/bin/env bash
set -euo pipefail

echo "[DynaIS] Stopping and disabling service..."
if command -v systemctl >/dev/null 2>&1; then
    systemctl --user disable --now dynais.service >/dev/null 2>&1 || true
fi

rm -f \
    "${HOME}/.local/bin/dynais" \
    "${HOME}/.local/bin/dynais-settings" \
    "${HOME}/.local/bin/dynais-ctl" \
    "${HOME}/.local/share/applications/dynais-settings.desktop" \
    "${HOME}/.local/share/applications/dev.dynais.Overlay.desktop" \
    "${HOME}/.config/systemd/user/dynais.service"

rm -rf "${HOME}/.local/share/dynais"

if command -v systemctl >/dev/null 2>&1; then
    systemctl --user daemon-reload >/dev/null 2>&1 || true
fi

echo "[DynaIS] Uninstalled. User config at ~/.config/dynais/ was preserved."
