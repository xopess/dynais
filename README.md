# DynaIS — Dynamic Island and Control Center for Linux

DynaIS is an open-source Dynamic Island for Wayland and X11 desktops. The floating overlay puts media controls, notifications, app search, and quick settings at the top of your screen. It's built with Rust and Qt 6.

[Install DynaIS](#installation) · [Troubleshooting](#troubleshooting) · [Release notes](https://github.com/xopess/dynais/releases)

## Features

- **Media controls** for MPRIS-compatible players, with track switching and seeking.
- **Notification center** with notification actions and per-app mute and block rules.
- **Control center** with Wi-Fi, Bluetooth, volume, brightness, display settings, a calendar, and a live task manager.
- **App launcher** with search for installed apps, quick calculations, and web search.
- **DynaIS Settings** for themes, layouts, global shortcuts, and backups.

## Linux compatibility

DynaIS has been tested on **KDE Plasma** and **GNOME** with both Wayland and X11. Support for other desktop environments and compositors is unverified.

The installer handles dependencies for Arch, Debian and Ubuntu, Fedora, openSUSE, Void Linux, and Alpine Linux. On NixOS and other distributions, install the build dependencies first.

## Installation

Run the installer from a terminal in your graphical session.

```bash
git clone https://github.com/xopess/dynais.git
cd dynais
./install.sh
```

The installer builds DynaIS, installs it under `~/.local/bin`, and starts `dynais.service` when a systemd user session is available. On systems without one, run `~/.local/bin/dynais` from your desktop session or add it to your desktop's autostart.

For a manual install, first install Rust and Cargo, a C++17 compiler, `pkg-config`, Qt 6 development and QML packages, and the X11 and Xfixes development libraries. Then run `bash ./scripts/install-files.sh` from the repository root to build and install.

## Usage

Open **DynaIS Settings** from your app menu to customize the overlay. Use `dynais-ctl open controls` to open the control center or `dynais-ctl search` to open app search.

## Troubleshooting

### The Dynamic Island is missing or the service won't start

Check whether DynaIS responds. If you use systemd, check the service and its logs.

```bash
~/.local/bin/dynais-ctl ping
systemctl --user status dynais.service
journalctl --user -u dynais.service -b -n 50 --no-pager
```

A running daemon replies with `PONG`. If it responds but the island is missing, exit fullscreen and check the fullscreen visibility options in **DynaIS Settings**. If you use a desktop without systemd, run `~/.local/bin/dynais` in a graphical terminal to see startup errors directly.

### Qt or QML errors

For a build error from `pkg-config`, check that your distribution's Qt 6 development packages are installed. For a QML import error at startup, install the Qt 6 module named in the log. On KDE Plasma Wayland, check the Qt 6 Wayland and LayerShellQt packages if the error mentions the Wayland platform plugin or `org.kde.layershell`.

### A command is missing

If you see `command not found` after installing, use the full path (for example, `~/.local/bin/dynais-settings`) or add `~/.local/bin` to your shell's `PATH`.

### Typing on the GNOME desktop doesn't open search

DynaIS installs its GNOME Shell extension on first launch. Log out and back in if GNOME hasn't loaded it, then check its status with `gnome-extensions info dynais-bridge@dynais.dev`.

### Media or quick settings don't work

Start playback in an MPRIS-compatible player. For Wi-Fi and Bluetooth, check that NetworkManager (`nmcli`) and BlueZ are running, respectively. For volume, check that `wpctl status` or `pactl info` can connect to your audio service.

If the issue persists, include your DynaIS version (`dynais-ctl version`), Linux distribution, desktop environment, session type (Wayland or X11), and relevant errors. [Open a GitHub issue](https://github.com/xopess/dynais/issues).

## Uninstall

Run `./uninstall.sh` from the repository root.

## License

[MIT](LICENSE)
