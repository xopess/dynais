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
    "${HOME}/.local/share/icons/hicolor/48x48/apps/dynais-settings.png" \
    "${HOME}/.local/share/icons/hicolor/64x64/apps/dynais-settings.png" \
    "${HOME}/.local/share/icons/hicolor/128x128/apps/dynais-settings.png" \
    "${HOME}/.local/share/icons/hicolor/256x256/apps/dynais-settings.png" \
    "${HOME}/.config/systemd/user/dynais.service"

rm -rf "${HOME}/.local/share/dynais" "${HOME}/.local/share/gnome-shell/extensions/dynais-bridge@dynais.dev"

if command -v systemctl >/dev/null 2>&1; then
    systemctl --user daemon-reload >/dev/null 2>&1 || true
fi

echo "[DynaIS] Uninstalled. User config at ~/.config/dynais/ was preserved."
