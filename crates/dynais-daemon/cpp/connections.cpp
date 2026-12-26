#include "productivity.h"
#include "tailscale.h"
#include "live_desktop.h"
#include "bridge_shim.h"
#include "device_monitor.h"
#include <QDBusConnection>
#include <QDBusArgument>
#include <QDBusReply>
#include <QDBusServiceWatcher>
#include <QDBusPendingCallWatcher>
#include <QDBusMetaType>
#include <QDeadlineTimer>
#include <QFutureWatcher>
#include <QtConcurrentRun>
#include <QHostAddress>
#include <QLibrary>
#include <QTimer>
#include <QUuid>

namespace {
const QString nm = "org.freedesktop.NetworkManager", root = "/org/freedesktop/NetworkManager";
const QString kde = "org.kde.kdeconnect", kroot = "/modules/kdeconnect";
const QString gs = "org.gnome.Shell.Extensions.GSConnect", groot = "/org/gnome/Shell/Extensions/GSConnect";
const QString properties = "org.freedesktop.DBus.Properties", actions = "org.gtk.Actions";
const QString manager = "org.freedesktop.DBus.ObjectManager";
using Paths = QList<QDBusObjectPath>;
QVariantMap findRow(const QVariantList &rows, const QString &key) {
    for (const auto &v : rows)
        if (v.toMap()["id"].toString() == key)
            return v.toMap();
    return {};
}

// Used exclusively on the worker pool. The entire snapshot shares a deadline.
// Address requests to the unique name, so restarts cannot redirect an action.
struct Client {
    QDBusConnection bus;
    QString owner;
    QDeadlineTimer end{4000};
    Client(QDBusConnection b, const QString &service) : bus(b) {
        auto msg = QDBusMessage::createMethodCall("org.freedesktop.DBus", "/org/freedesktop/DBus",
                                                  "org.freedesktop.DBus", "GetNameOwner");
        msg << service;
        QDBusReply<QString> reply = bus.call(msg, QDBus::Block, 800);
        if (reply.isValid())
            owner = reply.value();
    }
    QDBusMessage call(const QString &path, const QString &iface, const QString &method,
                      QVariantList args = {}) const {
        if (owner.isEmpty() || end.hasExpired())
            return {};
        auto msg = QDBusMessage::createMethodCall(owner, path, iface, method);
        msg.setAutoStartService(false);
        msg.setArguments(args);
        return bus.call(msg, QDBus::Block, int(end.remainingTime()));
    }
    template <class T>
    T get(const QString &path, const QString &iface, const QString &method, QVariantList args = {}) const {
        QDBusReply<T> r = call(path, iface, method, args);
        return r.isValid() ? r.value() : T{};
    }
    QVariantMap props(const QString &path, const QString &iface) const {
        return get<QVariantMap>(path, properties, "GetAll", {iface});
    }
};
QVariant object(const QString &path) { return QVariant::fromValue(QDBusObjectPath(path)); }
QString pathOf(const QVariant &v) { return v.value<QDBusObjectPath>().path(); }
QString address(const Client &client, const QVariantMap &active) {
    for (auto ver : {"4", "6"}) {
        auto iface = "IP" + QString(ver) + "Config";
        auto path = pathOf(active.value(iface));
        if (!path.startsWith(root + "/" + iface + "/"))
            continue;
        auto config = client.props(path, nm + "." + iface);
        auto addresses = qdbus_cast<QList<QVariantMap>>(config.value("AddressData"));
        for (const auto &item : addresses) {
            QHostAddress addr(item["address"].toString());
            if (!addr.isNull() && !addr.isLinkLocal())
                return addr.toString();
        }
    }
    return {};
}
} // namespace
QString encodeLocalQr(QByteArray payload) {
    if(payload.isEmpty() || payload.size()>2048) return {};
// libqrencode is optional. Only the module bitmap crosses the worker boundary.

    struct Code { int version, width; unsigned char *data; };
    QLibrary qr(QStringLiteral("qrencode"), 4);
    auto encode = reinterpret_cast<Code *(*)(int, const unsigned char *, int, int)>(qr.resolve("QRcode_encodeData"));
    auto release = reinterpret_cast<void (*)(Code *)>(qr.resolve("QRcode_free"));
    if (!encode || !release) return {};
    Code *code=encode(int(payload.size()),reinterpret_cast<const unsigned char *>(payload.constData()),0,1);
    payload.fill(0);
    if (!code) return {};
    QString bits;
    if(code->width>=21 && code->width<=177){
        bits.reserve(code->width*code->width);
        for(int i=0;i<code->width*code->width;++i) bits+=(code->data[i]&1)?u'1':u'0';
    }
    release(code);
    return bits;
}

