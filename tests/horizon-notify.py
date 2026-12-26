"""Private test bus only. Simulates one portal request and its desktop notification."""
import os
from pathlib import Path
import dbus
import dbus.service
import dbus.mainloop.glib
from gi.repository import GLib

root = Path(os.environ["DESK_TEST_DIR"])
assert root == Path.home() and os.environ["DBUS_SYSTEM_BUS_ADDRESS"] == os.environ["DBUS_SESSION_BUS_ADDRESS"]
dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
app = "org.example.Horizon"
name = dbus.service.BusName(app, bus, do_not_queue=True)
portal = dbus.service.BusName("org.freedesktop.portal.Desktop", bus, do_not_queue=True)

class App(dbus.service.Object):
    @dbus.service.method("org.freedesktop.Application", in_signature="sava{sv}",out_signature="")
    def ActivateAction(self, action, arguments, context):
        if action == "reply" and list(arguments) == ["chat-1", "okay"]:
            (root / "delivered").touch()

def post():
    if not (root / "post").exists():
        return True
    body = "https://example.org/a"
    data = dbus.Dictionary({"title":"Demo","body":body,"category":"im.received",
        "buttons":dbus.Array([dbus.Dictionary({"label":"Write","action":"app.reply",
        "target":"chat-1","purpose":"im.reply-with-text"}, signature="sv")], signature="a{sv}")},signature="sv")
    bus.call_async("org.freedesktop.portal.Desktop","/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Notification","AddNotification","sa{sv}",("demo",data),None,None)
    bus.call_async("org.freedesktop.Notifications","/org/freedesktop/Notifications",
        "org.freedesktop.Notifications","Notify","susssasa{sv}i",("Demo",0,"","Demo",body,[],{"desktop-entry":app},5000),None,None)
    return False

nm = "org.freedesktop.NetworkManager"
nm_service = dbus.service.BusName(nm, bus, do_not_queue=True)
base = "/org/freedesktop/NetworkManager"
uid = "9d1e7234-c0bc-41a3-b760-8d7ebdc0036d"
profile = dbus.ObjectPath(base+"/Settings/1")
current = dbus.ObjectPath(base+"/ActiveConnection/1")
device = dbus.ObjectPath(base+"/Devices/1")
ip = dbus.ObjectPath(base+"/IP4Config/1")

class Network(dbus.service.Object):
    @dbus.service.method("org.freedesktop.DBus.Properties",in_signature="s",out_signature="a{sv}")
    def GetAll(self, iface):
        return {nm:{"ActiveConnections":dbus.Array([current],signature="o")},
            nm+".Connection.Active":{"Type":"802-11-wireless","Uuid":uid,"State":dbus.UInt32(2),
                "Connection":profile,"Devices":dbus.Array([device],signature="o"),"IP4Config":ip},
            nm+".IP4Config":{"AddressData": dbus.Array([{"address":"192.0.2.17"}],signature="a{sv}"),
                "NameserverData": dbus.Array([{"address":"192.0.2.53"}],signature="a{sv}")},
            nm+".Device.Wireless":{"Bitrate":dbus.UInt32(54000)}}.get(iface,{})

    @dbus.service.method(nm+".Settings", in_signature="",out_signature="ao")
    def ListConnections(self):
        return [] if (root/"deleted").exists() else [profile]

    @dbus.service.method(nm+".Settings.Connection", in_signature="",out_signature="a{sa{sv}}")
    def GetSettings(self):
        return {"connection":{"id":"Horizon","type":"802-11-wireless","uuid":uid},
            "802-11-wireless":{"ssid":dbus.ByteArray(b"Lab;Demo")},
            "802-11-wireless-security":{"key-mgmt":"wpa-psk"}}

    @dbus.service.method(nm+".Settings.Connection", in_signature="s",out_signature="a{sa{sv}}")
    def GetSecrets(self, section):
        (root/"requested").touch()
        return {section:{"psk":"test-fixture-only"}}

    @dbus.service.method(nm+".Settings.Connection", in_signature="",out_signature="")
    def Delete(self):
        (root/"deleted").touch()

objects = [Network(bus, path) for path in (base,base+"/Settings",current,device,ip,profile)]
obj = App(bus, "/org/example/Horizon")
GLib.timeout_add(100, post)
GLib.MainLoop().run()
