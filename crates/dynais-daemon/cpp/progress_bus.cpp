// Optional GIO integration. A private monitor never owns Plasma's JobView name.
#ifdef DYNAIS_HAVE_GIO
#include <gio/gio.h>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QUrl>
#include <cstring>

extern "C" void rust_progress_event(const char *);
static constexpr auto transaction = "org.freedesktop.PackageKit.Transaction";

static QJsonValue value(GVariant *v, unsigned depth = 0) {
    if (!v || depth > 7) return {};
    switch (g_variant_classify(v)) {
    case G_VARIANT_CLASS_VARIANT: {
        GVariant *child = g_variant_get_variant(v);
        auto result = value(child, depth + 1);
        g_variant_unref(child);
        return result;
    }
    case G_VARIANT_CLASS_STRING: case G_VARIANT_CLASS_OBJECT_PATH:
        return QString::fromUtf8(g_variant_get_string(v, nullptr)).left(4096);
    case G_VARIANT_CLASS_BOOLEAN: return bool(g_variant_get_boolean(v));
    case G_VARIANT_CLASS_UINT32: return qint64(g_variant_get_uint32(v));
    case G_VARIANT_CLASS_UINT64: return qint64(qMin<guint64>(G_MAXINT64, g_variant_get_uint64(v)));
    case G_VARIANT_CLASS_DOUBLE: return g_variant_get_double(v);
    default: break;
    }
    if (g_variant_is_of_type(v, G_VARIANT_TYPE_VARDICT)) {
        GVariantIter iter;
        g_variant_iter_init(&iter, v);
        QJsonObject fields;
        const gchar *key;
        GVariant *item;
        while (g_variant_iter_next(&iter, "{&sv}", &key, &item)) {
            if (fields.size() < 64) fields.insert(QString::fromUtf8(key), value(item, depth + 1));
            g_variant_unref(item);
        }
        return fields;
    }
    if (g_variant_is_of_type(v, G_VARIANT_TYPE_TUPLE)) {
        QJsonArray items;
        auto count = qMin<gsize>(8, g_variant_n_children(v));
        for (gsize i = 0; i < count; ++i) {
            auto *child = g_variant_get_child_value(v, i);
            items.append(value(child, depth + 1));
            g_variant_unref(child);
        }
        return items;
    }
    return {};
}

static void forward(const char *src, const char *path, const char *member, GVariant *body, const char *sender) {
    QJsonArray args = value(body).toArray();
    if (!args.isEmpty() && !strcmp(src, "job") && !strcmp(member, "update")) {
        auto fields = args.first().toObject();
        // KIO translates job titles in the sender's locale. Preserve the original
        // for other applications and pass a canonical verb when it is known.
        const auto title = fields.value("title").toString();
        if (!title.isEmpty()) {
            for (const char *verb : {"Copying", "Moving", "Deleting", "Transferring", "Renaming"}) {
                if (title == QString::fromUtf8(g_dpgettext2("kio6", "@title job", verb))) {
                    fields.insert("jobVerb", QString::fromLatin1(verb));
                    break;
                }
            }
        }
        for (auto key : {"destUrl", "descriptionValue1", "descriptionValue2"}) {
            auto raw = fields.value(key).toString();
            if (raw.contains("://")) {
                QUrl url(raw);
                fields.insert(key, url.isLocalFile() ? url.toLocalFile() : url.toDisplayString(QUrl::RemoveUserInfo | QUrl::RemoveQuery | QUrl::RemoveFragment));
            }
        }
        args[0] = fields;
    }
    QJsonObject event{{"source", src}, {"path", path}, {"member", member}, {"args", args}, {"sender",sender ? sender : ""}};
    rust_progress_event(QJsonDocument(event).toJson(QJsonDocument::Compact).constData());
}

static GDBusMessage *job_filter(GDBusConnection *, GDBusMessage *msg, gboolean incoming, gpointer) {
    if (incoming && g_dbus_message_get_message_type(msg) == G_DBUS_MESSAGE_TYPE_METHOD_CALL) {
        auto *iface = g_dbus_message_get_interface(msg);
        auto *member = g_dbus_message_get_member(msg);
        if (iface && member && (!strcmp(iface, "org.kde.JobViewV3") || !strcmp(iface, "org.kde.JobViewV2")))
            forward("job", g_dbus_message_get_path(msg), member, g_dbus_message_get_body(msg), g_dbus_message_get_sender(msg));
        // A monitor must never reply to a call on the observed connection.
        g_object_unref(msg);
        return nullptr;
    }
    return msg;
}

