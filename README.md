# DynaIS — Universal Dynamic Island & Control Center for Linux

**DynaIS (`v1.0.0`)** is a lightweight, high-FPS, Apple-inspired **Dynamic Island & Control Center** for Linux desktops (Wayland & X11). Built with Python, PySide6 (QtQuick / QML), and `layer-shell-qt`, it delivers smooth animations, live media controls, system notifications, a Windows-style Task Manager, quick hardware toggles, and a Material 3 Customization Center.

---

## Features

- **Dynamic Island Pill & Multi-Task Bubbles**
  - Clean floating pill at the top center of your screen with clock, compact media view, expanded media player, volume/brightness OSD, and native desktop notifications (`org.freedesktop.Notifications`).
  - **Multi-Task Split Island:** Shows your primary task in the main pill and detached circular bubbles for additional active media players; click any bubble to swap tasks.
  - **In-Island Type-to-Search:** Hover over the island and start typing to launch installed apps, evaluate math expressions, run commands, or search the web.
  - **Fullscreen Game Mode:** Automatically hides in fullscreen apps & games (including **Gamescope** / Steam / CS2), and smoothly peeks when you move your cursor to the top-center edge.

- **3-Page Control Center**
  - **Left Page — Task Manager:** Live grouped process list showing **CPU %**, **Memory**, **Disk I/O**, and **Network throughput**, sortable columns, and right-click actions (`End`, `Force`, `Pause`, `Resume`).
  - **Center Page — Main Controls:** Wi-Fi (with in-island network scanner & password prompt), Bluetooth (with device manager & unnamed-device filter), Audio Mute, Dark/Light theme toggle, interactive Volume & Brightness sliders, and Media Player with album-art reactive background effects (`Aurora`, `Pulse`, `Wave`, `Orbs`, `Neon`).
  - **Right Page — Extra Toggles & App Shortcuts:** `Hotspot`, `Night Light`, `Airplane Mode`, `Do Not Disturb`, and customizable application shortcuts with right-click context actions (`New Tab`, `New Window`, `Private Window`, `.desktop` actions).
  - Switch pages smoothly using the footer arrows, page dots, or mouse wheel.

- **Material 3 Customization Center (`dynais-settings`)**
  - **40 License-Free Clock Fonts** (SIL Open Font License 1.1) + Original default font.
  - **40 Languages** with instant live UI switching.
  - **Theme Presets & Custom Colors:** 9 built-in themes + custom background, accent, text colors, and opacity.
  - **Backup & Restore:** Export/import settings and shortcuts to JSON or create quick snapshots.
  - **Built-in GitHub Updater:** Checks for new releases and updates binaries atomically while preserving your configuration.

---

## Requirements

- **Python 3.10+**
- **PySide6** (`Qt6Core`, `Qt6Gui`, `Qt6Qml`, `Qt6Quick`, `Qt6Widgets`, `Qt6DBus`)
- **layer-shell-qt** (recommended on KDE Plasma / Wayland compositors; automatic XDG/X11 fallback included)
- **python-dbus**
- Optional system utilities for hardware controls: `networkmanager` (`nmcli`), `bluez` (`bluetoothctl`), `wireplumber` (`wpctl`) or `pulseaudio-utils` (`pactl`), `brightnessctl`, `iproute2` (`ss`)

---

## Installation

### Universal Auto-Installer (Recommended)
```bash
git clone https://github.com/xopess/dynais.git
cd dynais
chmod +x install.sh
./install.sh
```

`install.sh` automatically detects your Linux distribution and installs the required dependencies, binaries (`~/.local/bin/dynais`, `dynais-settings`, `dynais-ctl`), shared modules (`~/.local/share/dynais/`), desktop entries, and enables the `systemd --user` service (`dynais.service`).

### Distro-Specific Install Scripts
If you prefer to run the installer for your specific distribution directly:

| Distribution Family | Package Manager | Script |
|---|---|---|
| Arch Linux / CachyOS / Manjaro / EndeavourOS | `pacman` | `./scripts/install-arch.sh` |
| Debian / Ubuntu / Linux Mint / Pop!_OS | `apt` | `./scripts/install-debian.sh` |
| Fedora / Nobara / RHEL | `dnf` | `./scripts/install-fedora.sh` |
| openSUSE Tumbleweed / Leap | `zypper` | `./scripts/install-opensuse.sh` |
| Void Linux | `xbps-install` | `./scripts/install-void.sh` |
| Alpine Linux | `apk` | `./scripts/install-alpine.sh` |

To uninstall:
```bash
./uninstall.sh
```

---

## Usage & CLI (`dynais-ctl`)

- Open **DynaIS Settings** from your application menu or right-click the Dynamic Island.
- Control via CLI:
  ```bash
  dynais-ctl ping
  dynais-ctl toggle
  dynais-ctl notify "Title" "Message"
  dynais-ctl show volume 75
  dynais-ctl show brightness 85
  dynais-ctl backup
  ```

---

## License

Licensed under the [MIT License](LICENSE). Bundled clock font selections use the **SIL Open Font License 1.1** and are downloaded on demand from the official Google Fonts repository.
