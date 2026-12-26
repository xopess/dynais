#include "productivity.h"
#include "clipboard_source.h"
#include "bridge_shim.h"
#include "live_desktop.h"
#include <QClipboard>
#include <QColor>
#include <QCryptographicHash>
#include <QBuffer>
#include <QImageReader>
#include <QMimeData>
#include <QFutureWatcher>
#include <QtConcurrentRun>
#include <QStandardPaths>
#include <QDir>
#include <QDataStream>
#include <QGuiApplication>
#include <QFile>
#include <fcntl.h>
#include <unistd.h>
#include <sys/stat.h>

namespace {
constexpr int maxBytes = ClipboardSource::limit;
constexpr int maxItems = 50;
constexpr int diskLimit = 32 * 1024 * 1024;
struct Directory {
    int fd = -1;
    explicit Directory(bool create) {
        const auto root = QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation);
        if (!root.startsWith('/') || (create && !QDir().mkpath(root)))
            return;
        int parent = open(QFile::encodeName(root).constData(), O_DIRECTORY | O_CLOEXEC | O_RDONLY);
        if (parent < 0)
            return;
        for (const char *part : {"dynais", "clipboard"}) {
            if (create)
                (void)mkdirat(parent, part, 0700);
            const int next = openat(parent, part, O_NOFOLLOW | O_DIRECTORY | O_CLOEXEC | O_RDONLY);
            close(parent);
            if (next < 0)
                return;
            struct stat st{};
            if (fstat(next, &st) || st.st_uid != getuid() || (st.st_mode & 0022)) {
                close(next);
                return;
            }
            parent = next;
        }
        if (fchmod(parent, 0700)) {
            close(parent);
            return;
        }
        fd = parent;
    }
    ~Directory() {
        if (fd >= 0)
            close(fd);
    }
};
QList<Clip> loadClips() {
    Directory dir(false);
    if (dir.fd < 0)
        return {};
    int fd = openat(dir.fd, "history", O_NOFOLLOW | O_CLOEXEC | O_RDONLY | O_NONBLOCK);
    if (fd < 0)
        return {};
    struct stat st{};
    QFile f;
    if (fstat(fd, &st) || !S_ISREG(st.st_mode) || st.st_nlink != 1 || st.st_uid != getuid() ||
        (st.st_mode & 077) || st.st_size > diskLimit ||
        !f.open(fd, QIODevice::ReadOnly, QFileDevice::AutoCloseHandle)) {
        close(fd);
        return {};
    }
    const auto magic = f.read(4);
    if (magic != "DCH1" && magic != "DCH2")
        return {};
    QDataStream in(&f);
    QList<Clip> out;
    qsizetype used = 0;
    while (!in.atEnd()) {
        quint32 width = 0, height = 0, n = 0;
        quint8 pin = 0;
        in >> pin >> width >> height >> n;
        if (out.size() > maxItems || pin > 1 || width > 8192 || height > 8192 || !n || n > maxBytes)
            return {};
        auto bytes = f.read(n);
        if (bytes.size() != n)
            return {};
        Clip item;
        item.pinned = pin;
        if (width || height) {
            if (!width || !height || width * height > ClipboardSource::maxPixels)
                return {};
            item.dimensions = QSize(width, height);
            if (magic == "DCH1") {
                if (width * height * 4 != n) return {};
                item.png = ClipboardSource::encode(QImage(reinterpret_cast<const uchar *>(bytes.constData()),
                                                          width, height, QImage::Format_ARGB32));
            } else {
                QBuffer buffer(&bytes);
                if (!buffer.open(QIODevice::ReadOnly)) return {};
                QImageReader reader(&buffer, "png");
                reader.setAutoDetectImageFormat(false);
                if (reader.size() != item.dimensions || reader.read().size() != item.dimensions) return {};
                item.png = bytes;
            }
        } else {
            if (bytes.contains('\0') || !bytes.isValidUtf8())
                return {};
            item.text = QString::fromUtf8(bytes);
        }
        item.digest = QCryptographicHash::hash(item.png.isEmpty() ? bytes : item.png, QCryptographicHash::Sha256);
        used += item.size();
        if (!item.size() || used > 2 * maxBytes)
            return {};
        out << item;
    }
    return out;
}
void storeClips(const QList<Clip> &entries) {
    Directory dir(!entries.isEmpty());
    if (dir.fd < 0)
        return;
    unlinkat(dir.fd, ".write", 0);
    if (entries.isEmpty()) {
        unlinkat(dir.fd, "history", 0);
        return;
    }
    const int fd = openat(dir.fd, ".write", O_CLOEXEC | O_NOFOLLOW | O_WRONLY | O_CREAT | O_EXCL, 0600);
    if (fd < 0)
        return;
    QFile f;
    if (!f.open(fd, QIODevice::WriteOnly, QFileDevice::AutoCloseHandle)) {
        close(fd);
        unlinkat(dir.fd, ".write", 0);
        return;
    }
    QDataStream out(&f);
    out.writeRawData("DCH2", 4);
    for (const auto &e : entries) {
        const auto bytes = e.png.isEmpty() ? e.text.toUtf8() : e.png;
        out << quint8(e.pinned) << quint32(e.dimensions.width()) << quint32(e.dimensions.height()) << quint32(bytes.size());
        out.writeRawData(bytes.constData(), bytes.size());
    }
    if (out.status() != QDataStream::Ok || f.pos() > diskLimit || !f.flush() || fsync(fd) ||
        renameat(dir.fd, ".write", dir.fd, "history"))
        unlinkat(dir.fd, ".write", 0);
}
} // namespace

