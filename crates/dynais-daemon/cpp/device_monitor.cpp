#include "device_monitor.h"
#include "live_desktop.h"
#include <QDBusArgument>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusMetaType>
#include <QDBusPendingCallWatcher>
#include <QDBusServiceWatcher>
#include <QDBusReply>
#include <QDir>
#include <QFile>
#include <QUrl>

namespace {
const QString ud = QStringLiteral("org.freedesktop.UDisks2");
const QString up = QStringLiteral("org.freedesktop.UPower");
const QString blue = QStringLiteral("org.bluez");
const QString udRoot = QStringLiteral("/org/freedesktop/UDisks2");
const QString upRoot = QStringLiteral("/org/freedesktop/UPower");
const QString manager = QStringLiteral("org.freedesktop.DBus.ObjectManager");
const QString props = QStringLiteral("org.freedesktop.DBus.Properties");
const QString drive = ud + ".Drive", block = ud + ".Block", fs = ud + ".Filesystem";
const QString dev = up + ".Device", bt = blue + ".Device1", battery = blue + ".Battery1";
QString pathOf(const QVariant &v) { return v.value<QDBusObjectPath>().path(); }
QString text(const QString &s) {
    QString out;
    for (auto c : s.left(128))
        if (c.isPrint() && c.category() != QChar::Other_Format)
            out += c;
    return out.simplified();
}
bool external(const QVariantMap &d) {
    return !d.isEmpty() && (d.value("ConnectionBus") == "usb" || d.value("Removable").toBool() ||
                            d.value("MediaRemovable").toBool());
}
QList<QByteArray> mounts(const QVariantMap &f) { return qdbus_cast<QList<QByteArray>>(f.value("MountPoints")); }
QString mountPath(QByteArray raw) {
    if (raw.endsWith('\0'))
        raw.chop(1);
    if (raw.contains('\0') || !raw.startsWith('/') || raw == "/" || raw.startsWith("//"))
        return {};
    const auto p = QFile::decodeName(raw);
    return QDir::cleanPath(p) == p && QFile::encodeName(p) == raw ? p : QString();
}
} // namespace

DeviceMonitor::DeviceMonitor(LiveDesktop *owner) : ui(owner) {
    qDBusRegisterMetaType<DeviceInterfaces>();
    qDBusRegisterMetaType<DeviceObjects>();
    qDBusRegisterMetaType<QList<QByteArray>>();
    auto bus = QDBusConnection::systemBus();
    auto *services = new QDBusServiceWatcher(this);
    services->setConnection(bus);
    services->setWatchMode(QDBusServiceWatcher::WatchForOwnerChange);
    connect(services, &QDBusServiceWatcher::serviceOwnerChanged, this, &DeviceMonitor::serviceChanged);
    for (const auto &name : {ud, blue, up}) {
        services->addWatchedService(name);
        bus.connect(name, {}, props, "PropertiesChanged", this,
                    SLOT(changed(QString, QVariantMap, QStringList)));
        if (name == up) {
            bus.connect(up, upRoot, up, "DeviceAdded", this, SLOT(powerAdded(QDBusObjectPath)));
            bus.connect(up, upRoot, up, "DeviceRemoved", this, SLOT(powerRemoved(QDBusObjectPath)));
        } else {
            bus.connect(name, {}, manager, "InterfacesAdded", this,
                        SLOT(added(QDBusObjectPath, DeviceInterfaces)));
            bus.connect(name, {}, manager, "InterfacesRemoved", this,
                        SLOT(removed(QDBusObjectPath, QStringList)));
        }
        request("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "GetNameOwner", {name},
                [this, name](const QDBusMessage &reply) {
                    if (!owners.contains(name) && reply.type() == QDBusMessage::ReplyMessage)
                        serviceChanged(name, {}, reply.arguments().value(0).toString());
                });
    }
}

void DeviceMonitor::request(const QString &service, const QString &path, const QString &iface,
                            const QString &method, const QVariantList &args, Callback callback) {
    auto msg = QDBusMessage::createMethodCall(service, path, iface, method);
    msg.setAutoStartService(false);
    msg.setArguments(args);
    auto *w = new QDBusPendingCallWatcher(QDBusConnection::systemBus().asyncCall(msg, 15000), this);
    connect(w, &QDBusPendingCallWatcher::finished, this, [w, callback = std::move(callback)] {
        w->deleteLater();
        callback(w->reply());
    });
}

void DeviceMonitor::serviceChanged(const QString &service, const QString &, const QString &owner) {
    owners[service] = owner;
    if (service == ud) {
        ++operation;
        disks.clear();
        knownDrives.clear();
        busy.clear();
        if (current.startsWith(udRoot))
            dismiss(current);
    } else if (service == blue) {
        bluetooth.clear();
        if (current.startsWith("/org/bluez/"))
            dismiss(current);
    } else {
        power.clear();
        pendingPower.clear();
        if (current.startsWith(upRoot))
            dismiss(current);
    }
    if (!owner.isEmpty() && service != up)
        inventory(service, false);
}