namespace {
QString wirelessCode(QByteArray ssid, QByteArray key, bool hidden) {
    if(key.isEmpty() || key.size()>64 || ssid.isEmpty() || ssid.size()>32) return {};
    auto escape = [](QByteArray &out,const QByteArray &value){
        for (char ch:value) {
            if (ch=='\\' || ch=='"' || ch==':' || ch==';' || ch==',') out+='\\';
            out+=ch;
        }
    };
    QByteArray payload="WIFI:T:WPA;S:";
    escape(payload,ssid);
    payload+=";P:";
    escape(payload,key);
    payload+=hidden ? ";H:true;;" : ";;";
    key.fill(0);
    return encodeLocalQr(std::move(payload));
}

QString wifiDetails(const Client &client,const QVariantMap &active){
    QStringList dns;
    for(auto ver:{"4","6"}){
        auto iface="IP"+QString(ver)+"Config";
        auto path=pathOf(active.value(iface));
        if(!path.startsWith(root+"/"+iface+"/")) continue;
        auto config=client.props(path,nm+"."+iface);
        const auto servers=qdbus_cast<QList<QVariantMap>>(config["NameserverData"]);
        for(const auto &item:servers){
            QHostAddress addr(item["address"].toString());
            if(!addr.isNull()) dns<<addr.toString();
        }
        if (iface=="IP6Config" && servers.isEmpty()){
            const auto raw=qdbus_cast<QList<QByteArray>>(config["Nameservers"]);
            for(const auto &bytes:raw) if(bytes.size()==16)
                dns<<QHostAddress(reinterpret_cast<const quint8*>(bytes.constData())).toString();
        }
    }
    QStringList values;
    const auto ip=address(client,active);
    if(!ip.isEmpty()) values<<("IP "+ip);
    if(!dns.isEmpty()) values<<("DNS "+dns.mid(0,3).join(", "));
    for(const auto &device:qdbus_cast<Paths>(active.value("Devices"))){
        if(!device.path().startsWith(root+"/Devices/")) continue;
        auto rate=client.props(device.path(),nm+".Device.Wireless")["Bitrate"].toUInt();
        if(rate)values<<(QString::number(rate/1000.0,'g',5)+" Mb/s");
    }
    return values.join(" · ");
}
LinkState wifiSnapshot(QVariantMap target,QString action) {
    LinkState out;
    out.error=true;
    const QString type="802-11-wireless",security=type+"-security";
    const QString settings=root+"/Settings",iface=nm+".Settings.Connection";
    Client client(QDBusConnection::systemBus(),nm);
    if(client.owner.isEmpty())return out;
    QMap<QString,QVariantMap> active;
    for (const auto &path:qdbus_cast<Paths>(client.props(root,nm)["ActiveConnections"]).mid(0,128)){
        if(!path.path().startsWith(root+"/ActiveConnection/"))continue;
        const auto data=client.props(path.path(),nm+".Connection.Active");
        if(data["Type"]==type && data["State"].toUInt()==2) active[pathOf(data["Connection"])]=data;
    }
    const auto profiles=client.get<Paths>(settings,nm+".Settings","ListConnections");
    for (const auto &profile:profiles.mid(0,512)){
        const auto path=profile.path();
        if (!path.startsWith(settings+"/")||client.end.hasExpired()) break;
        if(!target.isEmpty() && target["path"]!=path) continue;
        auto data=client.get<DeviceInterfaces>(path,iface,"GetSettings");
        const auto fields=data.value("connection");
        const auto uuid=fields["uuid"].toString();
        const auto ssid=data.value(type)["ssid"].toByteArray();
        const auto mode=data.value(type)["mode"].toString();
        if(fields["type"]!=type || QUuid(uuid).isNull() || ssid.isEmpty() || ssid.size()>32 ||
           !ssid.isValidUtf8() || ssid.contains('\0') || (!mode.isEmpty() && mode!="infrastructure"))continue;
        const auto a=active.value(path);
        const auto key=data.value(security)["key-mgmt"].toString();
        const bool connected=!a.isEmpty() && a["Uuid"]==uuid;
        const bool share=connected && (key=="wpa-psk" || key=="sae");
        QVariantMap row{{"id",client.owner+"/"+uuid},{"path",path},{"name",fields["id"].toString().left(128)},
                        {"ssid",QString::fromUtf8(ssid)},{"connected",connected},{"share",share}};
        if(action=="list"){
            if(connected) {row["details"]=wifiDetails(client,a); out.rows.prepend(row);}
            else out.rows.append(row);
            continue;
        }
        if(row!=target)return out;
        if(action=="forget"){
            out.error=client.call(path,iface,"Delete").type()!=QDBusMessage::ReplyMessage;
        }else if(action=="share" && share){
            auto secrets=client.get<DeviceInterfaces>(path,iface,"GetSecrets",{security});
            out.exit=wirelessCode(ssid,secrets.value(security)["psk"].toString().toUtf8(),data.value(type)["hidden"].toBool());
            out.error=out.exit.isEmpty();
        }
        return out;
    }
    out.error=action!="list" || client.end.hasExpired();
    return out;
}

LinkState networkSnapshot(QVariantMap action) {
    LinkState out;
    Client client(QDBusConnection::systemBus(), nm);
    if (client.owner.isEmpty()) {
        out.error = !action.isEmpty();
        return out;
    }
    const auto settings = root + "/Settings";
    const auto profiles = client.get<Paths>(settings, nm + ".Settings", "ListConnections");
    auto activePaths = qdbus_cast<Paths>(client.props(root, nm)["ActiveConnections"]);
    QMap<QString, QVariantMap> active;
    for (const auto &item : activePaths.mid(0, 128)) {
        if (!item.path().startsWith(root + "/ActiveConnection/"))
            continue;
        auto a = client.props(item.path(), nm + ".Connection.Active");
        auto type = a["Type"].toString();
        if (type != "vpn" && type != "wireguard")
            continue;
        a["path"] = item.path();
        active.insert(a["Uuid"].toString(), a);
    }
    for (const auto &profile : profiles.mid(0, 512)) {
        if (!profile.path().startsWith(settings + "/") || client.end.hasExpired())
            break;
        auto fields = client.get<DeviceInterfaces>(profile.path(), nm + ".Settings.Connection", "GetSettings")
                          .value("connection");
        const auto type = fields.value("type").toString(), uuid = fields.value("uuid").toString();
        if ((type != "vpn" && type != "wireguard") || QUuid(uuid).isNull())
            continue;
        const auto a = active.value(uuid);
        if (!a.isEmpty() && pathOf(a["Connection"]) != profile.path())
            continue;
        const auto state = a["State"].toUInt();
        out.rows << QVariantMap{{"id", client.owner + "/" + uuid},
                                {"path", profile.path()},
                                {"type", type},
                                {"name", fields["id"].toString().left(128)},
                                {"uuid", uuid},
                                {"active", state == 2},
                                {"usable", a.isEmpty() || state == 2},
                                {"current", a["path"]},
                                {"ip", state == 2 ? address(client, a) : QString()}};
    }
    out.error = client.end.hasExpired();
    if (action.isEmpty())
        return out;
    const auto fresh = findRow(out.rows, action["id"].toString());
    out.error = true;
    if (fresh.isEmpty() || !fresh["usable"].toBool() || fresh["current"] != action["current"] ||
        fresh["path"] != action["path"] || fresh["active"] != action["active"] ||
        fresh["type"] != action["type"])
        return out;
    const auto reply =
        fresh["active"].toBool()
            ? client.call(root, nm, "DeactivateConnection", {object(fresh["current"].toString())})
            : client.call(root, nm, "ActivateConnection",
                          {object(fresh["path"].toString()), object("/"), object("/")});
    out.error = reply.type() != QDBusMessage::ReplyMessage;
    return out;
}

bool describe(const Client &c, const QString &path, const QString &name, int *level = nullptr) {
    auto r = c.call(path, actions, "Describe", {name});
    if (r.signature() != "(bgav)")
        return false;
    const auto arg = r.arguments().first().value<QDBusArgument>();
    bool enabled = false;
    QDBusSignature sig;
    QVariantList state;
    arg.beginStructure();
    arg >> enabled >> sig >> state;
    arg.endStructure();
    if (level && !state.isEmpty()) {
        const auto v = state.first().value<QDBusArgument>();
        if (v.currentSignature() == "(bsii)") {
            bool charging;
            QString icon;
            int time;
            v.beginStructure();
            v >> charging >> icon >> *level >> time;
            v.endStructure();
        }
    }
    return enabled && sig.signature().isEmpty();
}
void addPhone(const Client &client, LinkState &out, const QString &path, const QVariantMap &p, bool gnome,
              const QVariantMap &target, bool &rang) {
    if (!p[gnome ? "Paired" : "isPaired"].toBool())
        return;
    auto name = p[gnome ? "Name" : "name"].toString().left(100);
    if (name.isEmpty())
        return;
    const bool online = p[gnome ? "Connected" : "isReachable"].toBool();
    int level = -1;
    bool ring = false;
    const auto id = client.owner + path;
    if (online) {
        if (gnome) {
            describe(client, path, "battery", &level);
            ring = describe(client, path, "ring");
        } else {
            const auto plugins = client.get<QStringList>(path, kde + ".device", "loadedPlugins");
            ring = plugins.contains("kdeconnect_findmyphone");
            auto battery = client.props(path + "/battery", kde + ".device.battery");
            if (battery.value("hasBattery", true).toBool())
                level = battery.value("charge", -1).toInt();
        }
    }
    if (ring && target["id"] == id && !rang) {
        auto fresh = client.props(path, gnome ? gs + ".Device" : kde + ".device");
        if (fresh[gnome ? "Paired" : "isPaired"].toBool() &&
            fresh[gnome ? "Connected" : "isReachable"].toBool()) {
            auto reply = gnome
                             ? client.call(path, actions, "Activate", {"ring", QVariantList{}, QVariantMap{}})
                             : client.call(path + "/findmyphone", kde + ".device.findmyphone", "ring");
            rang = reply.type() == QDBusMessage::ReplyMessage;
        }
    }
    out.rows << QVariantMap{
        {"name", name}, {"online", online},  {"ring", ring},
        {"gs", gnome},  {"device", p["Id"]}, {"level", level >= 0 && level <= 100 ? level : -1},
        {"id", id},     {"path", path},      {"owner", client.owner}};
}
LinkState phoneSnapshot(QVariantMap target) {
    LinkState out;
    bool rang = false;
    Client k(QDBusConnection::sessionBus(), kde);
    if (!k.owner.isEmpty()) {
        const auto ids = k.get<QStringList>(kroot, kde + ".daemon", "devices", {false, true});
        for (const auto &id : ids.mid(0, 32)) {
            if (id.isEmpty() || id.size() > 160 || id.contains('/') || k.end.hasExpired())
                continue;
            const auto path = kroot + "/devices/" + id;
            addPhone(k, out, path, k.props(path, kde + ".device"), false, target, rang);
        }
    }
    Client g(QDBusConnection::sessionBus(), gs);
    if (!g.owner.isEmpty()) {
        auto objects = g.get<DeviceObjects>(groot, manager, "GetManagedObjects");
        for (auto it = objects.constBegin();
             it != objects.constEnd() && out.rows.size() < 64 && !g.end.hasExpired(); ++it) {
            if (!it.key().path().startsWith(groot + "/Device/"))
                continue;
            addPhone(g, out, it.key().path(), it.value().value(gs + ".Device"), true, target, rang);
        }
    }
    out.error = (!target.isEmpty() && !rang) || k.end.hasExpired() || g.end.hasExpired();
    return out;
}
template <class Fn> void run(QObject *parent, QFuture<LinkState> future, Fn fn) {
    auto *job = new QFutureWatcher<LinkState>(parent);
    QObject::connect(job, &QFutureWatcherBase::finished, parent, [job, fn] {
        job->deleteLater();
        fn(job->result());
    });
    job->setFuture(future);
}
} // namespace

