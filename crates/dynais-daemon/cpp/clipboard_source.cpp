#include "clipboard_source.h"
#include <QBuffer>
#include <QImageReader>
#include <QDeadlineTimer>
#include <QHash>
#include <QCryptographicHash>
#include <poll.h>
#include <sys/eventfd.h>
#include <fcntl.h>
#include <unistd.h>
#include <memory>

ClipboardSource::ClipboardSource(bool wl) : wayland(wl) { cancel = eventfd(0, EFD_CLOEXEC | EFD_NONBLOCK); }
ClipboardSource::~ClipboardSource() {
    stop();
    wait();
    if (cancel >= 0)
        close(cancel);
}
void ClipboardSource::stop() {
    requestInterruption();
    eventfd_t n = 1;
    if (cancel >= 0)
        (void)eventfd_write(cancel, n);
}

QByteArray ClipboardSource::choose(const QList<QByteArray> &offers) {
    if (offers.isEmpty() || offers.size() > 128)
        return {};
    QByteArray best;
    int rank = 99;
    for (const auto &raw : offers) {
        if (raw.isEmpty() || raw.size() > 255)
            return {};
        for (auto ch : raw)
            if (ch < 32 || ch > 126)
                return {};
        auto f = raw.toLower().replace(" ", "");
        for (auto marker :
             {"password", "secret", "sensitive", "confidential", "protected", "transient", "private",
              "keepass", "bitwarden", "1password", "ephemeral", "concealed", "x-dynais-history",
              "ignore", "x-copyq-ignore", "clipboard/ignore", "no-history", "nosave", "do-not-save",
              "protonpass", "enpass", "lastpass", "dashlane", "totp", "otp", "authy", "x-secure",
              "x-kde-klipper", "x-kde-onlyreplaceempty", "x-kde-force-image-copy"})
            if (f.contains(marker))
                return {};
        int score = f == "image/png"                  ? 0
                    : f == "image/jpeg"               ? 1
                    : f == "text/plain;charset=utf-8" ? 2
                    : f == "utf8_string"              ? 3
                    : f == "text/plain"               ? 4
                                                      : 99;
        if (score < rank) {
            best = raw;
            rank = score;
        }
    }
    return best;
}

QByteArray ClipboardSource::encode(const QImage &image) {
    QBuffer buffer;
    if (!buffer.open(QIODevice::WriteOnly) || !image.save(&buffer, "PNG") || buffer.size() > limit)
        return {};
    return buffer.data();
}

QImage ClipboardSource::decodeImage(const QByteArray &bytes, const QByteArray &format) {
    if (bytes.isEmpty() || bytes.size() > limit || (format != "png" && format != "jpeg"))
        return {};
    QBuffer buf;
    buf.setData(bytes);
    buf.open(QIODevice::ReadOnly);
    QImageReader reader(&buf, format);
    reader.setAutoDetectImageFormat(false);
    const auto size = reader.size();
    if (size.isEmpty() || size.width() > 8192 || size.height() > 8192 ||
        qint64(size.width()) * size.height() > maxPixels)
        return {};
    auto image = reader.read();
    if (image.isNull() || image.size() != size || image.sizeInBytes() > maxPixels * 8)
        return {};
    return image;
}

void ClipboardSource::deliver(const QByteArray &mime, const QByteArray &bytes) {
    if (bytes.isEmpty() || bytes.size() > limit || isInterruptionRequested())
        return;
    QString text;
    QByteArray png;
    QSize dimensions(0, 0);
    if (mime.toLower().startsWith("image/")) {
        const auto image = decodeImage(bytes, mime.toLower() == "image/png" ? "png" : "jpeg");
        if (image.isNull()) return;
        dimensions = image.size();
        png = encode(image.convertToFormat(QImage::Format_ARGB32));
        if (png.isEmpty())
            return;
    } else {
        if (bytes.contains('\0') || !bytes.isValidUtf8())
            return;
        text = QString::fromUtf8(bytes);
        if (text.size() > limit / 2)
            return;
    }
    if (!isInterruptionRequested() && slotsFree.tryAcquire())
        emit received(text, png, dimensions, QCryptographicHash::hash(png.isEmpty() ? bytes : png, QCryptographicHash::Sha256));
}