void DeviceMonitor::inventory(const QString &service, bool announce) {
    const auto owner = owners.value(service);
    const auto gen = ++generations[service];
    request(owner, service == ud ? udRoot : "/", manager, "GetManagedObjects", {},
            [this, service, owner, gen, announce](const QDBusMessage &msg) {
                if (owners.value(service) != owner || generations.value(service) != gen)
                    return;
                QDBusReply<DeviceObjects> reply(msg);
                if (!reply.isValid())
                    return;
                if (service == blue) {
                    bluetooth = reply.value();
                    return;
                }
                disks = reply.value();
                for (auto it = disks.cbegin(); it != disks.cend(); ++it)
                    if (it->contains(drive))
                        inspect(it.key().path(), announce);
            });
}

void DeviceMonitor::dismiss(const QString &path) {
    if (current == path) {
        current.clear();
        ui->setCard({});
    }
}

void DeviceMonitor::show(const QString &path, QVariantMap card) {
    if (!busy.isEmpty())
        return;
    const auto previous = ui->device();
    const bool sameAccessory = !card.contains("disk") && !card.value("title").toString().isEmpty() &&
                               card.value("title") == previous.value("title") &&
                               card.value("icon") == previous.value("icon");
    if (sameAccessory && card.value("percent", -1).toInt() < 0)
        card["percent"] = previous.value("percent", -1);
    if (!sameAccessory && (current != path || previous.isEmpty()))
        ++serial;
    current = path;
    card["id"] = QString::number(serial);
    ui->setCard(card);
}

void DeviceMonitor::inspect(const QString &path, bool announce) {
    if (path.startsWith(udRoot + "/drives/")) {
        const auto d = disks.value(QDBusObjectPath(path)).value(drive);
        if (!external(d))
            return;
        for (auto it = disks.cbegin(); it != disks.cend(); ++it) {
            auto b = it->value(block);
            if (pathOf(b.value("Drive")) != path || !it->contains(fs) || b.value("HintIgnore").toBool() ||
                b.value("HintSystem").toBool())
                continue;
            const bool fresh = !knownDrives.contains(path);
            knownDrives.insert(path);
            if (fresh && announce) {
                auto title = text(b.value("IdLabel").toString());
                if (title.isEmpty())
                    title = text(d.value("Model").toString());
                show(path, {{"icon", "transfer"},
                            {"title", title},
                            {"disk", true},
                            {"canEject", d.value("Ejectable").toBool() || d.value("CanPowerOff").toBool()}});
            }
            return;
        }
        return;
    }
    auto node = bluetooth.value(QDBusObjectPath(path));
    auto device = node.value(bt);
    if (!device.value("Connected").toBool()) {
        dismiss(path);
        return;
    }
    auto icon = device.value("Icon").toString();
    if (icon.contains("gamepad") || icon.contains("gaming") || icon.contains("joystick"))
        icon = "bt-gamepad";
    else if (icon.contains("headset") || icon.contains("headphones"))
        icon = "bt-headphones";
    else
        return;
    if (announce || (current == path && !ui->device().isEmpty()))
        show(path, {{"icon", icon},
                    {"title", text(device.value("Alias").toString())},
                    {"percent", node.value(battery).value("Percentage", -1).toInt()}});
}

void DeviceMonitor::added(const QDBusObjectPath &key, const DeviceInterfaces &interfaces) {
    const auto path = key.path();
    const bool disk = path.startsWith(udRoot + "/");
    if (message().service() != owners.value(disk ? ud : blue))
        return;
    auto &obj = (disk ? disks : bluetooth)[key];
    obj.insert(interfaces);
    if (disk) {
        const auto target = obj.contains(drive) ? path : pathOf(obj.value(block).value("Drive"));
        if (!target.isEmpty())
            inspect(target, true);
    } else
        inspect(path, interfaces.contains(bt));
}

void DeviceMonitor::removed(const QDBusObjectPath &key, const QStringList &interfaces) {
    const auto path = key.path();
    const bool disk = path.startsWith(udRoot + "/");
    if (message().service() != owners.value(disk ? ud : blue))
        return;
    auto &objects = disk ? disks : bluetooth;
    auto it = objects.find(key);
    if (it != objects.end()) {
        const auto target = pathOf(it->value(block).value("Drive"));
        if (disk && !target.isEmpty() && (interfaces.contains(fs) || interfaces.contains(block))) {
            knownDrives.remove(target);
            if (busy == target) {
                ++operation;
                busy.clear();
            }
            dismiss(target);
        }
        for (const auto &iface : interfaces)
            it->remove(iface);
        if (it->isEmpty())
            objects.erase(it);
    }
    if (interfaces.contains(drive) || interfaces.contains(bt)) {
        knownDrives.remove(path);
        if (busy == path) {
            ++operation;
            busy.clear();
        }
        dismiss(path);
    }
}

