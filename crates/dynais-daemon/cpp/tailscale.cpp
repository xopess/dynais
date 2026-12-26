#include "tailscale.h"
#include <QDeadlineTimer>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLocalSocket>
#include <QHostAddress>
#include <sys/socket.h>
#include <sys/stat.h>
#include <unistd.h>
#include <pwd.h>

namespace tailscale {
namespace {
// Only the local process environment may override the socket. Pin the peer UID.
QByteArray socketPath() {
    auto custom = qgetenv("TS_SOCKET");
    if (custom.isEmpty()) custom = qgetenv("TAILSCALE_SOCKET");
    if (!custom.isEmpty()) return custom.startsWith('/') ? custom : QByteArray();
    const auto runtime = qgetenv("XDG_RUNTIME_DIR");
    if (runtime.startsWith('/')) {
        const auto path = runtime + "/tailscale/tailscaled.sock";
        struct stat st{};
        if (!lstat(path.constData(), &st) && S_ISSOCK(st.st_mode) && st.st_uid == geteuid())
            return path;
    }
    return "/run/tailscale/tailscaled.sock";
}
constexpr int limit = 1024 * 1024;
struct Reply {
    int code = 0;
    QJsonObject object;
};

// Close-delimited transport, no redirects, ambient proxy, cookies or auth.
Reply parse(const QByteArray &response) {
    int sep = response.indexOf("\r\n\r\n");
    if (sep < 0 || sep > 16384 || response.size() > limit)
        return {};
    auto header = response.left(sep).toLower();
    if (!header.startsWith("http/1."))
        return {};
    int code = header.mid(9, 3).toInt();
    if (code != 200)
        return {code, {}};
    auto payload = response.mid(sep + 4);
    if (header.contains("\r\ntransfer-encoding: chunked")) {
        QByteArray body;
        qsizetype pos = 0;
        while (true) {
            const auto end = payload.indexOf("\r\n", pos);
            if (end < pos || end - pos > 12)
                return {};
            bool ok = false;
            const auto size = payload.mid(pos, end - pos).toUInt(&ok, 16);
            pos = end + 2;
            if (!ok || size > limit || size + pos + 2 > payload.size() ||
                payload.mid(pos + size, 2) != "\r\n")
                return {};
            if (!size)
                break;
            body.append(payload.constData() + pos, size);
            pos += size + 2;
        }
        payload = body;
    }
    auto doc = QJsonDocument::fromJson(payload);
    if (!doc.isObject())
        return {};
    return {code, doc.object()};
}
Reply request(const QByteArray &path, uid_t uid, const QByteArray &endpoint, const QJsonObject &change = {}) {
    QLocalSocket socket;
    socket.setReadBufferSize(limit + 1);
    socket.connectToServer(QString::fromLocal8Bit(path));
    if (!socket.waitForConnected(500))
        return {};
    ucred peer{};
    socklen_t size = sizeof peer;
    if (getsockopt(socket.socketDescriptor(), SOL_SOCKET, SO_PEERCRED, &peer, &size) || size != sizeof peer ||
        peer.uid != uid)
        return {};
    auto body = change.isEmpty() ? QByteArray() : QJsonDocument(change).toJson(QJsonDocument::Compact);
    const QByteArray req = (body.isEmpty() ? QByteArray("GET ") : QByteArray("PATCH ")) + "/localapi/v0/" +
                           endpoint +
                           " HTTP/1.1\r\nHost: local-tailscaled.sock\r\nConnection: close\r\nContent-Type: "
                           "application/json\r\nContent-Length: " +
                           QByteArray::number(body.size()) + "\r\n\r\n" + body;
    if (socket.write(req) != req.size())
        return {};
    socket.flush();
    QDeadlineTimer end(1800);
    QByteArray data;
    for (;;) {
        data += socket.readAll();
        if (data.size() > limit || end.hasExpired())
            return {};
        if (socket.state() == QLocalSocket::UnconnectedState)
            break;
        if (!socket.waitForReadyRead(int(end.remainingTime())) &&
            socket.state() != QLocalSocket::UnconnectedState)
            return {};
    }
    return parse(data);
}
bool permitted(const QJsonObject &prefs) {
    if (geteuid() == 0)
        return true;
    const QString user = prefs["OperatorUser"].toString();
    passwd record{}, *result = nullptr;
    char buf[16384];
    return !user.isEmpty() && !getpwuid_r(geteuid(), &record, buf, sizeof buf, &result) && result &&
           user == QString::fromLocal8Bit(record.pw_name);
}
LinkState describe(const QJsonObject &status) {
    LinkState out;
    QString ip;
    for (const auto &v : status["TailscaleIPs"].toArray()) {
        QHostAddress addr(v.toString());
        if (!addr.isNull()) {
            ip = addr.toString();
            break;
        }
    }
    auto state = status["BackendState"].toString();
    out.rows << QVariantMap{{"id", "ts"},
                            {"ts", true},
                            {"active", state == "Running"},
                            {"ip", ip},
                            {"usable", state == "Running" || state == "Stopped"}};
    auto peers = status["Peer"].toObject();
    out.exit = status["ExitNodeStatus"].toObject()["ID"].toString();
    for (auto it = peers.constBegin(); it != peers.constEnd() && out.exits.size() < 128; ++it) {
        auto p = it.value().toObject();
        const auto id = p["ID"].toString();
        if (id.isEmpty() || id.size() > 128 || !p["ExitNodeOption"].toBool())
            continue;
        if (p["ExitNode"].toBool())
            out.exit = id;
        out.exits << QVariantMap{
            {"id", id}, {"name", p["HostName"].toString().left(96)}, {"online", p["Online"].toBool()}};
    }
    return out;
}
} // namespace
LinkState query(const QVariantMap &action) {
    struct stat st{};
    const auto path = socketPath();
    if (path.isEmpty() || lstat(path.constData(), &st) || !S_ISSOCK(st.st_mode) ||
        (st.st_uid != 0 && st.st_uid != geteuid()))
        return {};
    auto status = request(path, st.st_uid, "status");
    if (status.code != 200) {
        LinkState s;
        s.error = true;
        return s;
    }
    auto out = describe(status.object);
    // Do not retain prefs, which may contain other account information.
    out.readOnly = st.st_uid != geteuid() && !permitted(request(path, st.st_uid, "prefs").object);
    if (action.isEmpty())
        return out;
    out.error = true;
    if (out.readOnly || !out.rows.first().toMap()["usable"].toBool())
        return out;
    QJsonObject patch;
    if (action.contains("exit")) {
        QString id = action["exit"].toString();
        bool allowed = id.isEmpty();
        for (const auto &row : out.exits)
            if (row.toMap()["id"] == id && row.toMap()["online"].toBool())
                allowed = true;
        if (!allowed)
            return out;
        patch = {{"ExitNodeID", id},      {"ExitNodeIDSet", true}, {"ExitNodeIP", ""},
                 {"ExitNodeIPSet", true}, {"AutoExitNode", ""},    {"AutoExitNodeSet", true}};
    } else {
        if (action["active"] != out.rows.first().toMap()["active"])
            return out;
        patch = {{"WantRunning", !action["active"].toBool()}, {"WantRunningSet", true}};
    }
    auto reply = request(path, st.st_uid, "prefs", patch);
    if (reply.code != 200) {
        if (reply.code == 401 || reply.code == 403)
            out.readOnly = true;
        return out;
    }
    out.error = false;
    auto refreshed = request(path, st.st_uid, "status");
    if (refreshed.code != 200) return out;
    auto updated = describe(refreshed.object);
    updated.readOnly = out.readOnly;
    return updated;
}
} // namespace tailscale
