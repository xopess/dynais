#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="${HOME}/.local/bin"
SHARE_DIR="${HOME}/.local/share/dynais"
APP_DIR="${HOME}/.local/share/applications"
ICON_DIR="${HOME}/.local/share/icons/hicolor/256x256/apps"
SYSTEMD_DIR="${HOME}/.config/systemd/user"

mkdir -p "${BIN_DIR}" "${SHARE_DIR}" "${APP_DIR}" "${ICON_DIR}" "${SYSTEMD_DIR}"

# Prefer building native binaries for the host libc/Qt6 when Cargo.toml & cargo are present;
# otherwise fall back to precompiled release binaries in bin/ if compatible.
SRC_BIN_DIR=""
if [[ -f "${ROOT_DIR}/Cargo.toml" ]] && command -v cargo >/dev/null 2>&1; then
    echo "[DynaIS] Compiling optimized native Rust binaries (cargo build --release)..."
    (cd "${ROOT_DIR}" && cargo build --release)
    SRC_BIN_DIR="${ROOT_DIR}/target/release"
elif [[ -x "${ROOT_DIR}/bin/dynais" ]] && "${ROOT_DIR}/bin/dynais" --version >/dev/null 2>&1; then
    echo "[DynaIS] Using compatible prebuilt Rust binaries..."
    SRC_BIN_DIR="${ROOT_DIR}/bin"
elif [[ -x "${ROOT_DIR}/target/release/dynais" ]]; then
    SRC_BIN_DIR="${ROOT_DIR}/target/release"
else
    echo "[DynaIS] ERROR: Could not find prebuilt compatible binaries or 'cargo' to compile from source." >&2
    exit 1
fi

echo "[DynaIS] Installing native Rust binaries to ${BIN_DIR}..."
rm -f "${SHARE_DIR}/dynais_core.py" "${SHARE_DIR}/dynais_i18n.py"
rm -rf "${SHARE_DIR}/__pycache__"

for b in dynais dynais-settings dynais-ctl; do
    install -m 755 "${SRC_BIN_DIR}/${b}" "${BIN_DIR}/${b}.new"
    mv -f "${BIN_DIR}/${b}.new" "${BIN_DIR}/${b}"
done

# Desktop launchers inherit the session PATH, which may omit ~/.local/bin.
# Escape Exec as one argument, then escape backslashes for the key file.
install_launcher() {
    local desktop="$1" exe="$BIN_DIR/$2" quoted literal line tmp
    [[ "$exe" != *$'\n'* && "$exe" != *$'\r'* ]] || return 1
    literal=${exe//\\/\\\\}
    quoted=${exe//\\/\\\\}
    quoted=${quoted//\"/\\\"}
    quoted=${quoted//\$/\\\$}
    quoted=${quoted//\`/\\\`}
    quoted=${quoted//%/%%}
    quoted=${quoted//\\/\\\\}
    tmp=$(mktemp "$APP_DIR/.dynais.XXXXXXXX")
    while IFS= read -r line || [[ -n "$line" ]]; do
        case "$line" in
            # GLib checks the executable before expanding %% field codes.
            Exec=*) if [[ "$exe" == *%* ]]; then
                        printf 'Exec="%s" "%s"\n' "$(type -P env)" "$quoted"
                    else
                        printf 'Exec="%s"\n' "$quoted"
                    fi ;;
            TryExec=*) printf 'TryExec=%s\n' "$literal" ;;
            *) printf '%s\n' "$line" ;;
        esac
    done < "$ROOT_DIR/packaging/$desktop" > "$tmp"
    chmod 644 "$tmp"
    mv -f "$tmp" "$APP_DIR/$desktop"
}
install_launcher dynais-settings.desktop dynais-settings
install_launcher dev.dynais.Overlay.desktop dynais
if [[ -f "${ROOT_DIR}/packaging/dynais-settings.png" ]]; then
    install -m 644 "${ROOT_DIR}/packaging/dynais-settings.png" "${ICON_DIR}/dynais-settings.png"
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -f -t "${HOME}/.local/share/icons/hicolor" >/dev/null 2>&1 || true
    fi
fi
install -m 644 "${ROOT_DIR}/packaging/dynais.service" "${SYSTEMD_DIR}/dynais.service"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "${APP_DIR}" >/dev/null 2>&1 || true
fi

if command -v systemctl >/dev/null 2>&1 && systemctl --user show-environment >/dev/null 2>&1; then
    echo "[DynaIS] Enabling and restarting systemd user service..."
    systemctl --user daemon-reload
    systemctl --user enable dynais.service
    systemctl --user restart dynais.service
else
    echo "[DynaIS] OpenRC / runit / dinit / non-systemd session detected."
    echo "[DynaIS] Start in your compositor autostart with: ${BIN_DIR}/dynais &"
fi

echo "[DynaIS] Installation complete! Native Rust binaries installed. Run 'dynais-settings' to customize."
