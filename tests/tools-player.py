"""Two MPRIS owners, isolated from the user's actual music players."""
import os
import sys
from pathlib import Path
import dbus
import dbus.service
import dbus.mainloop.glib
from gi.repository import GLib

home = Path.home()
assert os.environ["XDG_RUNTIME_DIR"] == str(home)
dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
key = sys.argv[1]
owner = dbus.service.BusName("org.mpris.MediaPlayer2." + key, bus, do_not_queue=True)
api = "org.mpris.MediaPlayer2.Player"


class Player(dbus.service.Object):
    playing = key == "first"

    @dbus.service.method("org.freedesktop.DBus.Properties", "s", "a{sv}")
    def GetAll(self, iface):
        if iface != api:
            return {"Identity": key, "DesktopEntry": key}
        return {"PlaybackStatus": "Playing" if self.playing else "Paused",
                "Metadata": dbus.Dictionary({"xesam:title": key + " track",
                                              "mpris:length": dbus.Int64(60000000)}, signature="sv"),
                "Position": dbus.Int64(0), "Rate": 1.0}

    def log(self, action):
        with (home / "transfer").open("a") as f:
            print(key, action, file=f)

    @dbus.service.method(api, "", "")
    def Pause(self):
        self.playing = False
        self.log("Pause")

    @dbus.service.method(api, "", "")
    def Play(self):
        self.playing = True
        self.log("Play")


player = Player(bus, "/org/mpris/MediaPlayer2")
GLib.MainLoop().run()