void DeviceMonitor::powerAdded(const QDBusObjectPath &key) {
    if (message().service() == owners.value(up))
        readPower(key.path(), true);
}
void DeviceMonitor::powerRemoved(const QDBusObjectPath &key) {
    if (message().service() != owners.value(up))
        return;
    power.remove(key.path());
    pendingPower.remove(key.path());
    generations.remove(key.path());
    dismiss(key.path());
}
void DeviceMonitor::readPower(const QString &path, bool announce) {
    if (!path.startsWith(upRoot + "/devices/"))
        return;
    const auto owner = owners.value(up);
    if (announce)
        pendingPower.insert(path);
    const auto gen = generations[path] = ++powerGeneration;
    request(owner, path, props, "GetAll", {dev}, [this, path, owner, gen](const QDBusMessage &reply) {
        if (owners.value(up) != owner || generations.value(path) != gen)
            return;
        QDBusReply<QVariantMap> result(reply);
        if (!result.isValid())
            return;
        const auto data = result.value();
        const int type = data.value("Type").toInt();
        if (type != 12 && type != 17 && type != 19)
            return;
        const bool connected = data.value("IsPresent", true).toBool();
        const bool fresh = pendingPower.remove(path) ||
                           (power.contains(path) && !power.value(path).value("IsPresent").toBool());
        power[path] = data;
        if (!connected) {
            dismiss(path);
            return;
        }
        const auto name = text(data.value("Model").toString());
        if (!fresh && (current != path || ui->device().isEmpty()))
            return;
        auto value = data.value("Percentage", -1).toDouble();
        if (!(value >= 0 && value <= 100))
            value = -1;
        show(path, {{"icon", type == 12 ? "bt-gamepad" : "bt-headphones"},
                    {"title", name},
                    {"percent", qRound(value)}});
    });
}

void DeviceMonitor::changed(const QString &iface, const QVariantMap &fields, const QStringList &invalidated) {
    const auto msg = message();
    const auto path = msg.path();
    const auto key = QDBusObjectPath(path);
    if (iface == dev && msg.service() == owners.value(up)) {
        if (fields.contains("IsPresent") || invalidated.contains("IsPresent") ||
            (current == path && !ui->device().isEmpty()))
            readPower(path, fields.value("IsPresent").toBool());
        return;
    }
    const bool disk = iface == fs || iface == block || iface == drive;
    if ((!disk && iface != bt && iface != battery) || msg.service() != owners.value(disk ? ud : blue))
        return;
    auto &objects = disk ? disks : bluetooth;
    auto node = objects.find(key);
    if (node == objects.end()) return;
    auto &obj = node.value();
    auto entry = obj.find(iface);
    if (entry == obj.end()) return;
    auto &data = entry.value();
    const bool wasConnected = data.value("Connected").toBool();
    data.insert(fields);
    for (const auto &k : invalidated)
        data.remove(k);
    if (!disk)
        inspect(path, iface == bt && !wasConnected && data.value("Connected").toBool());
    else {
        const auto target = iface == drive ? path : pathOf(obj.value(block).value("Drive"));
        if (!target.isEmpty())
            inspect(target, true);
    }
}

