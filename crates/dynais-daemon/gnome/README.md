# DynaIS GNOME Shell bridge

The daemon embeds the two files in `dynais-bridge@dynais.dev/` at build time.
On GNOME it refreshes changed files in the user's GNOME Shell extensions
directory. It leaves the enabled and disabled extension lists to GNOME Shell.

After first installation, sign out and back in if GNOME Shell has yet to
discover the extension. Enable it in Extensions or run

```sh
gnome-extensions enable dynais-bridge@dynais.dev
gnome-extensions info dynais-bridge@dynais.dev
```

A running Shell can keep an earlier JavaScript module in memory until the next
login. Disable the bridge at any time with
`gnome-extensions disable dynais-bridge@dynais.dev`.

For a manual check, open and close a fullscreen window, enter and leave the
top-center peek region, then disable the extension while that window is open.
Verify desktop typing, Super shortcuts, and the native volume OSD with DynaIS
stopped. Start DynaIS again and check that the bridge stays disabled.