static void bus_signal(GDBusConnection *, const gchar *sender, const gchar *path, const gchar *, const gchar *member,
                       GVariant *body, gpointer source) {
    forward(static_cast<const char *>(source), path, member, body, sender);
}

static void observe_kde() {
    auto *address = g_dbus_address_get_for_bus_sync(G_BUS_TYPE_SESSION, nullptr, nullptr);
    if (!address) return;
    auto flags = GDBusConnectionFlags(G_DBUS_CONNECTION_FLAGS_AUTHENTICATION_CLIENT | G_DBUS_CONNECTION_FLAGS_MESSAGE_BUS_CONNECTION);
    auto *conn = g_dbus_connection_new_for_address_sync(address, flags, nullptr, nullptr, nullptr);
    g_free(address);
    if (!conn) return;
    g_dbus_connection_set_exit_on_close(conn, false);
    g_dbus_connection_add_filter(conn, job_filter, nullptr, nullptr);
    const gchar *rules[] = {"type='method_call',interface='org.kde.JobViewV3',destination='org.kde.JobViewServer'",
                            "type='method_call',interface='org.kde.JobViewV2',destination='org.kde.JobViewServer'", nullptr};
    auto *reply = g_dbus_connection_call_sync(conn, "org.freedesktop.DBus", "/org/freedesktop/DBus",
        "org.freedesktop.DBus.Monitoring", "BecomeMonitor", g_variant_new("(^asu)", rules, 0u), nullptr,
        G_DBUS_CALL_FLAGS_NO_AUTO_START, 2000, nullptr, nullptr);
    if (reply) g_variant_unref(reply);
    else g_object_unref(conn);
}

extern "C" void qt_progress_observe(bool kde) {
    if (kde) observe_kde();
    auto *sys = g_bus_get_sync(G_BUS_TYPE_SYSTEM, nullptr, nullptr);
    if (sys) {
        for (auto *member : {"Package", "ItemProgress", "Finished", "Destroy"})
            g_dbus_connection_signal_subscribe(sys, "org.freedesktop.PackageKit", transaction, member, nullptr, nullptr,
                G_DBUS_SIGNAL_FLAGS_NONE, bus_signal, const_cast<char *>("pk"), nullptr);
        g_dbus_connection_signal_subscribe(sys, "org.freedesktop.PackageKit", "org.freedesktop.DBus.Properties", "PropertiesChanged",
            nullptr, transaction, G_DBUS_SIGNAL_FLAGS_NONE, bus_signal, const_cast<char *>("pk"), nullptr);
        g_dbus_connection_signal_subscribe(sys, "org.freedesktop.DBus", "org.freedesktop.DBus", "NameOwnerChanged",
            "/org/freedesktop/DBus", "org.freedesktop.PackageKit", G_DBUS_SIGNAL_FLAGS_NONE, bus_signal, const_cast<char *>("pk"), nullptr);
    }
    auto *session = g_bus_get_sync(G_BUS_TYPE_SESSION, nullptr, nullptr);
    if (session && !kde) {
        for (auto *app : {"application://org.gnome.Nautilus.desktop","application://nemo.desktop","application://thunar.desktop","application://caja.desktop"})
            g_dbus_connection_signal_subscribe(session, nullptr, "com.canonical.Unity.LauncherEntry", "Update", nullptr, app,
                G_DBUS_SIGNAL_FLAGS_NONE, bus_signal, const_cast<char *>("launcher"), nullptr);
    }
    if (session && kde)
        g_dbus_connection_signal_subscribe(session, "org.freedesktop.DBus", "org.freedesktop.DBus", "NameOwnerChanged",
            "/org/freedesktop/DBus", "org.kde.JobViewServer", G_DBUS_SIGNAL_FLAGS_NONE, bus_signal, const_cast<char *>("job"), nullptr);
}
#else
extern "C" void qt_progress_observe(bool) {}
#endif