ClipboardHistory::ClipboardHistory(DynaisQtBridge &b, LiveDesktop &l) : bridge(b), live(l) {
    disk.setMaxThreadCount(1);
    connect(&bridge, &DynaisQtBridge::configChanged, this, &ClipboardHistory::configure);
    connect(&live, &LiveDesktop::exposureChanged, this, &ClipboardHistory::monitor);
    connect(&bridge, &DynaisQtBridge::stateChanged, this, &ClipboardHistory::monitor);
    configure();
}
ClipboardHistory::~ClipboardHistory() {
    for (auto *reader : findChildren<ClipboardSource *>())
        reader->stop();
    if (pending)
        disk.start([items = persist ? entries : QList<Clip>()] { storeClips(items); });
    disk.waitForDone();
}
void ClipboardHistory::configure() {
    const bool on = bridge.clipboardHistory(), keep = on && bridge.clipboardPersist();
    if (enabled == on && persist == keep)
        return;
    const bool opening = on && !enabled;
    const bool remove = persist && !keep;
    enabled = on;
    persist = keep;
    ++generation;
    loading = false;
    if (!enabled) {
        stopped = false;
        entries.clear();
    }
    if (opening && keep) {
        loading = true;
        auto *job = new QFutureWatcher<QList<Clip>>(this);
        connect(job, &QFutureWatcherBase::finished, this, [this, job, ticket = generation] {
            job->deleteLater();
            if (ticket != generation)
                return;
            entries = job->result();
            for (auto &e : entries)
                e.id = ++nextId;
            loading = false;
            monitor();
            ++version;
            emit changed();
        });
        job->setFuture(QtConcurrent::run(&disk, loadClips));
    } else if (remove || keep)
        save();
    monitor();
    ++version;
    emit changed();
}
void ClipboardHistory::monitor() {
    const bool active = enabled && !loading && !stopped && live.lockKnown() && !live.isLocked() &&
                        bridge.mode() != "sudo_prompt";
    if (live.isLocked() || !enabled) {
        ++probe;
        pasteTarget.clear();
    }
    if (active == bool(capture))
        return;
    ready = false;
    if (capture) {
        auto *old = capture.data();
        capture = nullptr;
        old->stop();
        if (old->isFinished())
            old->deleteLater();
    } else {
        const auto platform = QGuiApplication::platformName();
        if (platform != "xcb" && !platform.startsWith("wayland"))
            return;
        auto *reader = new ClipboardSource(platform.startsWith("wayland"));
        reader->setParent(this);
        capture = reader;
        connect(reader, &ClipboardSource::available, this, [this, reader] {
            if (capture == reader) {
                ready = true;
                emit changed();
            }
        });
        connect(reader, &ClipboardSource::received, this,
                [this, reader](const QString &text, const QByteArray &png, QSize size, const QByteArray &digest) {
                    if (capture == reader && !live.isLocked())
                        insert({text, png, size, digest});
                    reader->consumed();
                });
        connect(reader, &QThread::finished, this, [this, reader] {
            if (capture == reader) {
                ready = false;
                emit changed();
            }
            // A failed backend stays dormant until the next explicit state change.
            else
                reader->deleteLater();
        });
        reader->start();
    }
    ++version;
    emit changed();
}

