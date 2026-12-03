# DynaIS — Universal Native Rust Dynamic Island & Control Center for Linux

**DynaIS (`v3.0.0`)** is a **100% Native Rust + Qt6/QML** Dynamic Island & Control Center for Linux desktops (**Wayland & X11**). Built as a modular Cargo workspace (`dynais-core`, `dynais-daemon`, `dynais-settings`, `dynais-ctl`) with GPU-accelerated QtQuick/QML and `layer-shell-qt`, it delivers ultra-low memory & CPU usage, VSync-locked animations, live media controls, unified desktop notifications, a real-time `/proc` Task Manager, display resolution & refresh-rate controls, a Calendar & Planner, and a Material 3 Customization Center.

---

## Desktop Environment Compatibility

| Desktop Environment | Status |
| :--- | :--- |
| **KDE Plasma** (Wayland & X11) | **Tested** |
| **GNOME** (Wayland & X11) | **Tested** |
| **Other DEs / Compositors** (Hyprland, Sway, XFCE, Cinnamon, MATE, Niri, COSMIC, River, Wayfire, i3, bspwm, LXQt) | **Untested** |

---

## Key Features

- **Dynamic Island Pill & Apple-Style 3D Stacked Tasks**
  - Clean floating pill at the top center of your screen with resting clock, compact media view, expanded media player with integrated seek bar, volume/brightness OSD, and marquee auto-scrolling for long titles.
  - **3D Stacked Multi-Task Queue:** Active media players and tasks queue cleanly behind the Dynamic Island; switch tasks with mouse wheel, Wayland touchpad, or by clicking a card/bubble.
  - **In-Island & Desktop Type-to-Search:** Hover over the island or start typing on the empty desktop (KWin script on KDE, `dynais-bridge@dynais.dev` extension on GNOME) to launch `.desktop` / Flatpak / Snap / NixOS apps, evaluate arithmetic expressions, run commands, or search the web.
  - **Fullscreen Game Guard & Browser Fullscreen Option:** Automatically disables interaction and hides when a fullscreen game hides the cursor (CS2 / Steam / Gamescope), plus an optional setting to stay visible during fullscreen browser videos.

- **5-Page Customizable Control Center**
  - **Calendar & Planner:** Monthly 42-day grid, daily agenda, `HH:MM` auto-formatted plans, completion checkmarks, and persistent event storage.
  - **Live Task Manager:** Native Rust `/proc` process monitor showing **CPU %**, **Memory**, **Disk I/O**, and **Network throughput** with live auto-refresh and process actions (`End`, `Force`, `Pause`, `Resume`).
  - **Main Controls:** Wi-Fi (with in-island network scanner & `0600` secure password prompt), Bluetooth (BlueZ D-Bus `ObjectManager` scanner), Display Resolution & Refresh Rate switcher with **10-second confirmation & auto-revert** (KDE `kscreen-doctor` & GNOME Mutter `DisplayConfig`), Audio Mute, Dark/Light theme toggle, Volume & Brightness sliders, and Media Player with 7 VSync-locked `FrameAnimation` album-art effects (`Prism`, `Ripple`, `Starfield`, `Pulse`, `Wave`, `Particles`, `Neon`).
  - **Extra Toggles & App Shortcuts:** `Hotspot`, `Night Light`, `Airplane Mode`, `Do Not Disturb`, and customizable app launchers.
  - **Unified Notifications Center:** Suppresses built-in DE notification popups while DynaIS is running (KDE, GNOME, Cinnamon, MATE, XFCE, `dunst`, `mako`, `swaync`), shows notifications directly in the Dynamic Island with action buttons, click-to-focus/launch, and per-app **Silent / Block** rules.
  - **Android-Style Edit Mode:** Reorder menu tabs, tiles, sections, and button sizes with transactional **Save / Cancel**.

- **Material 3 Customization Center (`dynais-settings`)**
  - Single-instance native Wayland/X11 window with automatic focus-raise (`XDG_ACTIVATION_TOKEN`) and custom Dynamic Island app icon.
  - **40 License-Free Clock Fonts** (SIL Open Font License 1.1) + Original default font.
  - **40 Interface Languages** with instant live UI switching.
  - **Global Keyboard Shortcuts:** Native sync via `kglobalaccel` on KDE and `gsettings` custom keybindings on GNOME.
  - **Theme Presets & Custom Theme Creator:** 9 built-in themes + custom color & opacity themes.
  - **Backup, Restore & GitHub Auto-Updater:** Export/import JSON backups, quick snapshots, and SHA256-verified GitHub updates.

---

## Requirements

- **Build:** `rustc` & `cargo` (Rust 1.75+), `g++` (C++17), `pkg-config`, Qt6 development headers (`Qt6Core`, `Qt6Gui`, `Qt6Widgets`, `Qt6Qml`, `Qt6Quick`, `Qt6DBus`), `libX11`, `libXfixes`.
- **Runtime:** Qt6 QML/Quick + Qt6 Wayland (`qt6-wayland`), `layer-shell-qt` (recommended for Wayland compositors like KDE/Hyprland/Sway), `dbus`, `wireplumber` / `pulseaudio-utils` (`pactl`), `NetworkManager`, `bluez`, `brightnessctl`, `iproute2`, `glib2` (`gsettings` / `gdbus`).

---

## Supported Linux Distributions

Arch / CachyOS / Manjaro / EndeavourOS, Debian / Ubuntu / Linux Mint / Pop!_OS, Fedora / Nobara / RHEL, openSUSE Tumbleweed / Leap, Void Linux, Alpine Linux (`musl`), NixOS, and generic Linux.

---

## Installation

### Universal Auto-Installer (Recommended)
```bash
git clone https://github.com/xopess/dynais.git
cd dynais
chmod +x install.sh
./install.sh
```

`install.sh` detects your Linux distribution, installs the required Rust & Qt6 system packages, compiles the LTO-optimized native Rust binaries (`~/.local/bin/dynais`, `dynais-settings`, `dynais-ctl`), installs desktop entries & app icon, and enables the `systemd --user` service (`dynais.service`).

### Manual Cargo Build
```bash
cargo build --release
bash ./scripts/install-files.sh
```

### Uninstall
```bash
./uninstall.sh
```
