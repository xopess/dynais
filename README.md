# DynaIS — Dynamic Island and Control Center for Linux

DynaIS is an open-source Dynamic Island for Wayland and X11 desktops. The floating overlay puts media controls, notifications, app search, and quick settings at the top of your screen. It's built with Rust and Qt 6.

[Install DynaIS](#installation) · [Troubleshooting](#troubleshooting) · [Release notes](https://github.com/xopess/dynais/releases)

## Features

- **Media controls** for MPRIS-compatible players, with track switching and seeking.
- **Notification center** with notification actions and per-app mute and block rules.
- **Control center** with Wi-Fi, Bluetooth, volume, brightness, display settings, a calendar, and a live task manager.
- **App launcher** with search for installed apps, quick calculations, and web search.
- **Progress bar** for file transfers, package operations and desktop progress notifications. Preview its colours, fill and edge effects from Settings.
- **DynaIS Settings** for themes, layouts, global shortcuts and backups. Choose from 40 languages, with mirrored layouts for Arabic, Persian, Hebrew and Urdu.
- **Monitor selection** follows the focused window when the compositor supplies focus information. You can also pin the island to the primary display.
- **Task Manager** uses Linux socket diagnostics for per-process TCP counters and falls back to `ss` when the kernel restricts access.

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

Run the installer as your desktop user. Alpine and Void use `doas` or `sudo` for system packages. Both application launchers use absolute paths, so the desktop menu works even when your session omits `~/.local/bin` from `PATH`.

For a manual build, install Rust and Cargo, a C++17 compiler, `pkg-config` and Qt 6 development packages for Core, Gui, DBus, Widgets, QML and Quick. Install Qt Wayland, the Wayland development tools and LayerShellQt for a layer-shell session. GLib/GIO enables native D-Bus progress tracking. X11, XCB and Xfixes development headers are optional. Run `bash ./scripts/install-files.sh` to build and install.

For a Wayland-only build, set `DYNAIS_NO_X11=1`. Cargo compiles QML with `qmlcachegen` and bakes `progress.frag` with `qsb` when available. The source QML and a prebuilt shader are available as fallbacks. Override the host tools with `QT_MOC`, `QT_RCC`, `QT_QMLCACHEGEN` and `QT_QSB` if needed.

## Usage

Open **DynaIS Settings** from your app menu to customize the overlay. Use `dynais-ctl open controls` to open the control center or `dynais-ctl search` to open app search.

### Command line

```bash
dynais-ctl ping
dynais-ctl version
dynais-ctl toggle
dynais-ctl open tasks             # controls, calendar, tasks, apps, notifications
dynais-ctl search firefox
dynais-ctl notify "Build" "Finished"
dynais-ctl show volume 40         # also brightness or battery
dynais-ctl progress-preview
dynais-ctl dnd-glow '#89b4fa' '#a6e3a1'
dynais-ctl backup                 # optional destination filename
dynais-ctl check-update
dynais-ctl install-update
dynais-ctl restart
```

### Configuration and backups

Settings writes to `$XDG_CONFIG_HOME/dynais` (normally `~/.config/dynais`). In `config.toml`, use `monitor_follow = "focused"` or `"primary"`. The default is `"focused"` with a primary-screen fallback. Set `visualizer_bars` to 4–32 for the compact multi-player animation and the Spectrum effect in expanded playback. Use quoted `"#RRGGBB"` colours. A `#` outside quotes starts a comment.

Version 2 backups include preferences, application shortcuts, custom themes and the Control Center layout. Settings previews an import before writing it. Review commands before approving them, including the option to clear an intentionally empty list. Older backups keep the current themes and layout when those sections are absent. Import preserves your local update policy and repository.

### Signed updates

`check-update` checks for a new version. `install-update` installs only an official release with a verified Ed25519 manifest for the local target. It requires a public key pinned at build time and a running daemon of the same version. It checks the new daemon after restart and rolls back on failure. For builds without a pinned key, upgrade through your trusted source or package manager. See [signed releases](docs/signed-releases.md) for the signing and verification steps.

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

DynaIS installs the GNOME Shell bridge on first launch in GNOME. Its metadata lists Shell 45–51. The bridge handles desktop typing, OSD, focus and fullscreen changes. Log out and back in if GNOME hasn't loaded it, then check its status with `gnome-extensions info dynais-bridge@dynais.dev`. Enable it in Extensions or run `gnome-extensions enable dynais-bridge@dynais.dev`. DynaIS respects your disabled extensions.

### Media or quick settings don't work

Start playback in an MPRIS-compatible player. For Wi-Fi and Bluetooth, check that NetworkManager and BlueZ are running. The Control Center reads NetworkManager, UPower and power profiles over D-Bus and uses available command-line or kernel interfaces as fallbacks. For volume, check that `wpctl status` or `pactl info` can connect to your audio service.

If the issue persists, include your DynaIS version (`dynais-ctl version`), Linux distribution, desktop environment, session type (Wayland or X11), and relevant errors. [Open a GitHub issue](https://github.com/xopess/dynais/issues).

## Uninstall

Run `./uninstall.sh` from the repository root.

## License

[MIT](LICENSE)