void ClipboardHistory::save() {
    if (writing) {
        pending = true;
        return;
    }
    writing = true;
    auto *job = new QFutureWatcher<void>(this);
    connect(job, &QFutureWatcherBase::finished, this, [this, job] {
        job->deleteLater();
        writing = false;
        if (pending) {
            pending = false;
            save();
        }
    });
    job->setFuture(QtConcurrent::run(&disk, storeClips, persist ? entries : QList<Clip>()));
}
void ClipboardHistory::update() {
    if (persist)
        save();
    ++version;
    emit changed();
}
void ClipboardHistory::insert(Clip item) {
    if (!item.size() || item.size() > maxBytes)
        return;
    qsizetype used = item.size();
    auto result = entries;
    for (int i = result.size() - 1; i >= 0; --i) {
        const auto &e = result.at(i);
        if (e.png.isEmpty() == item.png.isEmpty() && e.digest == item.digest) {
            item.pinned = e.pinned;
            result.removeAt(i);
        } else
            used += e.size();
    }
    for (int i = result.size() - 1; i >= 0 && (used > maxBytes || result.size() >= maxItems); --i) {
        if (!result.at(i).pinned) {
            used -= result.at(i).size();
            result.removeAt(i);
        }
    }
    // Keep one transient slot beyond a full pinned quota. Never discard a pin.
    if (used > 2 * maxBytes || result.size() > maxItems)
        return;
    item.id = ++nextId;
    result.prepend(item);
    entries = result;
    update();
}
void ClipboardHistory::clear() {
    ++generation;
    loading = false;
    if (capture) {
        auto *old = capture.data();
        capture = nullptr;
        old->stop();
        if (old->isFinished())
            old->deleteLater();
    }
    entries.clear();
    monitor();
    update();
}
void ClipboardHistory::togglePause() {
    if (enabled) {
        stopped = !stopped;
        monitor();
    }
}
QString ClipboardHistory::editableText(quint64 id) const {
    if (!enabled || !live.lockKnown() || !live.exposed() || bridge.mode() == "sudo_prompt")
        return {};
    for (const auto &e : entries)
        if (e.id == id && e.png.isEmpty() && e.text.size() <= 32768)
            return e.text;
    return {};
}

bool ClipboardHistory::copyEdited(quint64 id, const QString &text) {
    // Recheck the original item and consent after the editor has been open.
    if (text.isEmpty() || text.size() > 32768 || editableText(id).isEmpty())
        return false;
    auto *mime = new QMimeData;
    mime->setData("application/x-dynais-history", "1");
    mime->setText(text);
    QGuiApplication::clipboard()->setMimeData(mime);
    return true;
}

