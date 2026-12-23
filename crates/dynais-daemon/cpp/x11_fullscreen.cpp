// Worker-owned X connection. No Qt window access or event queue sharing.
#include <cstdint>
#ifdef DYNAIS_HAVE_XCB
#include <QLibrary>
#include <QByteArray>
#include <xcb/xcb.h>
#include <algorithm>
#include <cstdlib>
#include <cstring>
#include <memory>
#include <cerrno>
#include <poll.h>
#endif

extern "C" void qt_focus_point(int, int, bool) noexcept;
using Report = void (*)(void *, bool, const char *, uint32_t);
extern "C" bool qt_watch_x11_fullscreen(int stop, void *ctx, Report report) noexcept try {
#ifdef DYNAIS_HAVE_XCB
    if (!report || !ctx) return false;
    QLibrary library(QStringLiteral("libxcb.so.1"));
    if (!library.load()) return false;
#define LOAD(fn) const auto fn = reinterpret_cast<decltype(&::fn)>(library.resolve(#fn)); if (!fn) return false
    LOAD(xcb_connect);
    LOAD(xcb_disconnect);
    LOAD(xcb_connection_has_error);
    LOAD(xcb_get_file_descriptor);
    LOAD(xcb_get_setup);
    LOAD(xcb_setup_roots_iterator);
    LOAD(xcb_screen_next);
    LOAD(xcb_intern_atom);
    LOAD(xcb_intern_atom_reply);
    LOAD(xcb_change_window_attributes);
    LOAD(xcb_get_property);
    LOAD(xcb_get_property_reply);
    LOAD(xcb_get_property_value);
    LOAD(xcb_get_property_value_length);
    LOAD(xcb_poll_for_event);
    LOAD(xcb_get_geometry);
    LOAD(xcb_get_geometry_reply);
    LOAD(xcb_translate_coordinates);
    LOAD(xcb_translate_coordinates_reply);
#undef LOAD
    int index = 0;
    std::unique_ptr<xcb_connection_t, decltype(xcb_disconnect)> connection(xcb_connect(nullptr, &index), xcb_disconnect);
    auto *c = connection.get();
    if (!c || xcb_connection_has_error(c)) return false;
    auto screens = xcb_setup_roots_iterator(xcb_get_setup(c));
    while (index-- > 0 && screens.rem) xcb_screen_next(&screens);
    if (!screens.rem) return false;
    const auto root = screens.data->root;
    const auto atom = [&](const char *name) -> xcb_atom_t {
        const auto cookie = xcb_intern_atom(c, false, std::strlen(name), name);
        std::unique_ptr<xcb_intern_atom_reply_t, decltype(&free)> rep(xcb_intern_atom_reply(c, cookie, nullptr), free);
        return rep ? rep->atom : 0;
    };
    const auto active = atom("_NET_ACTIVE_WINDOW");
    const auto state = atom("_NET_WM_STATE");
    const auto fs = atom("_NET_WM_STATE_FULLSCREEN");
    const auto pid = atom("_NET_WM_PID");
    if (!active || !state || !fs || !pid) return false;
    const auto observe = [&](xcb_window_t window, uint32_t mask) {
        xcb_change_window_attributes(c, window, XCB_CW_EVENT_MASK, &mask);
    };
    const auto property = [&](xcb_window_t window, xcb_atom_t key, xcb_atom_t type) {
        const auto cookie = xcb_get_property(c, false, window, key, type, 0, 1024);
        std::unique_ptr<xcb_get_property_reply_t, decltype(&free)> rep(xcb_get_property_reply(c, cookie, nullptr), free);
        if (!rep || rep->type != type || rep->format != (type == XCB_ATOM_STRING ? 8 : 32)) return QByteArray();
        return QByteArray(static_cast<const char *>(xcb_get_property_value(rep.get())),
                          xcb_get_property_value_length(rep.get()));
    };
    const auto word = [](const QByteArray &bytes, qsizetype at = 0) {
        uint32_t value = 0;
        if (at + 4 <= bytes.size()) std::memcpy(&value, bytes.constData() + at, 4);
        return value;
    };
    observe(root, XCB_EVENT_MASK_PROPERTY_CHANGE);
    xcb_window_t window = 0;
    bool refresh = true;
    pollfd fds[] = {{xcb_get_file_descriptor(c), POLLIN, 0}, {stop, POLLIN, 0}};
    while (!xcb_connection_has_error(c)) {
        if (refresh) {
            const auto current = word(property(root, active, XCB_ATOM_WINDOW));
            if (window != current) {
                if (window) observe(window, 0);
                window = current;
                if (window) observe(window, XCB_EVENT_MASK_PROPERTY_CHANGE | XCB_EVENT_MASK_STRUCTURE_NOTIFY);
            }
            if (window) {
                const auto geomCookie = xcb_get_geometry(c, window);
                const auto posCookie = xcb_translate_coordinates(c, window, root, 0, 0);
                std::unique_ptr<xcb_get_geometry_reply_t, decltype(&free)> geometry(
                    xcb_get_geometry_reply(c, geomCookie, nullptr), free);
                std::unique_ptr<xcb_translate_coordinates_reply_t, decltype(&free)> pos(
                    xcb_translate_coordinates_reply(c, posCookie, nullptr), free);
                if (pos && geometry && pos->same_screen)
                    qt_focus_point(pos->dst_x + geometry->width/2, pos->dst_y + geometry->height/2, true);
            }
            const auto flags = window ? property(window, state, XCB_ATOM_ATOM) : QByteArray();
            bool fullscreen = false;
            for (qsizetype i = 0; i + 4 <= flags.size(); i += 4) fullscreen |= word(flags, i) == fs;
            auto name = fullscreen ? property(window, XCB_ATOM_WM_CLASS, XCB_ATOM_STRING) : QByteArray();
            name.replace('\0', ' ');
            report(ctx, fullscreen, name.constData(), fullscreen ? word(property(window, pid, XCB_ATOM_CARDINAL)) : 0);
            refresh = false;
        }
        while (auto *event = xcb_poll_for_event(c)) {
            const int type = event->response_type & 127;
            if (type == XCB_PROPERTY_NOTIFY) {
                const auto *p = reinterpret_cast<xcb_property_notify_event_t *>(event);
                refresh |= (p->window == root && p->atom == active)
                    || (p->window == window && (p->atom == state || p->atom == pid || p->atom == XCB_ATOM_WM_CLASS));
            } else if (type == XCB_CONFIGURE_NOTIFY) {
                refresh |= reinterpret_cast<xcb_configure_notify_event_t *>(event)->window == window;
            } else if (type == XCB_DESTROY_NOTIFY) {
                refresh |= reinterpret_cast<xcb_destroy_notify_event_t *>(event)->window == window;
            }
            free(event);
        }
        if (refresh) continue;
        if (poll(fds, 2, -1) < 0) {
            if (errno == EINTR) continue;
            break;
        }
        if (fds[1].revents || !(fds[0].revents & POLLIN)) break;
    }
    return true;
#else
    return false;
#endif
} catch (...) { return false; }
