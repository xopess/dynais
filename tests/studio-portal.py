"""Local fixture, only on the private test bus."""
from pathlib import Path
import os
import dbus
import dbus.service
import dbus.mainloop.glib
from gi.repository import GLib

home = Path.home()
assert os.environ["XDG_RUNTIME_DIR"] == str(home)
dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
path = "/org/freedesktop/portal/desktop"
api = "org.freedesktop.portal."
owner = dbus.service.BusName(api+"Desktop", bus, do_not_queue=True)


def sid(sender):
    return sender[1:].replace(".", "_")


class Portal(dbus.service.Object):
    def answer(self, sender, opts, fields):
        dest = f"{path}/request/{sid(sender)}/{opts['handle_token']}"

        def emit():
            msg = dbus.lowlevel.SignalMessage(dest, api+"Request", "Response")
            msg.set_destination(sender)
            msg.append(0, fields, signature="ua{sv}")
            bus.send_message(msg)
            return False

        GLib.timeout_add(40, emit)
        return dbus.ObjectPath(dest)

    @dbus.service.method(api+"Screenshot", "sa{sv}", "o", sender_keyword="caller")
    def Screenshot(self, parent, opts, caller):
        return self.answer(caller, opts, {"uri": (home/"input.png").as_uri()})

    @dbus.service.method(api+"Screenshot", "sa{sv}", "o", sender_keyword="caller")
    def PickColor(self, parent, opts, caller):
        return self.answer(caller, opts, {"color": dbus.Struct((0., .5, 1.), signature="ddd")})

    @dbus.service.method(api+"ScreenCast", "a{sv}", "o", sender_keyword="caller")
    def CreateSession(self, opts, caller):
        self.handle = f"{path}/session/{sid(caller)}/{opts['session_handle_token']}"
        return self.answer(caller, opts, {"session_handle": self.handle})

    @dbus.service.method(api+"ScreenCast", "oa{sv}", "o", sender_keyword="caller")
    def SelectSources(self, session, opts, caller):
        assert session == self.handle and opts["types"] in (1, 2)
        return self.answer(caller, opts, {})

    @dbus.service.method(api+"ScreenCast", "osa{sv}", "o", sender_keyword="caller")
    def Start(self, session, parent, opts, caller):
        assert session == self.handle
        return self.answer(caller, opts, {"streams": dbus.Array([(17, {})], signature="(ua{sv})")})

    @dbus.service.method(api+"ScreenCast", "oa{sv}", "h")
    def OpenPipeWireRemote(self, session, opts):
        assert session == self.handle
        with (home/"input.png").open("rb") as f:
            return dbus.types.UnixFd(f.fileno())


instance = Portal(bus, path)
(home/"mock-ready").touch()
GLib.MainLoop().run()