QVariantList ClipboardHistory::search(const QString &query, const QString &filter) const {
    QVariantList out;
    if (live.isLocked() || !enabled || bridge.mode() == "sudo_prompt")
        return out;
    for (bool pinned : {true, false})
        for (const auto &e : entries) {
            if (e.pinned != pinned || (!query.isEmpty() && !e.text.contains(query, Qt::CaseInsensitive)))
                continue;
            const auto shortText = QStringView(e.text).trimmed();
            const bool image = !e.png.isEmpty();
            bool url = false;
            if (!image && shortText.size() <= 4096 &&
                (shortText.startsWith(u"https://", Qt::CaseInsensitive) ||
                 shortText.startsWith(u"http://", Qt::CaseInsensitive))) {
                const QUrl link(shortText.toString(), QUrl::StrictMode);
                url = link.isValid() && !link.host().isEmpty();
            }
            const QString kind = image ? QStringLiteral("image") : url ? QStringLiteral("url") : QStringLiteral("text");
            if (!filter.isEmpty() && filter != kind)
                continue;
            QString color;
            if ((shortText.size() == 4 || shortText.size() == 7) && shortText.startsWith(u'#')) {
                const auto candidate = QColor(shortText.toString());
                if (candidate.isValid()) color = candidate.name();
            }
            const auto preview =
                e.png.isEmpty() ? e.text.left(120).simplified()
                                 : QStringLiteral("▧  %1 × %2").arg(e.dimensions.width()).arg(e.dimensions.height());
            out << QVariantMap{{"id", e.id}, {"preview", preview}, {"pinned", e.pinned},
                               {"kind", kind}, {"color", color}, {"editable", !image && e.text.size() <= 32768}};
        }
    return out;
}
void ClipboardHistory::pin(quint64 id) {
    if (live.isLocked())
        return;
    for (auto &e : entries)
        if (e.id == id) {
            if (!e.pinned) {
                qsizetype pinnedBytes = e.size();
                int count = 1;
                for (const auto &other : std::as_const(entries))
                    if (other.pinned) { pinnedBytes += other.size(); ++count; }
                if (count > maxItems || pinnedBytes > maxBytes) return;
            }
            e.pinned = !e.pinned;
            update();
            return;
        }
}
void ClipboardHistory::restore(quint64 id) {
    if (live.isLocked() || !enabled || bridge.mode() == "sudo_prompt")
        return;
    for (const auto &e : entries)
        if (e.id == id) {
            auto *mime = new QMimeData;
            mime->setData("application/x-dynais-history", "1");
            if (e.png.isEmpty())
                mime->setText(e.text);
            else
                mime->setData("image/png", e.png);
            QGuiApplication::clipboard()->setMimeData(mime);
            return;
        }
}

