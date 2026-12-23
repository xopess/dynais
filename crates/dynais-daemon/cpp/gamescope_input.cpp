#include <cstdint>
#ifdef DYNAIS_HAVE_XLIB
#include <QBuffer>
#include <QByteArray>
#include <QElapsedTimer>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonValue>
#include <QImage>
#include <QLibrary>
#include <QPainter>
#include <QPolygonF>
#include <QRectF>
#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <X11/extensions/Xfixes.h>
#include <algorithm>
#include <optional>
#include <cstdio>
#include <cerrno>
#include <cstdint>
#include <poll.h>
#include <unistd.h>

namespace {
void send(const QJsonArray &message) {
    const auto line = QJsonDocument(message).toJson(QJsonDocument::Compact);
    std::fwrite(line.constData(), 1, line.size(), stdout);
    std::fputc('\n', stdout);
    std::fflush(stdout);
}
}

// Kept in a separate process because an X11 connection or reply can hang.
extern "C" int qt_run_gamescope_input(const char *name, uint32_t gamescopePid) noexcept try {
    QLibrary x11(QStringLiteral("libX11.so.6"));
    if (!x11.load()) return 1;
#define LOAD_X11(fn) const auto fn = reinterpret_cast<decltype(&::fn)>(x11.resolve(#fn)); if (!fn) return 1
    LOAD_X11(XOpenDisplay);
    LOAD_X11(XCloseDisplay);
    LOAD_X11(XSetErrorHandler);
    LOAD_X11(XGetWindowProperty);
    LOAD_X11(XInternAtom);
    LOAD_X11(XFree);
    LOAD_X11(XQueryTree);
    LOAD_X11(XGetWindowAttributes);
    LOAD_X11(XQueryPointer);
    LOAD_X11(XCreateSimpleWindow);
    LOAD_X11(XStoreName);
    LOAD_X11(XSelectInput);
    LOAD_X11(XResizeWindow);
    LOAD_X11(XChangeProperty);
    LOAD_X11(XMapWindow);
    LOAD_X11(XUnmapWindow);
    LOAD_X11(XFlush);
    LOAD_X11(XPending);
    LOAD_X11(XNextEvent);
#undef LOAD_X11
    // A window may disappear between QueryTree and GetProperty.
    XSetErrorHandler([](Display *, XErrorEvent *) { return 0; });
    Display *display = XOpenDisplay(name);
    if (!display) return 1;
    const auto root = DefaultRootWindow(display);
    const auto property = [&](::Window window, Atom atom) {
        if (atom == None) return 0UL;
        Atom type = None;
        int format = 0;
        unsigned long count = 0, tail = 0;
        unsigned char *value = nullptr;
        const int status = XGetWindowProperty(display, window, atom, 0, 1, False, XA_CARDINAL,
            &type, &format, &count, &tail, &value);
        const auto result = status == Success && type == XA_CARDINAL && format == 32 && count && value
            ? *reinterpret_cast<unsigned long *>(value) : 0UL;
        if (value) XFree(value);
        return result;
    };
    if (property(root, XInternAtom(display, "GAMESCOPE_PID", True)) != gamescopePid) {
        XCloseDisplay(display);
        return 1;
    }
    const Atom visible = XInternAtom(display, "GAMESCOPE_CURSOR_VISIBLE_FEEDBACK", False);
    const Atom overlay = XInternAtom(display, "STEAM_OVERLAY", False);
    const Atom input = XInternAtom(display, "STEAM_INPUT_FOCUS", False);
    const Atom opacity = XInternAtom(display, "_NET_WM_WINDOW_OPACITY", False);
    QLibrary fixes(QStringLiteral("libXfixes.so.3"));
    const auto getCursor = reinterpret_cast<decltype(&::XFixesGetCursorImage)>(fixes.resolve("XFixesGetCursorImage"));
    const auto queryFixes = reinterpret_cast<decltype(&::XFixesQueryExtension)>(fixes.resolve("XFixesQueryExtension"));
    int fixesEvent = 0, fixesError = 0;
    const bool hasCursorImage = getCursor && queryFixes && queryFixes(display, &fixesEvent, &fixesError);
    const int screen = DefaultScreen(display);
    XSelectInput(display, root, StructureNotifyMask);
    int width = DisplayWidth(display, screen);
    int height = DisplayHeight(display, screen);
    XWindowAttributes initial{};
    if (XGetWindowAttributes(display, root, &initial)) {
        width = initial.width;
        height = initial.height;
    }
    QSizeF host;
    // All input, including hit testing, is expressed in the same normalized
    // host coordinates. Keep the root size live when the game changes modes.
    const auto project = [&](int x, int y) -> QPointF {
        if (host.isEmpty()) return {double(x) / width, double(y) / height};
        const double fit = std::min(host.width() / width, host.height() / height);
        return {0.5 + (x - width / 2.0) * fit / host.width(),
                0.5 + (y - height / 2.0) * fit / host.height()};
    };
    const auto window = XCreateSimpleWindow(display, root, 0, 0, width, height, 0, 0, 0);
    XStoreName(display, window, "DynaIS Gamescope input");
    XSelectInput(display, window, ButtonPressMask | ButtonReleaseMask | PointerMotionMask | LeaveWindowMask);
    const auto setProperty = [&](Atom atom, unsigned long value) {
        XChangeProperty(display, window, atom, XA_CARDINAL, 32, PropModeReplace,
            reinterpret_cast<unsigned char *>(&value), 1);
    };
    // The host draws the island. Gamescope only routes mouse events to this window.
    setProperty(opacity, 0);
    const auto overlayOwnsInput = [&]() {
        ::Window reportedRoot, parent, *children = nullptr;
        unsigned int count = 0;
        if (!XQueryTree(display, root, &reportedRoot, &parent, &children, &count)) return true;
        bool busy = false;
        for (unsigned int i = 0; i < count && !busy; ++i) {
            if (children[i] != window && property(children[i], overlay) != 0
                && property(children[i], input) != 0) {
                XWindowAttributes attributes;
                busy = XGetWindowAttributes(display, children[i], &attributes)
                    && attributes.map_state == IsViewable;
            }
        }
        if (children) XFree(children);
        return busy;
    };
    bool active = false;
    QElapsedTimer clock;
    clock.start();
    qint64 lastHeartbeat = 0;
    qint64 lastVisible = 0;
    qint64 nextProbe = 0;
    qint64 nextOverlayCheck = 0;
    const auto cursorImage = [&](int &hotX, int &hotY) {
        QImage image;
        // Sample before moving focus. Gamescope hides the cursor during the handoff.
        if (hasCursorImage) {
            if (auto *cursor = getCursor(display)) {
                if (cursor->pixels && cursor->width > 0 && cursor->width <= 256
                    && cursor->height > 0 && cursor->height <= 256) {
                    image = QImage(cursor->width, cursor->height, QImage::Format_ARGB32_Premultiplied);
                    bool opaque = false;
                    for (int y = 0; y < image.height(); ++y) {
                        auto *row = reinterpret_cast<QRgb *>(image.scanLine(y));
                        for (int x = 0; x < image.width(); ++x) {
                            row[x] = QRgb(cursor->pixels[y * image.width() + x]);
                            opaque |= qAlpha(row[x]) > 0;
                        }
                    }
                    if (!opaque) image = QImage();
                    hotX = cursor->xhot;
                    hotY = cursor->yhot;
                }
                XFree(cursor);
            }
        }
        if (image.isNull()) {
            image = QImage(20, 25, QImage::Format_ARGB32_Premultiplied);
            image.fill(Qt::transparent);
            QPainter painter(&image);
            painter.setRenderHint(QPainter::Antialiasing);
            painter.setPen(QPen(Qt::black, 1.5, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
            painter.setBrush(Qt::white);
            painter.drawPolygon(QPolygonF{{1.5, 1.5}, {18.5, 16}, {11, 16}, {14, 22},
                {10, 24}, {7, 17}, {1.5, 22}});
            hotX = 1;
            hotY = 1;
        }
        QByteArray png;
        QBuffer buffer(&png);
        buffer.open(QIODevice::WriteOnly);
        image.save(&buffer, "PNG");
        return QString::fromLatin1(png.toBase64());
    };
    const auto capture = [&](bool enabled, int x = 0, int y = 0) {
        int hotX = 0, hotY = 0;
        const auto image = enabled ? cursorImage(hotX, hotY) : QString();
        active = enabled;
        setProperty(overlay, enabled ? 1 : 0);
        setProperty(input, enabled ? 2 : 0); // Gamescope mode 2 preserves game keyboard focus.
        if (enabled) XMapWindow(display, window);
        else XUnmapWindow(display, window);
        XFlush(display);
        lastVisible = clock.elapsed();
        if (enabled) {
            const auto pos = project(x, y);
            send(QJsonArray{QStringLiteral("capture"), pos.x(), pos.y(), hotX, hotY, image});
        } else {
            send(QJsonArray{QStringLiteral("captureEnded")});
        }
    };
    QByteArray commands;
    QRectF region;
    struct pollfd fds[] = {{STDIN_FILENO, POLLIN, 0}, {ConnectionNumber(display), POLLIN, 0}};
    std::optional<XMotionEvent> pendingMove;
    qint64 lastMove = -16;
    const auto flushMove = [&] {
        if (!pendingMove) return;
        const auto &event = *pendingMove;
        const auto pos = project(event.x_root, event.y_root);
        send(QJsonArray{QStringLiteral("move"), pos.x(), pos.y(), int(event.state)});
        pendingMove.reset();
        lastMove = clock.elapsed();
    };
    for (;;) {
        int timeout = region.isEmpty() && !active
            ? int(std::clamp<qint64>(250 - (clock.elapsed() - lastHeartbeat), 0, 250)) : 20;
        if (pendingMove) timeout = std::min(timeout, int(std::max<qint64>(0, lastMove + 16 - clock.elapsed())));
        if (poll(fds, 2, timeout) < 0 && errno != EINTR) break;
        if (fds[0].revents & (POLLIN | POLLHUP)) {
            char buffer[1024];
            const auto size = read(STDIN_FILENO, buffer, sizeof(buffer));
            if (size <= 0) break;
            commands.append(buffer, size);
            qsizetype newline;
            while ((newline = commands.indexOf('\n')) >= 0) {
                const auto values = QJsonDocument::fromJson(commands.left(newline)).array();
                commands.remove(0, newline + 1);
                region = QRectF();
                if (values.size() == 4 || values.size() == 6) {
                    const QSizeF next = values.size() == 6
                        ? QSizeF(values[4].toDouble(), values[5].toDouble()) : QSizeF();
                    if (next != host) {
                        pendingMove.reset();
                        if (active) capture(false);
                        host = next;
                    }
                    region = QRectF(values[0].toDouble(), values[1].toDouble(),
                                    values[2].toDouble(), values[3].toDouble());
                }
            }
            if (commands.size() > 1024) break;
        }
        while (XPending(display)) {
            XEvent event;
            XNextEvent(display, &event);
            if (event.type == ConfigureNotify && event.xconfigure.window == root) {
                const auto &cfg = event.xconfigure;
                if (cfg.width > 0 && cfg.height > 0 && (cfg.width != width || cfg.height != height)) {
                    pendingMove.reset();
                    if (active) capture(false);
                    width = cfg.width;
                    height = cfg.height;
                    XResizeWindow(display, window, width, height);
                    XFlush(display);
                    nextProbe = 0;
                }
                continue;
            }
            if (!active) continue;
            if (event.type == MotionNotify) {
                pendingMove = event.xmotion;
            } else if (event.type == ButtonPress || event.type == ButtonRelease) {
                flushMove();
                const auto pos = project(event.xbutton.x_root, event.xbutton.y_root);
                send(QJsonArray{event.type == ButtonPress ? QStringLiteral("press") : QStringLiteral("release"),
                    pos.x(), pos.y(),
                    int(event.xbutton.state), int(event.xbutton.button)});
            }
        }
        const auto now = clock.elapsed();
        if (now - lastMove >= 16) flushMove();
        if (now - lastHeartbeat >= 250) {
            send(QJsonArray{QStringLiteral("heartbeat")});
            lastHeartbeat = now;
        }
        if (region.isEmpty()) {
            if (active) { flushMove(); capture(false); }
            continue;
        }
        if (now < nextProbe) continue;
        nextProbe = now + 20;
        ::Window reportedRoot, child;
        int x, y, localX, localY;
        unsigned int mask;
        if (!XQueryPointer(display, root, &reportedRoot, &child, &x, &y, &localX, &localY, &mask)) {
            if (active) { flushMove(); capture(false); }
            continue;
        }
        const bool inside = region.contains(project(x, y));
        const bool buttonsHeld = mask & (Button1Mask | Button2Mask | Button3Mask);
        const bool cursorVisible = property(root, visible) == 1;
        if (cursorVisible) lastVisible = now;
        if (active) {
            // Gamescope hides its cursor briefly when changing mouse focus.
            bool overlayBusy = false;
            if (now >= nextOverlayCheck) {
                nextOverlayCheck = now + 250;
                overlayBusy = overlayOwnsInput();
            }
            if (overlayBusy || (!buttonsHeld && (!inside || now - lastVisible > 1250))) { flushMove(); capture(false); }
        } else if (inside && cursorVisible && !buttonsHeld && !overlayOwnsInput()) {
            capture(true, x, y);
        }
    }
    XCloseDisplay(display);
    return 0;
}

catch (...) { return 1; }
#else
extern "C" int qt_run_gamescope_input(const char *, uint32_t) noexcept { return 1; }
#endif
