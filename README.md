# DynaIS — Dynamic Island and Control Center for Linux

DynaIS is an open-source Dynamic Island for Wayland and X11 desktops. The floating overlay puts media controls, notifications, app search, and quick settings at the top of your screen. It's built with Rust and Qt 6.

[Install DynaIS](#installation) · [Troubleshooting](#troubleshooting) · [Release notes](https://github.com/xopess/dynais/releases)

## Features

- **Media controls** for MPRIS-compatible players, with track switching and seeking.
- **Notification center** with notification actions and per-app mute and block rules.
- **Control center** with Wi-Fi, Bluetooth, volume, brightness, display settings, a calendar, and a live task manager.
- **App launcher** with a [slash command palette](#slash-commands), search for installed apps, quick calculations and web search.
- **Timer, Pomodoro and stopwatch** with optional hundredths, lap times and a completion sound. Click the Timer tile in Apps to start or pause. Right-click or hold it for presets, adjustments, laps and reset. Edit the Control Center layout to move or hide it.
- **Privacy indicators** for microphone (orange), camera (green) and screen sharing (red). Hover over the island or click the dots to see active apps and mute a microphone.
- **Device cards** for removable drives, headphones and game controllers. Open the drive in Files or request safe removal. Battery percentages appear when available.
- **Offline conversions** in search. Try `5 km to m`, `24 c to f`, `100 gb to mib`, `12 kg to lb`, `#60cdff to hsl`, `rgb(31, 47, 63) to hex`, `hsl(120, 100%, 50%) to rgb`, `tokyo time` or `utc`. Select a result to copy it.
- **Progress bar** for file transfers, package operations and desktop progress notifications. Preview its colours, fill and edge effects from Settings.
- **DynaIS Settings** for themes, layouts, global shortcuts and backups. Choose from 40 languages, with mirrored layouts for Arabic, Persian, Hebrew and Urdu.
- **Monitor selection** follows the focused window when the compositor supplies focus information. You can also pin the island to the primary display.
- **Task Manager** uses Linux socket diagnostics for per-process TCP counters and falls back to `ss` when the kernel restricts access.
- [Desktop tools](docs/tools.md) include app volume, focus presets, searchable notes, offline QR, screen capture, colour picking, battery health and an optional weather indicator.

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

For a manual build, install Rust and Cargo, a C++17 compiler, `pkg-config` and Qt 6 development packages for Core, Gui, DBus, Network, Concurrent, Widgets, QML and Quick. Install Qt Wayland, the Wayland development tools and LayerShellQt for a layer-shell session. GLib/GIO enables native D-Bus progress tracking. X11, XCB and Xfixes development headers are optional. Run `bash ./scripts/install-files.sh` to build and install.

For a Wayland-only build, set `DYNAIS_NO_X11=1`. Cargo compiles QML with `qmlcachegen` and bakes `progress.frag` with `qsb` when available. The source QML and a prebuilt shader are available as fallbacks. Override the host tools with `QT_MOC`, `QT_RCC`, `QT_QMLCACHEGEN` and `QT_QSB` if needed.

### Optional live activity integrations

For camera and screen indicators, build with the `libpipewire-0.3` development package visible to `pkg-config`. The daemon loads the client library at runtime. Set `DYNAIS_NO_PIPEWIRE=1` for a build without native graph support. The existing PulseAudio subscription can still detect microphone recordings when `pactl` supports JSON. Check the audio device menu for missing coverage. Indicators describe active links that the session allows DynaIS to see. Direct V4L2 capture, X11 screen grabs and restricted or unclassified portal streams may be invisible. DynaIS reads stream metadata only.

Drive actions use UDisks2 and normal desktop authorization. Filesystem unmounts never use force. Open uses the desktop file manager or portal. UPower and BlueZ supply accessory events. City time lookup uses local time zone data. The optional chime uses `libpulse-simple`. Only the hundredths and chime preferences are included in settings backups.

### Timers and laps

Start a countdown with `/timer 5m`, a focus session with `/pomo` or a stopwatch with `/stopwatch`. The timer menu shows the completed focus count next to ✓. A completed focus interval waits for you to start its break. The stopwatch keeps the last 100 laps. Use **Copy** to put the lap number, total and split in chronological order on the clipboard.

DynaIS saves state on changes under `$XDG_STATE_HOME/dynais/timers.json` (normally `~/.local/state/dynais/timers.json`). Running counters include suspended time and time away from DynaIS. Across reboots DynaIS uses the difference in wall-clock time, so a clock correction can affect the result. A paused counter stays paused. An expired countdown is handled once on startup.

Enable the completion sound and select **WAV …** to import a local file. Use 16-bit PCM, mono or stereo, 8–96 kHz, up to 10 seconds and 4 MiB. The file picker requires Qt Quick Dialogs. DynaIS keeps a private copy at `$XDG_CONFIG_HOME/dynais/timer-sound-v1.wav` (normally `~/.config/dynais/timer-sound-v1.wav`). **Reset** next to the file picker removes the copy. Do Not Disturb silences the chime.

### Calendar

Open the calendar with `dynais-ctl open calendar`. Pick a date and choose once, daily, weekly, monthly or yearly. Completion and deletion can apply to a single occurrence. Missing dates such as February 30 are skipped, following [RFC 5545](https://www.rfc-editor.org/rfc/rfc5545.html#section-3.3.10). Search by title, date or time and click a result to open that day. Timed reminders have a one-use **Snooze 10 min** action in notification history.

Import previews local iCalendar files up to 2 MiB and 1,000 events. Check the skipped count before confirming. Simple floating-time series, exceptions, count or end dates and display reminders are supported. Complex recurrence rules and recurring events tied to a time zone are skipped. Single zoned appointments are converted to local time. Export writes a new file and leaves existing files untouched. This interchange covers scheduling data, not the full calendar contents of another application.

### Notifications and processes

History groups the latest 30 notifications by app. Right-click or hold a notification to mute the app for one hour, silence it indefinitely or block it. A web address can be opened or copied. Inline reply requires a live app exporting a string-target [portal reply action](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Notification.html) and a matching desktop ID. Click **Reply** to send. DynaIS never saves the routing information in history.

Search tasks by app, command or PID. Right-click a row for a snapshot of its child processes or to reveal the executable in the file manager. The panel shows device-wide GPU load and VRAM when the [AMDGPU driver](https://docs.kernel.org/gpu/amdgpu/thermal.html) or [nvidia-smi](https://docs.nvidia.com/deploy/nvidia-smi/index.html) reports them. Sampling stops when the panel closes.

### Displays and saved Wi-Fi

In the display menu, supported KScreen outputs expose off, on and automatic VRR policies. Mutter requires matching fixed and variable modes. On an extended desktop, open **Profiles**, drag a screen to a neighboring edge and confirm within ten seconds. Named layouts remember positions, the primary display and KScreen VRR policies. Reuse a layout with the same active connectors and logical dimensions. Switch to extended mode before rearranging mirrored displays.

**Wi-Fi → Saved** shows NetworkManager profiles. Active profiles can show IP, DNS and negotiated link speed. Forgetting a profile requires confirmation and may disconnect it. On an active personal WPA network, confirm **Show password as QR** to request the saved key through [NetworkManager](https://networkmanager.dev/docs/api/latest/gdbus-org.freedesktop.NetworkManager.Settings.Connection.html). This requires libqrencode 4 and permission to access the profile. Anyone who can scan the code can use the credentials. Close the panel to hide it immediately. The code also clears on lock or after 30 seconds.

### Conversions and appearance

HEX, RGB and HSL conversions work offline. **Exchange rates** in Search & Keyboard starts off. Once enabled, type `10 USD to TRY` and select the ECB result. DynaIS downloads the same [daily reference table](https://www.ecb.europa.eu/stats/policy_and_exchange_rates/euro_reference_exchange_rates/html/index.en.html) for every pair. Your amount and search text stay local. The result includes the publication date. The table is cached in memory for an hour. Restoring a backup preserves the local network preference.

In Theme and Colors, **Auto theme** follows the system's light or dark appearance. Turn it off to restore your custom palette. **Game mode** in Dynamic Island reduces motion and suspends spectrum effects while a fullscreen window is active. Both options start off.

### File shelf, clipboard and connections

Drag local files, folders, plain text or PNG/JPEG data over the island, or open the shelf with `/shelf`. The shelf holds up to 64 entries in memory. Text drops are limited to 65,536 UTF-16 units. Text and image drops share an 8 MiB budget. Eligible PNG and JPEG files up to 8 MiB have thumbnails. Symlinks are excluded. The shelf checks readability, file type and identity again before export.

Drag individual entries, or use **Drag all** when the shelf contains only local files and folders. Use **↗** to reveal an item in the file manager and **×** to remove it from the shelf. Removing an entry or clearing the shelf leaves the original files in place.

To copy a local file, add the file and a destination folder to the shelf. Click **⧉** on the file and select the folder. Expand the progress card for **Pause**, **Resume**, **Cancel** and **…** (destination, byte count, speed and estimated time when available). The copy runs independently of the shelf. Cancel drops the temporary file. Final sync and publication cannot be interrupted. Existing files are preserved. Resolve the conflict, then select **Retry** within one minute. DynaIS copies file contents to a new private file and leaves metadata such as executable permissions behind. Up to four copies can run at once.

In **Control center → Apps**, right-click or hold **Clipboard**, **VPN** or **KDE Connect** to open the corresponding menu. Use edit mode to move or hide the tiles.

- Clipboard history is off by default. Enable it under **Settings → General**. When history is off, click the tile to open its menu. Once enabled, click to pause or resume capture. History normally holds up to 50 entries within an 8 MiB payload budget, including pins. Images are stored as PNG. The input and encoded image must each fit within 8 MiB, with at most 4,096 × 2,304 pixels in total and 8,192 along either side. If pins leave too little room, one extra slot keeps the latest copy until another one replaces it. This slot can add up to 8 MiB. A separate toggle saves a private, **unencrypted** file under `$XDG_DATA_HOME/dynais/clipboard` (default `~/.local/share/dynais/clipboard`). Clear removes pinned entries and the history file. Backups exclude content and cannot enable capture or storage. Offers marked as passwords or sensitive are skipped before fetching data. Unmarked secrets can still be recorded. Wayland capture requires compositor access to ext-data-control or wlr-data-control. X11 requires the optional `xcb-xfixes` build dependency. The menu copies the selected item to the clipboard. Direct paste is offered only for a verified, focused X11 window exporting an enabled GTK paste action.
- Open `/clip` to search history or filter by HTTP(S) URL, text or image. A swatch appears next to a `#RGB` or `#RRGGBB` value. Use the pencil to edit and copy text up to 32,768 UTF-16 units. The original entry stays intact.
- Select a NetworkManager VPN or WireGuard profile by its name in the menu. A short click toggles the selected profile. Tailscale uses the local system daemon socket. Open or refresh the menu to read its state. Changes require operator access. The current selection lasts until daemon or provider restart.
- Paired KDE Connect and GSConnect devices appear automatically. Click the tile for the selected device's status. Ring is available only when the device is online and exposes that action. Incoming call and SMS coverage depends on the provider's telephony and notification plugins. DynaIS does not fetch conversations or address books.

### Distribution updates

With the optional island password prompt enabled (`island_sudo_prompt = true`), confirm `/update` to start a managed update. The expanded progress card offers pause and cancel during the separate download step on [pacman](https://man.archlinux.org/man/pacman.8.en), [apt-get](https://manpages.debian.org/trixie/apt/apt-get.8.en.html), [DNF](https://dnf.readthedocs.io/en/latest/command_ref.html), [DNF5](https://dnf5.readthedocs.io/en/latest/commands/upgrade.8.html) and [Zypper](https://manpages.opensuse.org/Tumbleweed/zypper/zypper.8.en.html). Use **…** to see available progress details.

Pausing interrupts the download-only process using [sudo signal handling](https://man7.org/linux/man-pages/man8/sudo.8.html). Resume starts that step again with the package manager's cache. Some packages may download again. A five-minute pause cancels the update. On Arch, a cancelled download may leave refreshed repository databases. Complete a full system upgrade before installing other packages.

Installation, package hooks, Flatpak and externally started operations such as terminal updates are view-only. DynaIS leaves lock handling to the package manager. After a successful managed system change, a restart option appears for one minute. Select restart and confirm within 12 seconds to reboot. Dismiss or let the prompt expire to keep working.

## Usage

Open **DynaIS Settings** from your app menu to customize the overlay. Use `dynais-ctl open controls` to open the control center or `dynais-ctl search` to open app search.

### Slash commands

Type `/` in island search or the Control Center. Use ↑ and ↓ to browse, Tab to complete a name and Enter to run a complete command. Selecting a partial match fills the input. Escape cancels. A query supplied by another application or by `dynais-ctl search TEXT` cannot invoke a slash command. Absolute paths such as `/usr/bin/echo` still use regular search.

| Commands | Result |
| --- | --- |
| `/timer 30s`, `/countdown 5m`, `/pomo`, `/stopwatch` | Replace the countdown, or start or resume Pomodoro and stopwatch counters. Bare durations are minutes. The maximum is 24 hours. |
| `/wifi [on\|off]`, `/bt [on\|off]` | Set the radio state. Omit the argument to toggle it. |
| `/dnd [15m]`, `/caffeine [1h]` | Toggle the mode or enable it for a whole number of minutes. |
| `/mute`, `/vol 50`, `/bri 75` | Toggle mute or set volume or brightness from 0 to 100. |
| `/settings`, `/shelf`, `/clip` | Open settings, the file shelf or clipboard history. |
| `/lock`, `/suspend`, `/logout`, `/reboot`, `/shutdown` | Use the current session's power controls. |
| `/kill NAME` | Request termination with SIGTERM only for a single matching executable owned by the current user. Multiple matches, patterns and unavailable pidfds are rejected. |
| `/update` | Confirm a distribution update using the configured terminal or island password prompt. |

**Settings → Search & Keyboard → Custom / commands** lets you add, edit or remove up to 24 commands. Names start with a lower-case ASCII letter and allow letters, digits, underscores and hyphens up to 32 characters. Use a short symbol as the icon. The saved command or script path runs through `/bin/sh -c` as your user. Search text is never appended to the command. Avoid embedding secrets. Both `config.toml` and exported v2 backups contain the command text.

Confirmation is on by default for shutdown, reboot, logout and process termination. Each custom command has its own confirmation switch. During restore, review each command before selecting it. Selecting commands replaces the local list and enables confirmation for each imported command. Leaving everything unchecked preserves the local list. The power confirmation preference stays local. Open the [desktop tools](docs/tools.md) from the header, or enter `/note Buy milk`, `/shot`, `/picker`, `/qr` in the palette.

### Command line

```bash
dynais-ctl ping
dynais-ctl version
dynais-ctl toggle
dynais-ctl open tasks             # controls, calendar, tasks, apps, notifications, widgets
dynais-ctl search firefox
dynais-ctl notify "Build" "Finished"
dynais-ctl show volume 40         # also brightness or battery
dynais-ctl progress-preview
dynais-ctl watch -- cargo build --release
dynais-ctl dnd-glow '#89b4fa' '#a6e3a1'
dynais-ctl backup                 # optional destination filename
dynais-ctl check-update
dynais-ctl install-update
dynais-ctl restart
```

### Local activities and widgets

Show a short-lived card on the island from a local script. The daemon must be running.

```sh
job=$(dynais-ctl activity create --title "Building" --progress 0 --ttl 300)
dynais-ctl activity update "$job" --progress 65
dynais-ctl activity finish "$job" --title "Build complete" --progress 100
```

Open **Settings → Widgets** and paste a public GitHub repository URL or `owner/repo`. Select **Preview** or press Enter. DynaIS resolves the default branch and computes the digest locally. Check the publisher, version, source, refresh interval and fields before approving the displayed widget. While a widget is enabled, open **Widgets** beside the page buttons at the bottom of Control Center or run `dynais-ctl open widgets`. DynaIS renders plain data in built-in cards. It never runs code from widget repositories.

See [Local activities and widgets](docs/widgets.md) for the CLI, [sample manifest](examples/widget.json), feed format, network limits and token storage.

### Command tracking

Run `dynais-ctl watch -- program arg ...` in a terminal to see elapsed time on the island. The summary shows the exit code or signal and the total duration. The command inherits the terminal, working directory, environment and standard streams. DynaIS receives only the executable name, result and elapsed time. Choose a non-sensitive executable name. A disconnected daemon does not stop the command. Up to 12 commands can be displayed concurrently.

### Island appearance and input

- The clock stays compact on hover. A foreground media player can still expand on hover. In Weather, use **Show on Dynamic Island** to hide or restore the temperature beside the clock. Microphone, camera and screen sharing indicators appear inside the island. Hover to see the apps using them.
- **Settings → Themes and Colors** changes the settings window and island style together. Enable **Liquid glass** for translucent surfaces with optical highlights. Desktop blur depends on compositor support. Reduce motion disables pointer highlights.
- **Settings → Search and Keyboard** lets you turn off typing to search on hover independently of desktop typing. Escape releases focus until you move away and return. Fullscreen clients keep keyboard focus.
- **Settings → Dynamic Island** controls the fullscreen reveal delay when fullscreen hiding is enabled. The default is 500 ms. Set it from 0 to 3000 ms in steps of 50 ms.
- **Settings → Theme and Colors** includes DynaIS, HyperOS 4, One UI, Windows 11 and Windows 10 inspired styles. Choose a preset or edit the background, accent, text color and opacity in any style. Each style remembers its palette and Control Center layout. Customize the tab order, tiles, sections, sizes, visibility and labels independently. The app shortcut list is shared, with per-style ordering and visibility. Reset in the editor restores only the current layout. Existing layouts and v2 backups migrate automatically. The original palette of each additional style is available under its name in the preset menu. Control Center keeps the active style while editing. On small screens, scroll the tiles between the editor and navigation bar.

### Playback and privacy

**Settings → Media → Spectrum** previews bars, symmetric bars, dots and a wave without opening an audio stream. The band count (4–32), height (25–100%), thickness (15–95%) and sensitivity (30–200%) apply to the compact player and to the Spectrum background effect.

The compact player bars and the expanded Spectrum effect share one PipeWire monitor of the system output mix. Other audible applications also contribute to the display. No audio is saved. Pausing playback, hiding the view or reducing motion releases the monitor. The animation can run without PipeWire using the existing visual effect.

Synced lyrics are off by default. Enable them in **Settings → Media** to send title, artist, duration and album (when present) to LRCLIB over HTTPS for matching. Without an album, DynaIS searches by title and artist and checks the duration locally. The expanded card displays a single plain-text line. A missing match leaves the original layout intact. The memory cache holds up to 100 songs and 4 MiB for up to seven days. Turning the feature off clears it. Backups preserve the local decision about network access.

### Configuration and backups

Settings writes to `$XDG_CONFIG_HOME/dynais` (normally `~/.config/dynais`). In `config.toml`, use `monitor_follow = "focused"` or `"primary"`. The default is `"focused"` with a primary-screen fallback. Set `visualizer_bars` to 4–32 for the compact multi-player animation and the Spectrum effect in expanded playback. Use quoted `"#RRGGBB"` colours. A `#` outside quotes starts a comment.

Version 2 backups include preferences, application shortcuts, custom themes and the Control Center layout. Settings previews an import before writing it. Review commands before approving them, including the option to clear an intentionally empty list. Older backups keep the current themes and layout when those sections are absent. Import preserves your local update policy and repository. Widget installations, network permissions and tokens stay outside the backup.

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

On KDE Plasma, the user service waits for the Plasma workspace before checking the display environment. If the journal reports an unmet display condition, check `systemctl --user show-environment | grep -E '^(WAYLAND_DISPLAY|DISPLAY)='` from the graphical session. Once the session has supplied a display, run `systemctl --user start dynais.service`.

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