#ifdef DYNAIS_HAVE_XCB
#include <xcb/xcb.h>
#include <QDBusConnection>
#include <QDBusArgument>
#include <QDBusReply>
#include <QRegularExpression>
namespace {
// A Wayland client cannot identify the previous focus owner. X11 can
// advertise an existing, parameterless GTK window action. Never synthesize
// keyboard input or activate a window in order to paste.
QVariantMap focusedAction() {
    int index = 0;
    std::unique_ptr<xcb_connection_t, decltype(&xcb_disconnect)> connection(xcb_connect(nullptr, &index),
                                                                            xcb_disconnect);
    auto *c = connection.get();
    if (!c || xcb_connection_has_error(c))
        return {};
    auto screens = xcb_setup_roots_iterator(xcb_get_setup(c));
    while (index-- > 0 && screens.rem)
        xcb_screen_next(&screens);
    if (!screens.rem)
        return {};
    auto read = [c](uint32_t win, const char *name, uint8_t format) {
        std::unique_ptr<xcb_intern_atom_reply_t, decltype(&free)> atom(
            xcb_intern_atom_reply(c, xcb_intern_atom(c, 1, strlen(name), name), nullptr), free);
        if (!atom || !atom->atom)
            return QByteArray();
        std::unique_ptr<xcb_get_property_reply_t, decltype(&free)> prop(
            xcb_get_property_reply(c, xcb_get_property(c, 0, win, atom->atom, XCB_ATOM_ANY, 0, 64), nullptr),
            free);
        if (!prop || prop->bytes_after || prop->format != format)
            return QByteArray();
        return QByteArray(static_cast<const char *>(xcb_get_property_value(prop.get())),
                          xcb_get_property_value_length(prop.get()));
    };
    auto word = [&](uint32_t win, const char *key) {
        uint32_t value = 0;
        auto bytes = read(win, key, 32);
        if (bytes.size() == 4)
            memcpy(&value, bytes.constData(), 4);
        return value;
    };
    auto window = word(screens.data->root, "_NET_ACTIVE_WINDOW");
    if (!window)
        return {};
    auto pid = word(window, "_NET_WM_PID");
    auto name = QString::fromLatin1(read(window, "_GTK_UNIQUE_BUS_NAME", 8));
    auto path = QString::fromLatin1(read(window, "_GTK_WINDOW_OBJECT_PATH", 8));
    if (!pid || pid == quint32(getpid()) || !name.contains(QRegularExpression("\\A:[0-9]+\\.[0-9]+\\z")) ||
        !path.contains(QRegularExpression("\\A(/[A-Za-z0-9_]+)+\\z")))
        return {};
    auto bus = QDBusConnection::sessionBus();
    auto lookup = QDBusMessage::createMethodCall("org.freedesktop.DBus", "/org/freedesktop/DBus",
                                                 "org.freedesktop.DBus", "GetConnectionUnixProcessID");
    lookup << name;
    QDBusReply<uint> owner = bus.call(lookup, QDBus::Block, 350);
    if (!owner.isValid() || owner.value() != pid)
        return {};
    auto describe = QDBusMessage::createMethodCall(name, path, "org.gtk.Actions", "Describe");
    describe << QStringLiteral("paste");
    auto reply = bus.call(describe, QDBus::Block, 350);
    if (reply.signature() != "(bgav)")
        return {};
    const auto item = reply.arguments().first().value<QDBusArgument>();
    bool enabled = false;
    QDBusSignature param;
    QVariantList state;
    item.beginStructure();
    item >> enabled >> param >> state;
    item.endStructure();
    if (!enabled || !param.signature().isEmpty())
        return {};
    std::unique_ptr<xcb_get_input_focus_reply_t, decltype(&free)> focus(
        xcb_get_input_focus_reply(c, xcb_get_input_focus(c), nullptr), free);
    auto child = focus ? focus->focus : XCB_NONE;
    for (int depth = 0; child > XCB_INPUT_FOCUS_POINTER_ROOT && child != window && depth < 64; ++depth) {
        std::unique_ptr<xcb_query_tree_reply_t, decltype(&free)> tree(
            xcb_query_tree_reply(c, xcb_query_tree(c, child), nullptr), free);
        if (!tree || tree->root != screens.data->root || tree->parent == tree->root) return {};
        child = tree->parent;
    }
    if (child != window || window != word(screens.data->root, "_NET_ACTIVE_WINDOW"))
        return {};
    return {{"name", name}, {"path", path}, {"window", window}, {"pid", pid}};
}
} // namespace
#endif
void ClipboardHistory::probePaste(bool active) {
    ++probe;
    const bool hadTarget = !pasteTarget.isEmpty();
    pasteTarget.clear();
#ifdef DYNAIS_HAVE_XCB
    if (!active || !enabled || live.isLocked() || QGuiApplication::platformName() != "xcb") {
        if (hadTarget) emit changed();
        return;
    }
    auto *watch = new QFutureWatcher<QVariantMap>(this);
    connect(watch, &QFutureWatcherBase::finished, this, [this, watch, ticket = probe] {
        watch->deleteLater();
        if (ticket == probe && !live.isLocked()) {
            pasteTarget = watch->result();
            emit changed();
        }
    });
    watch->setFuture(QtConcurrent::run(focusedAction));
#else
    if (hadTarget) emit changed();
#endif
}
void ClipboardHistory::paste(quint64 id) {
#ifdef DYNAIS_HAVE_XCB
    if (!canPaste() || live.isLocked() || !enabled || bridge.mode() == "sudo_prompt")
        return;
    const auto target = pasteTarget;
    auto *watch = new QFutureWatcher<QVariantMap>(this);
    connect(watch, &QFutureWatcherBase::finished, this, [this, watch, id, target, ticket = generation] {
        watch->deleteLater();
        if (ticket != generation || !enabled || live.isLocked() || bridge.mode() == "sudo_prompt")
            return;
        if (std::none_of(entries.cbegin(), entries.cend(), [id](const Clip &e) { return e.id == id; }))
            return;
        restore(id);
        if (watch->result() != target)
            return;
        auto call = QDBusMessage::createMethodCall(target["name"].toString(), target["path"].toString(),
                                                   "org.gtk.Actions", "Activate");
        call.setArguments({QStringLiteral("paste"), QVariantList{}, QVariantMap{}});
        QDBusConnection::sessionBus().asyncCall(call, 500);
    });
    watch->setFuture(QtConcurrent::run(focusedAction));
#else
    restore(id);
#endif
}
