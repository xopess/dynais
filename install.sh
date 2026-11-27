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

if [[ "${DISTRO_ID}" =~ ^(arch|cachyos|endeavouros|manjaro|garuda)$ ]] || [[ "${DISTRO_LIKE}" == *"arch"* ]]; then
    exec bash "${ROOT_DIR}/scripts/install-arch.sh"
elif [[ "${DISTRO_ID}" =~ ^(debian|ubuntu|linuxmint|pop|elementary|zorin|kali)$ ]] || [[ "${DISTRO_LIKE}" == *"debian"* ]] || [[ "${DISTRO_LIKE}" == *"ubuntu"* ]]; then
    exec bash "${ROOT_DIR}/scripts/install-debian.sh"
elif [[ "${DISTRO_ID}" =~ ^(fedora|nobara|rhel|centos|rocky|almalinux)$ ]] || [[ "${DISTRO_LIKE}" == *"fedora"* ]] || [[ "${DISTRO_LIKE}" == *"rhel"* ]]; then
    exec bash "${ROOT_DIR}/scripts/install-fedora.sh"
elif [[ "${DISTRO_ID}" =~ ^(opensuse|opensuse-tumbleweed|opensuse-leap|sles)$ ]] || [[ "${DISTRO_LIKE}" == *"suse"* ]]; then
    exec bash "${ROOT_DIR}/scripts/install-opensuse.sh"
elif [[ "${DISTRO_ID}" == "void" ]]; then
    exec bash "${ROOT_DIR}/scripts/install-void.sh"
elif [[ "${DISTRO_ID}" == "alpine" ]]; then
    exec bash "${ROOT_DIR}/scripts/install-alpine.sh"
else
    echo "[DynaIS] Unknown distribution '${DISTRO_ID}'. Installing DynaIS files without package manager step."
    echo "[DynaIS] Ensure Python 3.10+, PySide6, python-dbus, and layer-shell-qt are installed."
    exec bash "${ROOT_DIR}/scripts/install-files.sh"
fi