// Re-read the trusted service's inventory before acting. Never accept object
// paths, mount names or commands from QML.
void DeviceMonitor::action(const QString &action, const QVariantMap &card) {
    if (!busy.isEmpty() || !card.value("disk").toBool() || (action != "open" && action != "eject") ||
        !knownDrives.contains(current))
        return;
    const auto owner = owners.value(ud);
    if (owner.isEmpty() || current.isEmpty() || card.value("id") != ui->device().value("id")) return;
    const auto path = current;
    busy = path;
    auto pending = card;
    pending["busy"] = true;
    ui->setCard(pending);
    const auto epoch = ++operation;
    request(owner, udRoot, manager, "GetManagedObjects", {},
            [this, owner, path, action, epoch](const QDBusMessage &msg) {
                if (epoch != operation || owner != owners.value(ud) || busy != path)
                    return;
                QDBusReply<DeviceObjects> reply(msg);
                if (!reply.isValid()) {
                    result(path, false);
                    return;
                }
                const auto objects = reply.value();
                const auto d = objects.value(QDBusObjectPath(path)).value(drive);
                if (!external(d)) {
                    result(path, false);
                    return;
                }
                const auto group = d.value("SiblingId").toString();
                QString first, mounted;
                toUnmount.clear();
                for (auto it = objects.cbegin(); it != objects.cend(); ++it) {
                    if (action == "eject" && !group.isEmpty() && it.key().path() != path &&
                        it->value(drive).value("SiblingId").toString() == group) {
                        result(path, false);
                        return;
                    }
                    const auto b = it->value(block);
                    if (pathOf(b.value("Drive")) != path)
                        continue;
                    if (b.value("HintSystem").toBool() || b.value("HintIgnore").toBool() ||
                        it->contains(ud + ".Encrypted")) {
                        if (action == "eject") {
                            result(path, false);
                            return;
                        }
                        continue;
                    }
                    if (!it->contains(fs))
                        continue;
                    const auto filesystem = it->value(fs);
                    if (!filesystem.contains("MountPoints")) {
                        result(path, false);
                        return;
                    }
                    if (first.isEmpty())
                        first = it.key().path();
                    const auto paths = mounts(filesystem);
                    for (auto bytes : paths) {
                        auto mount = mountPath(bytes);
                        if (mount.isEmpty() || mount == "/home" || mount == "/boot" || mount == "/usr" ||
                            mount == "/var" || mount == "/boot/efi") {
                            result(path, false);
                            return;
                        }
                        if (mounted.isEmpty())
                            mounted = mount;
                    }
                    if (!paths.isEmpty())
                        toUnmount.append(it.key().path());
                }
                if (first.isEmpty()) {
                    result(path, false);
                    return;
                }
                if (action == "eject") {
                    method = d.value("Ejectable").toBool()     ? "Eject"
                             : d.value("CanPowerOff").toBool() ? "PowerOff"
                                                               : "";
                    if (method.isEmpty()) {
                        result(path, false);
                        return;
                    }
                    nextUnmount(path);
                    return;
                }
                auto open = [this, path, epoch](const QString &mount) {
                    if (epoch != operation || busy != path)
                        return;
                    if (mount.isEmpty()) {
                        result(path, false);
                        return;
                    }
                    const auto uri = QUrl::fromLocalFile(mount).toString(QUrl::FullyEncoded);
                    auto call = QDBusMessage::createMethodCall("org.freedesktop.FileManager1",
                                                               "/org/freedesktop/FileManager1",
                                                               "org.freedesktop.FileManager1", "ShowFolders");
                    call << QStringList{uri} << QString();
                    auto *w =
                        new QDBusPendingCallWatcher(QDBusConnection::sessionBus().asyncCall(call, 5000), this);
                    connect(w, &QDBusPendingCallWatcher::finished, this, [this, w, path, epoch, uri] {
                        w->deleteLater();
                        if (busy != path || epoch != operation)
                            return;
                        if (w->isError()) {
                            auto portal = QDBusMessage::createMethodCall(
                                "org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop",
                                "org.freedesktop.portal.OpenURI", "OpenURI");
                            portal << QString() << uri << QVariantMap();
                            auto *pw = new QDBusPendingCallWatcher(
                                QDBusConnection::sessionBus().asyncCall(portal, 5000), this);
                            connect(pw, &QDBusPendingCallWatcher::finished, this, [this, pw, path, epoch] {
                                pw->deleteLater();
                                if (epoch != operation || busy != path)
                                    return;
                                if (pw->isError())
                                    result(path, false);
                                else {
                                    busy.clear();
                                    dismiss(path);
                                }
                            });
                        } else {
                            busy.clear();
                            dismiss(path);
                        }
                    });
                };
                if (!mounted.isEmpty())
                    open(mounted);
                else
                    request(owner, first, fs, "Mount", {QVariantMap{}}, [open](const QDBusMessage &reply) {
                        QDBusReply<QString> mount(reply);
                        open(mount.isValid() ? mountPath(QFile::encodeName(mount.value())) : QString());
                    });
            });
}

void DeviceMonitor::nextUnmount(const QString &path) {
    const auto epoch = operation;
    const bool final = toUnmount.isEmpty();
    const auto object = final ? path : toUnmount.takeFirst();
    request(owners.value(ud), object, final ? drive : fs, final ? method : "Unmount", {QVariantMap{}},
            [this, path, epoch, final](const QDBusMessage &reply) {
                if (epoch != operation || busy != path)
                    return;
                if (reply.type() != QDBusMessage::ReplyMessage)
                    result(path, false);
                else if (final)
                    result(path, true);
                else
                    nextUnmount(path);
            });
}

void DeviceMonitor::result(const QString &path, bool success) {
    if (busy != path)
        return;
    busy.clear();
    show(path, {{"icon", "transfer"}, {"status", success ? "live_removed" : "live_error"}});
}
