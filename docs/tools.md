# Desktop tools

Open Control Center and select the four-square button beside Power. The back arrow returns to the tool list. The same menu is available in all five styles. These tools run in your desktop session.

## Notes and clipboard

- `/note` in the command palette opens a new note. Use `/note Buy milk` to save a first line immediately. The editor saves as you type. Search matches the whole note, including later lines. Select a note and press Remove twice to delete it.
- Up to 100 notes of 4,096 characters are kept in `quick-notes.json` in the DynaIS config directory. Each save atomically replaces a file with mode `0600`. The contents are plain text. Use a secret manager for passwords.
- `/qr` opens the offline QR panel. Press **Clipboard → QR** to encode text, a link or a Wi-Fi payload from the current clipboard. This requires libqrencode 4 and accepts up to 2,048 UTF-8 bytes. The code disappears after 30 seconds or when you leave. Anyone who can see the screen can scan it. For saved Wi-Fi credentials, select **Wi-Fi → Saved** and confirm sharing there.

## Capture and colour

Open `/shot`, choose a backend, scope, format and delay, then press Start. PNG saves a screenshot. WebM and GIF record video without audio. Use the red indicator and square stop button on the island to finish. GIF conversion may take time. The result panel copies the path to the saved file in your Pictures or Videos directory. Files use private permissions. Keep free space for the temporary recording and its final copy. Locking the session cancels a pending capture or recording.

| Backend | Requirements and selection |
| --- | --- |
| Portal | The desktop handles [Screenshot and PickColor](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Screenshot.html) and grants [ScreenCast](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.ScreenCast.html) access. Window capture and video require PipeWire and GStreamer with gst-launch-1.0, pipewiresrc, videoconvert, pngenc, videorate, videocrop, vp8enc and webmmux. For region video, grant access to the monitor, then drag over the preview. The compositor must allow reconnecting to the granted stream. |
| wlroots | Use grim for still images, slurp for region and pixel selection, and wf-recorder with libvpx for video. Per-window capture opens the desktop portal. |
| X11 | FFmpeg with x11grab and libvpx. Click a top-level window to select it on builds with XCB. Right-click cancels selection. |

All GIF exports require FFmpeg. For `/picker`, choose a backend and select a pixel. Click a HEX, RGB or HSL value to copy it. Escape or a right-click dismisses the DynaIS selection preview.

## Sound and focus

**App volume** groups playback streams by application. Click the level or release the slider to apply a change. The mixer uses pactl for PulseAudio or pipewire-pulse and supports native PipeWire via pw-dump and wpctl. The refresh button re-reads active streams on demand.

**Music and sleep** lists MPRIS players. Selecting a player pauses the current player before sending Play to the target. If Play fails, DynaIS attempts to resume the previous player. A sleep timer pauses the selected MPRIS instance after 15, 30, 60 or 90 minutes. Restarting the player or daemon ends that association.

**Sound effects** has separate switches for microphone mute, notification popups and timer completion. The first two start off. Do Not Disturb suppresses effects. The timer uses its existing sound or the WAV selected in the timer menu.

| Focus preset | Power | Brightness | Volume | Night light |
| --- | --- | ---: | ---: | --- |
| Game | Performance | 85% | 65% | Off |
| Meeting | Balanced | 70% | 50% | Off |
| Study | Balanced | 55% | 25% | Off |
| Night | Power saver | 20% | 10% | On |

Selecting a preset enables Do Not Disturb and sets output volume while preserving the current mute state. Reset restores the state captured before the first preset in this session. Power, brightness and night light depend on available desktop services and hardware. System settings may remain in effect after DynaIS exits.

## Battery and weather

Battery health is full capacity divided by design capacity. Remaining minutes use the driver's estimate or matching energy and power or charge and current readings. A dash means no estimate is available. If the current user can write `charge_control_end_threshold`, the button shows the current and proposed limits. It selects 80% or 100% without requesting administrator access.

Weather starts off. Search for a city or enter coordinates such as `41.01, 28.98`. Typing a city sends the query to Open-Meteo and may also query OpenStreetMap Nominatim. Selecting a location enables forecasts from the selected provider (Open-Meteo, Yr.no or wttr.in). Coordinates are rounded to two decimal places. The widget shows current conditions, the five-day outlook when available, and a shortcut to change providers. **Show in Dynamic Island** controls the weather beside the clock. Turning it off keeps the location, forecast and widget available. The preference is stored as `weather_in_island` in `tools.json` and defaults to true. Turning the weather service itself off removes the saved location and cached forecast.

The animated sky is loaded only while the weather panel is exposed. Software rendering and reduced motion use stills from the same shader. After editing `weather.frag`, run `bash scripts/bake-weather.sh` in a Qt 6 graphics session with `qsb` to refresh the bundled shader and its images.

See the [widget guide](widgets.md#inspect-and-approve-a-widget) for GitHub preview, installation and per-widget permissions.
