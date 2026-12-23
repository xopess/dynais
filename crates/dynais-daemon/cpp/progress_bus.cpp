// Optional GIO integration. A private monitor never owns Plasma's JobView name.
#ifdef DYNAIS_HAVE_GIO
#include <gio/gio.h>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QUrl>
#include <cstring>
#include <mutex>
#include <array>
#include <QHash>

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
    if (g_variant_is_of_type(v, G_VARIANT_TYPE("a(uss)"))) {
        // Only the three most recent package names are displayed.
        QJsonArray rows;
        const auto count = g_variant_n_children(v);
        for (gsize i = count > 3 ? count - 3 : 0; i < count; ++i) {
            auto *row = g_variant_get_child_value(v, i);
            rows.append(value(row, depth + 1));
            g_variant_unref(row);
        }
        return rows;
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

static GDBusMessage *job_filter(GDBusConnection *, GDBusMessage *msg, gboolean incoming, gpointer) noexcept try {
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
} catch (...) { g_object_unref(msg); return nullptr; }

static void bus_signal(GDBusConnection *, const gchar *sender, const gchar *path, const gchar *, const gchar *member,
                       GVariant *body, gpointer source) noexcept try {
    forward(static_cast<const char *>(source), path, member, body, sender);
} catch (...) {}

// Watches use NameOwnerChanged with an exact sender match and an initial
// owner query, covering a manager that exits before the subscription is ready.
// Both callbacks and teardown run on this observer's private GMainContext.
using LauncherOwners = QHash<QByteArray, guint>;
static void ownerGone(GDBusConnection *, const gchar *name, gpointer data) noexcept try {
    auto &owners = *static_cast<LauncherOwners *>(data);
    if (guint watch = owners.take(name)) {
        g_bus_unwatch_name(watch);
        auto *args = g_variant_ref_sink(g_variant_new("(sss)", name, name, ""));
        forward("launcher", "", "NameOwnerChanged", args, name);
        g_variant_unref(args);
    }
} catch (...) {}

static void launcherUpdate(GDBusConnection *conn, const gchar *sender, const gchar *path,
                           const gchar *, const gchar *member, GVariant *body, gpointer data) noexcept try {
    if (!sender || !g_dbus_is_unique_name(sender) || !g_variant_is_of_type(body, G_VARIANT_TYPE("(sa{sv})"))) return;
    auto &owners = *static_cast<LauncherOwners *>(data);
    if (!owners.contains(sender)) {
        if (owners.size() >= 64) return;
        owners.insert(sender, g_bus_watch_name_on_connection(conn, sender, G_BUS_NAME_WATCHER_FLAGS_NONE,
            nullptr, ownerGone, data, nullptr));
    }
    forward("launcher", path, member, body, sender);
} catch (...) {}

static GDBusConnection *observe_kde(guint &filter) {
    auto *address = g_dbus_address_get_for_bus_sync(G_BUS_TYPE_SESSION, nullptr, nullptr);
    if (!address) return nullptr;
    auto flags = GDBusConnectionFlags(G_DBUS_CONNECTION_FLAGS_AUTHENTICATION_CLIENT | G_DBUS_CONNECTION_FLAGS_MESSAGE_BUS_CONNECTION);
    auto *conn = g_dbus_connection_new_for_address_sync(address, flags, nullptr, nullptr, nullptr);
    g_free(address);
    if (!conn) return nullptr;
    g_dbus_connection_set_exit_on_close(conn, false);
    filter = g_dbus_connection_add_filter(conn, job_filter, nullptr, nullptr);
    const gchar *rules[] = {"type='method_call',interface='org.kde.JobViewV3',destination='org.kde.JobViewServer'",
                            "type='method_call',interface='org.kde.JobViewV2',destination='org.kde.JobViewServer'", nullptr};
    auto *reply = g_dbus_connection_call_sync(conn, "org.freedesktop.DBus", "/org/freedesktop/DBus",
        "org.freedesktop.DBus.Monitoring", "BecomeMonitor", g_variant_new("(^asu)", rules, 0u), nullptr,
        G_DBUS_CALL_FLAGS_NO_AUTO_START, 2000, nullptr, nullptr);
    if (reply) { g_variant_unref(reply); return conn; }
    g_dbus_connection_remove_filter(conn, filter);
    g_object_unref(conn);
    return nullptr;
}

static std::mutex loop_lock;
static GMainLoop *active_loop = nullptr;
static bool stopping = false;
extern "C" void qt_progress_stop() noexcept try {
    std::lock_guard guard(loop_lock);
    stopping = true;
    if (!active_loop) return;
    // Always enqueue: invoke_full can run synchronously before loop_run.
    auto *src = g_idle_source_new();
    g_source_set_priority(src, G_PRIORITY_HIGH);
    g_source_set_callback(src, [](gpointer loop) -> gboolean {
        g_main_loop_quit(static_cast<GMainLoop *>(loop));
        return G_SOURCE_REMOVE;
    }, active_loop, nullptr);
    g_source_attach(src, g_main_loop_get_context(active_loop));
    g_source_unref(src);
} catch (...) {}

extern "C" void qt_progress_observe(bool kde) noexcept try {
    auto *ctx = g_main_context_new();
    g_main_context_push_thread_default(ctx);
    auto *loop = g_main_loop_new(ctx, false);
    guint filter = 0;
    auto *monitor = kde ? observe_kde(filter) : nullptr;
    std::array<std::pair<GDBusConnection *,guint>,16> ids{};
    size_t count = 0;
    auto subscribe = [&](GDBusConnection *conn, auto... args) {
        if (count < ids.size()) ids[count++] = {conn, g_dbus_connection_signal_subscribe(conn, args...)};
    };
    auto *sys = g_bus_get_sync(G_BUS_TYPE_SYSTEM, nullptr, nullptr);
    if (sys) {
        for (auto *member : {"Package", "Packages", "ItemProgress", "RequireRestart", "Finished", "Destroy"})
            subscribe(sys, "org.freedesktop.PackageKit", transaction, member, nullptr, nullptr,
                G_DBUS_SIGNAL_FLAGS_NONE, bus_signal, const_cast<char *>("pk"), nullptr);
        subscribe(sys, "org.freedesktop.PackageKit", "org.freedesktop.DBus.Properties", "PropertiesChanged",
            nullptr, transaction, G_DBUS_SIGNAL_FLAGS_NONE, bus_signal, const_cast<char *>("pk"), nullptr);
        subscribe(sys, "org.freedesktop.DBus", "org.freedesktop.DBus", "NameOwnerChanged",
            "/org/freedesktop/DBus", "org.freedesktop.PackageKit", G_DBUS_SIGNAL_FLAGS_NONE, bus_signal, const_cast<char *>("pk"), nullptr);
    }
    auto *session = g_bus_get_sync(G_BUS_TYPE_SESSION, nullptr, nullptr);
    LauncherOwners owners;
    if (session && !kde) {
        for (auto *app : {"application://org.gnome.Nautilus.desktop","application://nemo.desktop","application://thunar.desktop","application://caja.desktop"})
            subscribe(session, nullptr, "com.canonical.Unity.LauncherEntry", "Update", nullptr, app,
                G_DBUS_SIGNAL_FLAGS_NONE, launcherUpdate, &owners, nullptr);
    }
    if (session && kde)
        subscribe(session, "org.freedesktop.DBus", "org.freedesktop.DBus", "NameOwnerChanged",
            "/org/freedesktop/DBus", "org.kde.JobViewServer", G_DBUS_SIGNAL_FLAGS_NONE, bus_signal, const_cast<char *>("job"), nullptr);
    bool start;
    {
        std::lock_guard guard(loop_lock);
        start = !stopping;
        if (start) active_loop = loop;
    }
    if (start) g_main_loop_run(loop);
    {
        std::lock_guard guard(loop_lock);
        active_loop = nullptr;
    }
    for (auto [conn, id] : ids) if (id) g_dbus_connection_signal_unsubscribe(conn, id);
    if (monitor) {
        g_dbus_connection_remove_filter(monitor, filter);
        g_dbus_connection_close_sync(monitor, nullptr, nullptr);
        g_object_unref(monitor);
    }
    for (auto watch : std::as_const(owners)) g_bus_unwatch_name(watch);
    owners.clear();
    if (session) g_object_unref(session);
    if (sys) g_object_unref(sys);
    while (g_main_context_pending(ctx)) g_main_context_iteration(ctx, false);
    g_main_loop_unref(loop);
    g_main_context_pop_thread_default(ctx);
    g_main_context_unref(ctx);
} catch (...) {}
#else
extern "C" void qt_progress_observe(bool) noexcept {}
extern "C" void qt_progress_stop() noexcept {}
#endif