Connections::Connections(LiveDesktop &l, DynaisQtBridge &b) : live(l), bridge(b) {
    auto session = QDBusConnection::sessionBus();
    auto system = QDBusConnection::systemBus();
    auto *services = new QDBusServiceWatcher(kde, session, QDBusServiceWatcher::WatchForOwnerChange, this);
    services->addWatchedService(gs);
    connect(services, &QDBusServiceWatcher::serviceOwnerChanged, this, &Connections::refreshPhones);
    connect(&live,&LiveDesktop::exposureChanged,this,[this]{if(!live.exposed())clearWifi();});
    connect(&bridge,&DynaisQtBridge::stateChanged,this,[this]{
        if((readingWifi || !wifi.rows.isEmpty() || !wifi.exit.isEmpty()) &&
           (bridge.mode()!="control_center" || bridge.ccSubMenu()!="wifi")) clearWifi();
    });
    auto *nmWatcher = new QDBusServiceWatcher(nm, system, QDBusServiceWatcher::WatchForOwnerChange, this);
    connect(nmWatcher, &QDBusServiceWatcher::serviceOwnerChanged, this, &Connections::refreshNetwork);
    for (auto svc : {kde, gs}) {
        // Probe without activating either optional service or starting a worker at idle.
        auto msg = QDBusMessage::createMethodCall("org.freedesktop.DBus", "/org/freedesktop/DBus",
                                                  "org.freedesktop.DBus", "NameHasOwner");
        msg << svc;
        auto *watch = new QDBusPendingCallWatcher(session.asyncCall(msg, 1200), this);
        connect(watch, &QDBusPendingCallWatcher::finished, this, [this, watch] {
            if (QDBusReply<bool>(watch->reply()).value())
                refreshPhones();
            watch->deleteLater();
        });
    }
    auto listen = [this, &session](const QString &service, const QString &iface, const QString &member) {
        session.connect(service, {}, iface, member, this, SLOT(phoneSignal(QDBusMessage)));
    };
    listen(kde, kde + ".daemon", "deviceListChanged");
    for (auto name : {"reachableChanged", "pairStateChanged", "pluginsChanged", "nameChanged"})
        listen(kde, kde + ".device", name);
    listen(kde, kde + ".device.battery", "refreshed");
    listen(kde, kde + ".device.telephony", "callReceived");
    listen(gs, manager, "InterfacesAdded");
    listen(gs, manager, "InterfacesRemoved");
    listen(gs, properties, "PropertiesChanged");
    listen(gs, actions, "Changed");
    for (auto name : {"Updated", "Removed"})
        system.connect(nm, {}, nm + ".Settings.Connection", name, this, SLOT(networkSignal(QDBusMessage)));
    system.connect(nm, {}, nm + ".Settings", "NewConnection", this, SLOT(networkSignal(QDBusMessage)));
    system.connect(nm, {}, properties, "PropertiesChanged", this, SLOT(networkSignal(QDBusMessage)));
    connect(&bridge, &DynaisQtBridge::phoneEvent, this,
            [this](const QString &owner, const QString &device, bool call) {
                if (live.isLocked() || bridge.dndOn() || bridge.mode() == "notification" ||
                    bridge.mode() == "sudo_prompt")
                    return;
                for (const auto &entry : handsets.rows) {
                    auto row = entry.toMap();
                    if (row["gs"].toBool() && row["owner"] == owner && row["online"].toBool() &&
                        row["device"] == device) {
                        alert = call ? "desk_call" : "desk_sms";
                        emit phonesChanged();
                        return;
                    }
                }
            });
    connect(&live, &LiveDesktop::exposureChanged, this, [this] {
        if (live.isLocked() && (!alert.isEmpty() || showCard)) {
            alert.clear();
            showCard = false;
            emit phonesChanged();
        }
    });
    connect(&bridge, &DynaisQtBridge::stateChanged, this, [this] {
        if (!alert.isEmpty() && (bridge.mode() == "notification" || bridge.mode() == "sudo_prompt"))
            dismissNotice();
    });
}
void Connections::phoneSignal(const QDBusMessage &msg) {
    if (msg.member() == "callReceived") {
        if (live.isLocked() || bridge.dndOn() || bridge.mode() == "notification" ||
            bridge.mode() == "sudo_prompt")
            return;
        const auto kind = msg.arguments().value(0).toString();
        for (const auto &row : handsets.rows) {
            auto device = row.toMap();
            if (device["owner"] != msg.service() || msg.path() != device["path"].toString() + "/telephony" ||
                !device["online"].toBool())
                continue;
            if (kind == "missedCall") return;
            alert = kind == "ringing" ? "desk_call" : kind == "sms" ? "desk_sms" : "";
            emit phonesChanged();
            return;
        }
        return;
    }
    if (msg.path().startsWith(groot + "/Device/") || msg.path() == groot || msg.path().startsWith(kroot))
        refreshPhones();
}
void Connections::clearWifi(){
    ++wifiTicket;
    readingWifi=false;
    wifi={};
    emit wifiChanged();
}
void Connections::wifiRequest(const QString &id,const QString &action){
    if(readingWifi || !live.exposed() || bridge.mode()!="control_center" || bridge.ccSubMenu()!="wifi")return;
    QVariantMap row;
    if(action!="list"){
        row=findRow(wifi.rows,id);
        row.remove("details");
        if(row.isEmpty() || (action!="forget" && action!="share") || !live.lockKnown())return;
    }
    const auto ticket=++wifiTicket;
    readingWifi=true;
    wifi.exit.clear();
    wifi.error=false;
    emit wifiChanged();
    run(this,QtConcurrent::run(wifiSnapshot,row,action),[this,ticket,action](LinkState result){
        if(ticket!=wifiTicket)return;
        readingWifi=false;
        if(!live.exposed() || bridge.ccSubMenu()!="wifi"){clearWifi();return;}
        if(action=="list")wifi=result;
        else{
            wifi.error=result.error;
            if(action=="share" && !result.error){
                wifi.exit=result.exit;
                QTimer::singleShot(30000,this,[this,ticket]{if(ticket==wifiTicket)clearWifi();});
            }
            if(action=="forget" && !result.error){
                bridge.scanWifi(false);
                wifiRequest({}, "list");
            }
        }
        emit wifiChanged();
    });
}
void Connections::networkSignal(const QDBusMessage &msg) {
    if (!netStarted)
        return;
    if (msg.member() == "PropertiesChanged") {
        const auto iface = msg.arguments().value(0).toString();
        if (iface == nm) {
            auto fields = qdbus_cast<QVariantMap>(msg.arguments().value(1));
            if (!fields.contains("ActiveConnections") &&
                !msg.arguments().value(2).toStringList().contains("ActiveConnections"))
                return;
        } else if (iface != nm + ".Connection.Active" && iface != nm + ".IP4Config" &&
                   iface != nm + ".IP6Config")
            return;
    }
    refreshNetwork();
}
void Connections::refreshNetwork() {
    if (netStarted)
        runNetwork();
}
void Connections::refreshPhones() { runPhones(); }
void Connections::refreshVpn() {
    netStarted = true;
    runNetwork();
    runTs();
}
QVariantMap Connections::phone() const { return findRow(handsets.rows, selectedPhone); }
void Connections::choosePhone(const QString &id) {
    if (findRow(handsets.rows, id).isEmpty())
        return;
    selectedPhone = id;
    emit phonesChanged();
}
void Connections::toggleCard() {
    if (phone().isEmpty() || live.isLocked())
        return;
    showCard = !showCard;
    emit phonesChanged();
}
void Connections::ring(const QString &id) {
    const auto target = findRow(handsets.rows, id);
    if (!live.isLocked() && !mobileBusy && target["ring"].toBool())
        runPhones(target);
}
void Connections::chooseVpn(const QString &id) {
    if (!findRow(tunnels(), id).isEmpty()) {
        selectedTunnel = id;
        emit tunnelsChanged();
    }
}
void Connections::toggleVpn(const QString &id) {
    auto target = findRow(tunnels(), id);
    if (live.isLocked() || vpnBusy() || !target["usable"].toBool())
        return;
    selectedTunnel = id;
    if (target["ts"].toBool()) {
        if (!ts.readOnly)
            runTs(target);
    } else
        runNetwork(target);
}
void Connections::chooseExit(const QString &id) {
    if (live.isLocked() || tsBusy || ts.readOnly || ts.rows.isEmpty() ||
        (!id.isEmpty() && !findRow(ts.exits, id)["online"].toBool()))
        return;
    runTs({{"exit", id}});
}
void Connections::runPhones(QVariantMap target) {
    if (mobileBusy) {
        mobileDirty = true;
        return;
    }
    mobileBusy = true;
    emit phonesChanged();
    run(this, QtConcurrent::run(phoneSnapshot, target), [this](LinkState out) {
        handsets = out;
        mobileBusy = false;
        if (phone().isEmpty()) {
            showCard = false;
            selectedPhone = out.rows.value(0).toMap()["id"].toString();
        }
        emit phonesChanged();
        if (mobileDirty) {
            mobileDirty = false;
            runPhones();
        }
    });
}
void Connections::runNetwork(QVariantMap target) {
    if (netBusy) {
        netDirty = true;
        return;
    }
    netBusy = true;
    emit tunnelsChanged();
    run(this, QtConcurrent::run(networkSnapshot, target), [this, action = !target.isEmpty()](LinkState out) {
        netBusy = false;
        network = out;
        if (selectedTunnel != "ts" && findRow(out.rows, selectedTunnel).isEmpty())
            selectedTunnel.clear();
        emit tunnelsChanged();
        if (netDirty || (action && !out.error)) {
            netDirty = false;
            runNetwork();
        }
    });
}
void Connections::runTs(QVariantMap action) {
    if (tsBusy) {
        if (action.isEmpty()) tsDirty = true;
        return;
    }
    tsBusy = true;
    emit tunnelsChanged();
    run(this, QtConcurrent::run(tailscale::query, action), [this](LinkState out) {
        tsBusy = false;
        ts = out;
        if (selectedTunnel == "ts" && out.rows.isEmpty())
            selectedTunnel.clear();
        emit tunnelsChanged();
        if (tsDirty) { tsDirty = false; runTs(); }
    });
}
