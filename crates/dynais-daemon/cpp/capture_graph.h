#pragma once
// Graph metadata only. No stream buffers are acquired or decoded.
#include <QSet>
#include <QVariantList>
#include <QVariantMap>
#include <algorithm>
#include <atomic>
#include <cstring>
#include <map>
#include <pipewire/pipewire.h>
#include <spa/param/props.h>
#include <spa/pod/builder.h>
#include <spa/pod/iter.h>

namespace dynais::capture {
inline QString prop(const spa_dict *d, const char *key) {
    const auto *s = d ? spa_dict_lookup(d, key) : nullptr;
    return s ? QString::fromUtf8(s, int(strnlen(s, 256))).simplified() : QString();
}
struct Object {
    bool *dirty = nullptr;
    pw_proxy *proxy = nullptr;
    spa_hook listener{};
    QString klass, app, name, role, api, media;
    uint64_t token = 0;
    bool active = false, monitor = false, muted = false;
    uint32_t from = PW_ID_ANY, to = PW_ID_ANY;
    void update(const spa_dict *d) {
        if (!d)
            return;
        auto read = [d](const char *key, QString &value) {
            if (spa_dict_lookup(d, key))
                value = prop(d, key);
        };
        read("media.class", klass);
        read("media.role", role);
        read("node.name", name);
        read("media.name", media);
        read("device.api", api);
        read("application.process.binary", app);
        if (auto name = prop(d, "application.name").trimmed(); !name.isEmpty()) app = name;
        monitor = prop(d, "stream.capture.sink") == "true" || prop(d, "stream.monitor") == "true";
    }
    QString kind() const {
        if (klass.startsWith("Audio/Source") && !monitor && !name.endsWith(".monitor"))
            return "mic";
        if (!klass.startsWith("Video/Source") && klass != "Stream/Output/Video")
            return {};
        const auto id = (name + " " + media).toLower();
        if (role == "Screen" || role == "ScreenCast" || id.contains("screencast") ||
            id.contains("screen-cast") || id.contains("xdg-desktop-portal") || id.startsWith("kwin") ||
            id.startsWith("obs-screen") || id.startsWith("xdpw") || id.startsWith("gnome-shell") ||
            id.startsWith("gnome shell"))
            return "screen";
        if (role == "Camera" || api == "v4l2" || api == "libcamera" || id.contains("v4l2") ||
            id.contains("camera") || id.contains("libcamera"))
            return "camera";
        return {};
    }
};
struct Graph {
    QSet<uint32_t> sinks;
    bool dirty = true;
    bool sinkOnly(uint32_t id) const {
        if (id == PW_ID_ANY) return false;
        bool linked = false;
        for (const auto &[key, link] : objects) {
            if (!link.active || link.to != id) continue;
            if (!sinks.contains(link.from)) return false;
            linked = true;
        }
        return linked;
    }
    std::map<uint32_t, Object> objects;
    pw_registry *registry = nullptr;
    decltype(&::pw_proxy_destroy) destroy = nullptr;
    bool disconnected = false;
    pw_node_events nodeEvents{};
    pw_link_events linkEvents{};
    pw_registry_events registryEvents{};
    pw_core_events coreEvents{};
    spa_hook registryListener{}, coreListener{};
    Graph() {
        nodeEvents.version = PW_VERSION_NODE_EVENTS;
        nodeEvents.info = [](void *data, const pw_node_info *info) {
            auto &obj = *static_cast<Object *>(data);
            if (obj.dirty) *obj.dirty = true;
            obj.active = info->state == PW_NODE_STATE_RUNNING;
            obj.update(info->props);
        };
        nodeEvents.param = [](void *data, int, uint32_t id, uint32_t, uint32_t, const spa_pod *p) {
            if (auto *flag = static_cast<Object *>(data)->dirty) *flag = true;
            if (!p || id != SPA_PARAM_Props)
                return;
            auto *item = spa_pod_find_prop(p, nullptr, SPA_PROP_mute);
            bool muted = false;
            if (item && spa_pod_get_bool(&item->value, &muted) == 0)
                static_cast<Object *>(data)->muted = muted;
        };
        linkEvents.version = PW_VERSION_LINK_EVENTS;
        linkEvents.info = [](void *data, const pw_link_info *info) {
            auto &obj = *static_cast<Object *>(data);
            if (obj.dirty) *obj.dirty = true;
            obj.active = info->state == PW_LINK_STATE_ACTIVE;
            obj.from = info->output_node_id;
            obj.to = info->input_node_id;
        };
        coreEvents.version = PW_VERSION_CORE_EVENTS;
        coreEvents.error = [](void *data, uint32_t id, int, int res, const char *) {
            if (id == PW_ID_CORE && res < 0)
                static_cast<Graph *>(data)->disconnected = true;
        };
        registryEvents.version = PW_VERSION_REGISTRY_EVENTS;
        registryEvents.global = [](void *data, uint32_t id, uint32_t, const char *type, uint32_t version,
                                   const spa_dict *props) {
            auto &g = *static_cast<Graph *>(data);
            const bool node = std::strcmp(type, PW_TYPE_INTERFACE_Node) == 0;
            if (!node && std::strcmp(type, PW_TYPE_INTERFACE_Link))
                return;
            const auto klass = prop(props, "media.class");
            if (node && klass.startsWith("Audio/Sink")) {
                if (g.sinks.size() < 4096) g.sinks.insert(id);
                return;
            }
            if (node && !(klass.startsWith("Audio/Source") || klass.startsWith("Video/Source") ||
                          klass.startsWith("Stream/Input/") || klass == "Stream/Output/Video"))
                return;
            if (g.objects.size() >= 4096 || g.objects.count(id))
                return;
            auto &obj = g.objects[id];
            g.dirty = true;
            obj.dirty = &g.dirty;
            // A registry id can be reused after unplug or server restart. Only
            // tokens minted here may address sources from a displayed row.
            static std::atomic<uint64_t> serial{0};
            obj.token = ++serial;
            obj.update(props);
            auto ver = std::min(version, uint32_t(node ? PW_VERSION_NODE : PW_VERSION_LINK));
            obj.proxy = static_cast<pw_proxy *>(pw_registry_bind(g.registry, id, type, ver, 0));
            if (!obj.proxy) {
                g.objects.erase(id);
                return;
            }
            if (node) {
                auto *n = reinterpret_cast<pw_node *>(obj.proxy);
                pw_node_add_listener(n, &obj.listener, &g.nodeEvents, &obj);
                if (klass.startsWith("Audio/Source")) {
                    uint32_t param = SPA_PARAM_Props;
                    pw_node_subscribe_params(n, &param, 1);
                }
            } else {
                pw_link_add_listener(reinterpret_cast<pw_link *>(obj.proxy), &obj.listener, &g.linkEvents,
                                     &obj);
            }
        };
        registryEvents.global_remove = [](void *data, uint32_t id) {
            auto &g = *static_cast<Graph *>(data);
            g.sinks.remove(id);
            g.dirty = true;
            auto it = g.objects.find(id);
            if (it == g.objects.end())
                return;
            spa_hook_remove(&it->second.listener);
            g.destroy(it->second.proxy);
            g.objects.erase(it);
        };
    }
    QVariantList captures(uint64_t mute) {
        QVariantList rows;
        QSet<uint32_t> muted;
        for (auto &[id, link] : objects) {
            if (!link.active || link.from == PW_ID_ANY)
                continue;
            auto a = objects.find(link.from), b = objects.find(link.to);
            if (a == objects.end() || b == objects.end())
                continue;
            auto &source = a->second;
            const auto &client = b->second;
            if (!source.active || !client.active || client.monitor || !client.klass.startsWith("Stream/Input/"))
                continue;
            auto kind = source.kind();
            if (kind.isEmpty())
                continue;
            if (mute && mute == source.token && kind == "mic" && !source.muted && !muted.contains(link.from)) {
                muted.insert(link.from);
                alignas(8) uint8_t bytes[128];
                spa_pod_builder builder = SPA_POD_BUILDER_INIT(bytes, sizeof(bytes));
                auto *param = static_cast<spa_pod *>(spa_pod_builder_add_object(
                    &builder, SPA_TYPE_OBJECT_Props, SPA_PARAM_Props, SPA_PROP_mute, SPA_POD_Bool(true)));
                if (param)
                    pw_node_set_param(reinterpret_cast<pw_node *>(source.proxy), SPA_PARAM_Props, 0, param);
            }
            const QVariantMap row{{"token", QString::number(source.token)},
                                  {"kind", kind},
                                  {"app", client.app.isEmpty() ? client.name : client.app},
                                  {"muted", source.muted}};
            if (!rows.contains(row) && rows.size() < 48)
                rows.append(row);
        }
        return rows;
    }
};
} // namespace dynais::capture