#ifdef DYNAIS_HAVE_OUTPUT_ORDER
#include <wayland-client.h>
#include "ext-data-control.h"
#include "wlr-data-control.h"
namespace {
struct WaylandReader {
    ClipboardSource &source;
    wl_display *display = nullptr;
    wl_registry *registry = nullptr;
    wl_seat *seat = nullptr;
    ext_data_control_manager_v1 *ext = nullptr;
    zwlr_data_control_manager_v1 *wlr = nullptr;
    ext_data_control_device_v1 *ed = nullptr;
    zwlr_data_control_device_v1 *wd = nullptr;
    QHash<void *, QList<QByteArray>> offers;
    void discard(void *o) {
        if (!o || !offers.remove(o)) return;
        if (ed) ext_data_control_offer_v1_destroy(static_cast<ext_data_control_offer_v1 *>(o));
        else zwlr_data_control_offer_v1_destroy(static_cast<zwlr_data_control_offer_v1 *>(o));
    }
    QByteArray mime, data;
    QDeadlineTimer deadline;
    int pipeFd = -1;
    bool done = false, armed = false;

    explicit WaylandReader(ClipboardSource &s) : source(s) {}
    void reset() {
        if (pipeFd >= 0)
            close(pipeFd);
        pipeFd = -1;
        data.clear();
    }
    ~WaylandReader() {
        reset();
        for (auto *o : offers.keys()) discard(o);
        if (ed)
            ext_data_control_device_v1_destroy(ed);
        if (wd)
            zwlr_data_control_device_v1_destroy(wd);
        if (ext)
            ext_data_control_manager_v1_destroy(ext);
        if (wlr)
            zwlr_data_control_manager_v1_destroy(wlr);
        if (seat)
            wl_seat_destroy(seat);
        if (registry)
            wl_registry_destroy(registry);
        if (display)
            wl_display_disconnect(display);
    }
    static void global(void *p, wl_registry *reg, uint32_t id, const char *name, uint32_t version) {
        auto &r = *static_cast<WaylandReader *>(p);
        if (!r.seat && !strcmp(name, "wl_seat"))
            r.seat = static_cast<wl_seat *>(wl_registry_bind(reg, id, &wl_seat_interface, 1));
        if (!r.ext && !strcmp(name, "ext_data_control_manager_v1"))
            r.ext = static_cast<ext_data_control_manager_v1 *>(
                wl_registry_bind(reg, id, &ext_data_control_manager_v1_interface, 1));
        if (!r.wlr && !strcmp(name, "zwlr_data_control_manager_v1"))
            r.wlr = static_cast<zwlr_data_control_manager_v1 *>(
                wl_registry_bind(reg, id, &zwlr_data_control_manager_v1_interface, std::min(2u, version)));
    }
    template <class O> static void offer(void *p, O *o, const char *mime) {
        auto &r = *static_cast<WaylandReader *>(p);
        auto it = r.offers.find(o);
        if (it != r.offers.end() && it->size() < 129)
            it.value() << QByteArray(mime, int(strnlen(mime, 256)));
    }
    template <class O, class Receive> void selection(O *o, Receive receive) {
        reset();
        if (!o || !armed || source.isInterruptionRequested())
            return;
        mime = ClipboardSource::choose(offers.value(o));
        int fds[2];
        if (mime.isEmpty() || pipe2(fds, O_CLOEXEC))
            return;
        pipeFd = fds[0];
        if (fcntl(pipeFd, F_SETFL, O_NONBLOCK) == -1)
            reset();
        else {
            receive(o, mime.constData(), fds[1]);
            deadline = QDeadlineTimer(1800);
        }
        close(fds[1]);
    }
    // ext-data-control and wlr data-control have distinct generated types.
    // Both announce all MIME types before selection. Never consume PRIMARY.
#define LISTEN(P, DEVICE, MANAGER)                                                                           \
    static const P##_offer_v1_listener offerListener = {offer<P##_offer_v1>};                                \
    static const P##_device_v1_listener listener = {                                                         \
        [](void *p, P##_device_v1 *, P##_offer_v1 *o) {                                                      \
            auto &r = *static_cast<WaylandReader *>(p);      \
            if (r.offers.size() >= 64) { P##_offer_v1_destroy(o); return; } \
            r.offers.insert(o, {});                                                \
            P##_offer_v1_add_listener(o, &offerListener, p);                                                 \
        },                                                                                                   \
        [](void *p, P##_device_v1 *, P##_offer_v1 *o) {                                                      \
            static_cast<WaylandReader *>(p)->selection(o, P##_offer_v1_receive);                             \
            if (o)                                                                                           \
                static_cast<WaylandReader *>(p)->discard(o);                                                                     \
        },                                                                                                   \
        [](void *p, P##_device_v1 *) { static_cast<WaylandReader *>(p)->done = true; },                      \
        [](void *p, P##_device_v1 *, P##_offer_v1 *o) {                                                       \
            if (o)                                                                                           \
                static_cast<WaylandReader *>(p)->discard(o);                                                                     \
        }};                                                                                                  \
    DEVICE = P##_manager_v1_get_data_device(MANAGER, seat);                                                  \
    P##_device_v1_add_listener(DEVICE, &listener, this)
    void run() {
        display = wl_display_connect(nullptr);
        if (!display)
            return;
        registry = wl_display_get_registry(display);
        static const wl_registry_listener listener = {global, [](void *, wl_registry *, uint32_t) {}};
        wl_registry_add_listener(registry, &listener, this);
        if (wl_display_roundtrip(display) < 0 || !seat)
            return;
        if (ext) {
            LISTEN(ext_data_control, ed, ext);
        } else if (wlr) {
            LISTEN(zwlr_data_control, wd, wlr);
        } else
            return;
        if (wl_display_roundtrip(display) < 0 || done)
            return;
        armed = true;
        emit source.available();
        while (!done && !source.isInterruptionRequested()) {
            const bool blocked = wl_display_flush(display) < 0;
            if (blocked && errno != EAGAIN)
                break;
            pollfd fds[] = {{source.cancel, POLLIN, 0},
                            {wl_display_get_fd(display), short(POLLIN | (blocked ? POLLOUT : 0)), 0},
                            {pipeFd, POLLIN, 0}};
            const int result = poll(fds, 3, pipeFd < 0 ? -1 : int(deadline.remainingTime()));
            if (result < 0 && errno == EINTR)
                continue;
            if (result < 0 || fds[0].revents || (fds[1].revents & (POLLERR | POLLHUP)))
                break;
            if (fds[1].revents & POLLIN) {
                if (wl_display_dispatch(display) < 0)
                    break;
                continue; // owner changes invalidate the old descriptor
            }
            if (pipeFd < 0)
                continue;
            if (deadline.hasExpired()) {
                reset();
                continue;
            }
            if (!fds[2].revents)
                continue;
            char buf[65536];
            const auto n = read(pipeFd, buf, sizeof buf);
            if (n < 0 && (errno == EAGAIN || errno == EINTR))
                continue;
            if (n > 0 && data.size() + n <= ClipboardSource::limit)
                data.append(buf, n);
            else {
                if (!n)
                    source.deliver(mime, data);
                reset();
            }
        }
    }
#undef LISTEN
};
} // namespace
#endif

#ifdef DYNAIS_CLIP_X11
#include <xcb/xfixes.h>
#include <xcb/xcb.h>
namespace {
template <typename T> auto owned(T *p) { return std::unique_ptr<T, decltype(&free)>(p, &free); }
void readX11(ClipboardSource &source) {
    int screen = 0;
    std::unique_ptr<xcb_connection_t, decltype(&xcb_disconnect)> connection(xcb_connect(nullptr, &screen),
                                                                            &xcb_disconnect);
    auto *c = connection.get();
    if (!c || xcb_connection_has_error(c))
        return;
    auto *ext = xcb_get_extension_data(c, &xcb_xfixes_id);
    if (!ext || !ext->present ||
        !owned(xcb_xfixes_query_version_reply(c, xcb_xfixes_query_version(c, 2, 0), nullptr)))
        return;
    auto roots = xcb_setup_roots_iterator(xcb_get_setup(c));
    while (screen-- > 0 && roots.rem)
        xcb_screen_next(&roots);
    if (!roots.rem)
        return;
    auto atom = [c](const char *s) {
        auto r = owned(xcb_intern_atom_reply(c, xcb_intern_atom(c, 0, strlen(s), s), nullptr));
        return r ? r->atom : 0u;
    };
    const auto selection = atom("CLIPBOARD"), targets = atom("TARGETS"), prop = atom("_DYNAIS_CLIP"),
               incr = atom("INCR");
    if (!selection || !targets || !prop || !incr)
        return;
    const auto window = xcb_generate_id(c);
    uint32_t mask = XCB_EVENT_MASK_PROPERTY_CHANGE;
    xcb_create_window(c, XCB_COPY_FROM_PARENT, window, roots.data->root, 0, 0, 1, 1, 0,
                      XCB_WINDOW_CLASS_INPUT_OUTPUT, XCB_COPY_FROM_PARENT, XCB_CW_EVENT_MASK, &mask);
    xcb_xfixes_select_selection_input(c, window, selection, 7);
    xcb_flush(c);
    emit source.available();
    xcb_window_t owner = 0;
    xcb_timestamp_t stamp = 0;
    xcb_atom_t type = 0;
    QByteArray mime, data;
    bool chunks = false;
    QDeadlineTimer deadline;
    auto sameOwner = [&] {
        auto reply = owned(xcb_get_selection_owner_reply(c, xcb_get_selection_owner(c, selection), nullptr));
        return owner && reply && reply->owner == owner;
    };
    auto reset = [&] {
        type = 0;
        chunks = false;
        data.clear();
    };
    auto convert = [&](xcb_atom_t a) {
        type = a;
        xcb_convert_selection(c, window, selection, type, prop, stamp);
        xcb_flush(c);
    };
    while (!source.isInterruptionRequested() && !xcb_connection_has_error(c)) {
        if (type && deadline.hasExpired())
            reset();
        auto ev = owned(xcb_poll_for_event(c));
        if (!ev) {
            pollfd fds[] = {{source.cancel, POLLIN, 0}, {xcb_get_file_descriptor(c), POLLIN, 0}};
            int status = poll(fds, 2, type ? int(deadline.remainingTime()) : -1);
            if (status < 0 && errno == EINTR)
                continue;
            if (status < 0 || fds[0].revents)
                break;
            continue;
        }
        const auto code = ev->response_type & 127;
        if (code == ext->first_event + XCB_XFIXES_SELECTION_NOTIFY && !(ev->response_type & 128)) {
            auto *e = reinterpret_cast<xcb_xfixes_selection_notify_event_t *>(ev.get());
            if (e->selection != selection)
                continue;
            reset();
            owner = e->owner;
            stamp = e->selection_timestamp;
            if (owner) {
                deadline = QDeadlineTimer(1800);
                convert(targets);
            }
            continue;
        }
        if (!type)
            continue;
        if (!chunks && code == XCB_SELECTION_NOTIFY) {
            auto *e = reinterpret_cast<xcb_selection_notify_event_t *>(ev.get());
            if (e->requestor != window || e->selection != selection || e->target != type ||
                e->property != prop || e->time != stamp)
                continue;
        } else if (chunks && code == XCB_PROPERTY_NOTIFY) {
            auto *e = reinterpret_cast<xcb_property_notify_event_t *>(ev.get());
            if (e->window != window || e->atom != prop || e->state != XCB_PROPERTY_NEW_VALUE)
                continue;
        } else
            continue;
        auto value =
            owned(xcb_get_property_reply(c,
                                         xcb_get_property(c, 1, window, prop, XCB_ATOM_ANY, 0,
                                                          type == targets ? 128 : ClipboardSource::limit / 4),
                                         nullptr));
        if (!value || value->bytes_after || !sameOwner()) {
            reset();
            continue;
        }
        const int n = xcb_get_property_value_length(value.get());
        auto *buf = static_cast<const char *>(xcb_get_property_value(value.get()));
        if (type == targets) {
            if (value->type != XCB_ATOM_ATOM || value->format != 32 || n <= 0 || n > 512) {
                reset();
                continue;
            }
            QList<QByteArray> offers;
            auto ids = reinterpret_cast<const xcb_atom_t *>(buf);
            QList<xcb_get_atom_name_cookie_t> requests;
            for (int i = 0; i < n / 4; i++)
                requests << xcb_get_atom_name(c, ids[i]);
            for (auto request : requests) {
                auto r = owned(xcb_get_atom_name_reply(c, request, nullptr));
                offers << ((r && r->name_len <= 255)
                               ? QByteArray(xcb_get_atom_name_name(r.get()), r->name_len)
                               : QByteArray());
            }
            mime = ClipboardSource::choose(offers);
            if (!mime.isEmpty() && sameOwner())
                convert(ids[offers.indexOf(mime)]);
            else
                reset();
        } else if (!chunks && value->type == incr && value->format == 32 && n == 4) {
            chunks = true;
        } else if (value->type == type && value->format == 8 && data.size() + n <= ClipboardSource::limit) {
            data.append(buf, n);
            if (!chunks || n == 0) {
                if (sameOwner())
                    source.deliver(mime, data);
                reset();
            }
        } else
            reset();
    }
}
} // namespace
#endif

void ClipboardSource::run() {
    if (cancel < 0 || isInterruptionRequested())
        return;
    if (wayland) {
#ifdef DYNAIS_HAVE_OUTPUT_ORDER
        WaylandReader(*this).run();
#endif
    } else {
#ifdef DYNAIS_CLIP_X11
        readX11(*this);
#endif
    }
}
