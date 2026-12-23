#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [[ -r /etc/os-release ]]; then
    # shellcheck disable=SC1091
    . /etc/os-release
    DISTRO_ID="${ID:-unknown}"
    DISTRO_LIKE="${ID_LIKE:-}"
else
    DISTRO_ID="unknown"
    DISTRO_LIKE=""
fi

echo "[DynaIS] Detected Linux distribution: ${DISTRO_ID} (like: ${DISTRO_LIKE:-none})"

if [[ "${DISTRO_ID}" =~ ^(arch|cachyos|endeavouros|manjaro|garuda|artix)$ ]] || [[ "${DISTRO_LIKE}" == *"arch"* ]]; then
    exec bash "${ROOT_DIR}/scripts/install-arch.sh"
elif [[ "${DISTRO_ID}" =~ ^(debian|ubuntu|linuxmint|pop|elementary|zorin|kali|neon|tuxedo)$ ]] || [[ "${DISTRO_LIKE}" == *"debian"* ]] || [[ "${DISTRO_LIKE}" == *"ubuntu"* ]]; then
    exec bash "${ROOT_DIR}/scripts/install-debian.sh"
elif [[ "${DISTRO_ID}" =~ ^(fedora|nobara|rhel|centos|rocky|almalinux|ultramarine)$ ]] || [[ "${DISTRO_LIKE}" == *"fedora"* ]] || [[ "${DISTRO_LIKE}" == *"rhel"* ]]; then
    exec bash "${ROOT_DIR}/scripts/install-fedora.sh"
elif [[ "${DISTRO_ID}" =~ ^(opensuse|opensuse-tumbleweed|opensuse-leap|opensuse-slowroll|sles)$ ]] || [[ "${DISTRO_LIKE}" == *"suse"* ]]; then
    exec bash "${ROOT_DIR}/scripts/install-opensuse.sh"
elif [[ "${DISTRO_ID}" == "void" ]]; then
    exec bash "${ROOT_DIR}/scripts/install-void.sh"
elif [[ "${DISTRO_ID}" == "alpine" ]]; then
    exec bash "${ROOT_DIR}/scripts/install-alpine.sh"
elif [[ "${DISTRO_ID}" == "nixos" ]]; then
    echo "[DynaIS] NixOS detected. Building/installing inside current Nix environment..."
    echo "[DynaIS] Tip: nix-shell -p rustc cargo gcc pkg-config qt6.qtbase qt6.qtdeclarative qt6.qtwayland kdePackages.layer-shell-qt xorg.libX11 xorg.libXfixes xorg.libxcb glib"
    exec bash "${ROOT_DIR}/scripts/install-files.sh"
else
    echo "[DynaIS] Generic Linux '${DISTRO_ID}'. Running Rust build & binary installer..."
    echo "[DynaIS] Required: cargo, rustc, g++, pkg-config, Qt6 (Core/Gui/Widgets/Qml/Quick/DBus/Wayland), libX11, libXfixes, and optional layer-shell-qt."
    exec bash "${ROOT_DIR}/scripts/install-files.sh"
fi
