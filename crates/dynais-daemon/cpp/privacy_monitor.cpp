#include "privacy_monitor.h"
#include "live_desktop.h"
#ifdef DYNAIS_HAVE_PIPEWIRE
#include <QLibrary>
#include "capture_graph.h"
#include "spectrum_stream.h"
#include <thread>
#include <poll.h>
#include <sys/eventfd.h>
#include <sys/inotify.h>
#include <unistd.h>

using dynais::capture::Graph;

struct PrivacyMonitor::Worker {
    LiveDesktop *ui;
    int control = eventfd(0, EFD_CLOEXEC | EFD_NONBLOCK);
    std::atomic_bool stop{false};
    std::atomic<uint64_t> requested{0};
    std::atomic<uint64_t> demand{0};
    std::shared_ptr<std::atomic_bool> queued = std::make_shared<std::atomic_bool>(false);
    std::thread thread;
    void signal(uint64_t token = 0) {
        if (token) requested.store(token);
        uint64_t one = 1;
        if (control != -1)
            (void)::write(control, &one, sizeof(one));
    }
    explicit Worker(LiveDesktop *owner) : ui(owner) {
        if (control >= 0)
            thread = std::thread([this] {
                try {
                    run();
                } catch (...) {
                }
                if (!stop)
                    publish({}, false);
            });
        else
            publish({}, false);
    }
    ~Worker() {
        stop = true;
        signal();
        if (thread.joinable())
            thread.join();
        if (control >= 0)
            ::close(control);
    }
    void publish(const QVariantList &rows, bool ready = true) {
        QMetaObject::invokeMethod(
            ui, [owner = ui, rows, ready] { owner->setStreams(rows, ready); }, Qt::QueuedConnection);
    }
    void run() {
        QLibrary lib("pipewire-0.3", 0);
        lib.setLoadHints(QLibrary::PreventUnloadHint);
#define PW_LOAD(f)                                                                                             \
    auto f = reinterpret_cast<decltype(&::f)>(lib.resolve(#f));                                                \
    if (!f)                                                                                                    \
    return
        PW_LOAD(pw_init);
        PW_LOAD(pw_loop_new);
        PW_LOAD(pw_loop_destroy);
        PW_LOAD(pw_context_new);
        PW_LOAD(pw_context_destroy);
        PW_LOAD(pw_context_connect);
        PW_LOAD(pw_core_disconnect);
        PW_LOAD(pw_proxy_destroy);
#undef PW_LOAD
        pw_init(nullptr, nullptr);
        const auto runtime = qgetenv("PIPEWIRE_RUNTIME_DIR").isEmpty() ? qgetenv("XDG_RUNTIME_DIR")
                                                                       : qgetenv("PIPEWIRE_RUNTIME_DIR");
        const auto socket =
            qgetenv("PIPEWIRE_REMOTE").isEmpty() ? QByteArray("pipewire-0") : qgetenv("PIPEWIRE_REMOTE");
        const auto path = socket.startsWith('/') ? socket : runtime + "/" + socket;
        if (!socket.startsWith('/') && runtime.isEmpty()) {
            publish({}, false);
            return;
        }
        int watch = -1;
        int retries = 0;
        while (!stop) {
            auto *loop = pw_loop_new(nullptr);
            if (!loop)
                break;
            auto *ctx = pw_context_new(loop, nullptr, 0);
            auto *core = ctx ? pw_context_connect(ctx, nullptr, 0) : nullptr;
            Graph graph;
            graph.destroy = pw_proxy_destroy;
            if (core) {
                pw_core_add_listener(core, &graph.coreListener, &graph.coreEvents, &graph);
                graph.registry = pw_core_get_registry(core, PW_VERSION_REGISTRY, 0);
            }
            if (graph.registry) {
                pw_registry_add_listener(graph.registry, &graph.registryListener, &graph.registryEvents,
                                         &graph);
                publish({});
                pw_loop_enter(loop);
                dynais::SpectrumStream spectrum(lib, core, graph);
                auto previous = demand.load();
                spectrum.setDemand(previous);
                QVariantList last;
                pollfd fds[] = {{pw_loop_get_fd(loop), POLLIN, 0}, {control, POLLIN, 0}};
                while (!stop && !graph.disconnected) {
                    if (poll(fds, 2, -1) < 0) {
                        if (errno == EINTR)
                            continue;
                        break;
                    }
                    if (stop || (fds[0].revents & (POLLERR | POLLHUP | POLLNVAL)))
                        break;
                    if (fds[0].revents && pw_loop_iterate(loop, 0) < 0)
                        break;
                    uint64_t count;
                    bool mute = fds[1].revents && ::read(control, &count, sizeof(count)) > 0;
                    const auto current = demand.load();
                    if (current != previous) {
                        spectrum.setDemand(current);
                        previous = current;
                    }
                    QVariantList bins;
                    if ((current & 255) && !queued->load() && spectrum.frame(bins)) {
                        queued->store(true);
                        QMetaObject::invokeMethod(ui, [owner = ui, current, bins, pending = queued] {
                            pending->store(false);
                            owner->setSpectrum(current, bins);
                        }, Qt::QueuedConnection);
                    }
                    if (!graph.dirty && !mute) continue;
                    graph.dirty = false;
                    const auto rows = graph.captures(mute ? requested.exchange(0) : 0);
                    if (rows != last) {
                        publish(rows);
                        last = rows;
                    }
                }
                spectrum.setDemand(0);
                spa_hook_remove(&graph.registryListener);
                pw_loop_leave(loop);
                requested.store(0);
                for (auto &[id, o] : graph.objects) {
                    spa_hook_remove(&o.listener);
                    pw_proxy_destroy(o.proxy);
                }
                pw_proxy_destroy(reinterpret_cast<pw_proxy *>(graph.registry));
            }
            if (core) {
                spa_hook_remove(&graph.coreListener);
                pw_core_disconnect(core);
            }
            if (ctx)
                pw_context_destroy(ctx);
            pw_loop_destroy(loop);
            if (stop)
                break;
            publish({}, false);
            // Watch only while disconnected. No retry timer on desktops without PipeWire.
            if (watch < 0) {
                watch = inotify_init1(IN_CLOEXEC | IN_NONBLOCK);
                if (watch < 0 || inotify_add_watch(watch, path.left(path.lastIndexOf('/')).constData(),
                                                   IN_CREATE | IN_MOVED_TO) < 0)
                    break;

            }
            pollfd wait[] = {{watch, POLLIN, 0}, {control, POLLIN, 0}};
            bool reconnect = false;
            while (!stop && !reconnect) {
                // A stale socket can outlive the server. Bound retries, then wait for replacement.
                const int delay = retries < 5 && access(path.constData(), F_OK) == 0
                                      ? 250 << retries : -1;
                const int result = poll(wait, 2, delay);
                if (result == 0) {
                    ++retries;
                    reconnect = true;
                    break;
                }
                if (result < 0) {
                    if (errno == EINTR)
                        continue;
                    break;
                }
                if (wait[0].revents & (POLLERR | POLLHUP | POLLNVAL)) break;
                uint64_t value;
                if (wait[1].revents)
                    (void)::read(control, &value, sizeof(value));
                alignas(inotify_event) char buf[4096];
                auto n = ::read(watch, buf, sizeof(buf));
                for (ssize_t pos = 0; pos < n;) {
                    auto *ev = reinterpret_cast<inotify_event *>(buf + pos);
                    if (ev->mask & IN_IGNORED) { reconnect = false; break; }
                    if (ev->len && path.endsWith(QByteArray("/") + ev->name)) {
                        retries = 0;
                        reconnect = true;
                    }
                    pos += sizeof(*ev) + ev->len;
                }
            }
            if (!reconnect)
                break;
        }
        if (watch >= 0)
            ::close(watch);
    }
};
#else
struct PrivacyMonitor::Worker {
    explicit Worker(LiveDesktop *ui) {
        QMetaObject::invokeMethod(ui, [ui] { ui->setStreams({}, false); }, Qt::QueuedConnection);
    }
    void signal(uint64_t) {}
    uint64_t demand = 0;
};
#endif
PrivacyMonitor::PrivacyMonitor(LiveDesktop *ui) : worker(std::make_unique<Worker>(ui)) {}
PrivacyMonitor::~PrivacyMonitor() = default;
void PrivacyMonitor::spectrum(uint64_t value) {
    worker->demand = value;
    worker->signal(0);
}
void PrivacyMonitor::mute(uint64_t token) {
    if (token)
        worker->signal(token);
}
