#include "live_desktop.h"
#include "bridge_shim.h"
#include "privacy_monitor.h"
#include "device_monitor.h"
#include <QDBusConnection>
#include <QDBusVariant>
#include <QDBusObjectPath>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QGuiApplication>
#include <QLibrary>
#include <QSocketNotifier>
#include <sys/timerfd.h>
#include <unistd.h>

extern "C" void rust_activities_visible(bool);
void LiveDesktop::showActivities(bool active) { rust_activities_visible(active); }

extern "C" void rust_widgets_visible(uint32_t, uint32_t);
extern "C" void rust_dismiss_activity(const uint8_t *, size_t);

void LiveDesktop::dismissActivity(const QString &id) {
    const auto bytes = id.toUtf8();
    rust_dismiss_activity(reinterpret_cast<const uint8_t *>(bytes.constData()), bytes.size());
}

extern "C" void rust_refresh_widgets();
void LiveDesktop::refreshWidgets() {
    if (exposed() && lockKnown() && !isLocked()) rust_refresh_widgets();
}

void LiveDesktop::showWidgets(int first, int end) {
    if (exposed() && lockKnown() && first >= 0 && first < end && end <= 16)
        rust_widgets_visible(first, end);
    else
        rust_widgets_visible(0, 0);
}

LiveDesktop::LiveDesktop(DynaisQtBridge &b) : bridge(b) {
    connect(&bridge, &DynaisQtBridge::cardsChanged, this, [this](bool widgets, const QVariantList &rows) {
        if (widgets) {
            widgetCards = rows;
            emit widgetsChanged();
        } else {
            localCards = rows;
            emit activitiesChanged();
        }
    });
    connect(&bridge, &DynaisQtBridge::watchEvent, this,
            [this](quint64 key, const QString &label, int kind, int code, quint64 ms) {
        const auto id = QString::number(key, 16);
        for (int i = jobs.size() - 1; i >= 0; --i)
            if (jobs.at(i).toMap().value("id") == id)
                jobs.removeAt(i);
        if (!kind || (kind != 4 && !locked && !bridge.dndOn())) {
            jobs.prepend(QVariantMap{{"id", id}, {"label", label}, {"kind", kind}, {"code", code},
                                     {"start", bootMs()}, {"elapsed", double(ms)}});
        }
        // Never evict one of the twelve live channels for a completion.
        int summaries = 0;
        for (int i = 0; i < jobs.size(); ++i)
            if (jobs.at(i).toMap().value("kind").toInt() && ++summaries > 4)
                jobs.removeAt(i--);
        emit commandsChanged();
    });
    auto wake = [this] { bridge.timerAction(QStringLiteral("wake"), 0); };
    connect(&bridge, &DynaisQtBridge::timingChanged, this, &LiveDesktop::schedule);
    fallback.setSingleShot(true);
    fallback.setTimerType(Qt::PreciseTimer);
    connect(&fallback, &QTimer::timeout, this, wake);
    // Initial state is applied before this object connects to timingChanged.
    if (bridge.timing().value("deadline").toLongLong() > 0)
        QTimer::singleShot(0, this, &LiveDesktop::schedule);
    qApp->installEventFilter(this);
    // Resolve initial state before accepting clipboard events. A late query
    // must never overwrite a newer lock signal from the same provider.
    auto screen = [this](QString service, QString path, unsigned bit, const char *slot) {
        auto bus = QDBusConnection::sessionBus();
        bus.connect(service, path, service, "ActiveChanged", this, slot);
        auto request = QDBusMessage::createMethodCall(service, path, service, "GetActive");
        request.setAutoStartService(false);
        auto *watch = new QDBusPendingCallWatcher(bus.asyncCall(request, 1500), this);
        connect(watch, &QDBusPendingCallWatcher::finished, this, [this, watch, bit] {
            QDBusPendingReply<bool> reply = *watch;
            if (reply.isValid() && !(updatedMask & bit)) lockSource(bit, reply.value());
            if (!--lockQueries) emit exposureChanged();
            watch->deleteLater();
        });
    };
    screen("org.freedesktop.ScreenSaver", "/org/freedesktop/ScreenSaver", 1, SLOT(setLocked(bool)));
    screen("org.gnome.ScreenSaver", "/org/gnome/ScreenSaver", 2, SLOT(gnomeLocked(bool)));
    auto system = QDBusConnection::systemBus();
    const QString login = "org.freedesktop.login1";
    auto query = QDBusMessage::createMethodCall(login, "/org/freedesktop/login1", login + ".Manager", "GetSessionByPID");
    query.setAutoStartService(false);
    query << quint32(getpid());
    auto *session = new QDBusPendingCallWatcher(system.asyncCall(query, 1200), this);
    connect(session, &QDBusPendingCallWatcher::finished, this, [this, session, system, login]() mutable {
        QDBusPendingReply<QDBusObjectPath> reply = *session;
        session->deleteLater();
        if (!reply.isValid()) {
            if (!--lockQueries) emit exposureChanged();
            return;
        }
        const auto path = reply.value().path();
        const QString props = "org.freedesktop.DBus.Properties";
        system.connect(login, path, props, "PropertiesChanged", this, SLOT(sessionLock(QString,QVariantMap,QStringList)));
        auto get = QDBusMessage::createMethodCall(login, path, props, "Get");
        get << login + ".Session" << QStringLiteral("LockedHint");
        auto *watch = new QDBusPendingCallWatcher(system.asyncCall(get, 1200), this);
        connect(watch, &QDBusPendingCallWatcher::finished, this, [this, watch] {
            QDBusPendingReply<QDBusVariant> value = *watch;
            if (value.isValid() && !(updatedMask & 4)) lockSource(4, value.value().variant().toBool());
            if (!--lockQueries) emit exposureChanged();
            watch->deleteLater();
        });
    });
    connect(&bridge, &DynaisQtBridge::pulseCaptureChanged, this, [this] {
        if (!native && captures != bridge.pulseCapture().value("rows").toList()) {
            captures = bridge.pulseCapture().value("rows").toList();
            emit streamsChanged();
        }
    });
    privacy = std::make_unique<PrivacyMonitor>(this);
    connect(this, &LiveDesktop::exposureChanged, this, &LiveDesktop::syncSpectrum);
    connect(&bridge, &DynaisQtBridge::configChanged, this, &LiveDesktop::syncSpectrum);
    connect(&bridge, &DynaisQtBridge::mediaChanged, this, &LiveDesktop::syncSpectrum);
    devices = std::make_unique<DeviceMonitor>(this);
}

LiveDesktop::~LiveDesktop() {
    qApp->removeEventFilter(this);
    if (fd >= 0)
        ::close(fd);
}

void LiveDesktop::dismissCommand(const QString &id) {
    for (int i = 0; i < jobs.size(); ++i) {
        const auto row = jobs.at(i).toMap();
        if (row.value("id") == id && row.value("kind").toInt()) {
            jobs.removeAt(i);
            emit commandsChanged();
            return;
        }
    }
}

void LiveDesktop::setLocked(bool value) { lockSource(1, value); }
void LiveDesktop::gnomeLocked(bool value) { lockSource(2, value); }
void LiveDesktop::sessionLock(const QString &iface, const QVariantMap &fields, const QStringList &) {
    if (iface == "org.freedesktop.login1.Session" && fields.contains("LockedHint"))
        lockSource(4, fields.value("LockedHint").toBool());
}
void LiveDesktop::lockSource(unsigned bit, bool on) {
    updatedMask |= bit;
    lockMask = on ? lockMask | bit : lockMask & ~bit;
    const bool value = lockMask != 0;
    if (locked == value)
        return;
    locked = value;
    if (locked)
        setCard({});
    emit exposureChanged();
}

void LiveDesktop::setWindow(QQuickWindow *w) {
    mainWindow = w;
    const bool next = w && w->isExposed();
    if (next != visible) {
        visible = next;
        emit exposureChanged();
    }
}

bool LiveDesktop::eventFilter(QObject *o, QEvent *event) {
    if (event->type() == QEvent::Expose || event->type() == QEvent::Hide) {
        if (auto *w = qobject_cast<QQuickWindow *>(o); w && (!mainWindow || w == mainWindow)) {
            const bool next = event->type() == QEvent::Expose && w->isExposed();
            if (next != visible) {
                visible = next;
                emit exposureChanged();
            }
        }
    }
    return false;
}

double LiveDesktop::bootMs() const {
    timespec ts{};
    clock_gettime(CLOCK_BOOTTIME, &ts);
    return ts.tv_sec * 1000.0 + ts.tv_nsec / 1000000;
}

void LiveDesktop::schedule() {
    const auto end = bridge.timing().value("deadline").toLongLong();
    fallback.stop();
    if (fd < 0 && !end)
        return;
    if (fd < 0) {
        fd = timerfd_create(CLOCK_BOOTTIME, TFD_NONBLOCK | TFD_CLOEXEC);
        if (fd >= 0) {
            auto *n = new QSocketNotifier(fd, QSocketNotifier::Read, this);
            connect(n, &QSocketNotifier::activated, this, [this] {
                uint64_t count = 0;
                if (::read(fd, &count, sizeof(count)) == sizeof(count))
                    bridge.timerAction("wake", 0);
            });
        }
    }
    itimerspec spec{};
    spec.it_value.tv_sec = end / 1000;
    spec.it_value.tv_nsec = (end % 1000) * 1000000;
    if ((fd < 0 || timerfd_settime(fd, TFD_TIMER_ABSTIME, &spec, nullptr) != 0) && end)
        fallback.start(qBound(1, int(end - bootMs()), 86400000));
}

void LiveDesktop::requestSpectrum(QObject *item, bool active) {
    if (!item) return;
    if (active && !consumers.contains(item)) {
        consumers.insert(item);
        connect(item, &QObject::destroyed, this, &LiveDesktop::dropConsumer, Qt::UniqueConnection);
    } else if (!active) consumers.remove(item);
    syncSpectrum();
}
void LiveDesktop::dropConsumer(QObject *item) {
    consumers.remove(item);
    syncSpectrum();
}
void LiveDesktop::syncSpectrum() {
    const auto count = !consumers.isEmpty() && exposed() && bridge.isPlaying() && !bridge.reduceMotion()
        ? qBound(4, bridge.visualizerBars(), 32) : 0;
    if (int(demand & 255) == count) return;
    demand = ((demand >> 8) + 1) * 256 + count;
    privacy->spectrum(demand);
    setSpectrum(demand, {});
}
void LiveDesktop::setSpectrum(quint64 token, const QVariantList &values) {
    if (token == demand && bands != values) {
        bands = values;
        emit spectrumChanged();
    }
}

void LiveDesktop::setStreams(const QVariantList &s, bool available) {
    if (!available) setSpectrum(demand, {});
    const bool changed = !initialized || native != available;
    native = available;
    initialized = true;
    if (changed)
        bridge.captureAction(available ? "stop" : "start", {});
    if (changed || captures != s) {
        captures = s;
        emit streamsChanged();
    }
}
void LiveDesktop::setCard(const QVariantMap &c) {
    if (locked || bridge.dndOn()) {
        if (!card.isEmpty()) {
            card.clear();
            emit deviceChanged();
        }
        return;
    }
    if (card != c) {
        card = c;
        emit deviceChanged();
    }
}
void LiveDesktop::mute(const QString &token) {
    if (locked || token.isEmpty())
        return;
    for (const auto &entry : captures) {
        const auto row = entry.toMap();
        if (row.value("token") == token && row.value("kind") == "mic" && !row.value("muted").toBool()) {
            if (native)
                privacy->mute(token.toULongLong());
            else
                bridge.captureAction("mute", token);
            return;
        }
    }
}
void LiveDesktop::deviceAction(const QString &action, const QString &id) {
    if (locked || id.isEmpty() || id != card.value("id").toString())
        return;
    if (action == "close")
        setCard({});
    else
        devices->action(action, card);
}

// Synchronous playback stays off the GUI thread. Use the stable pulse-simple
// ABI so minimal installations can run without the client library.
#include <array>
#include <cmath>
extern "C" void qt_timer_chime(const uint8_t *pcm, size_t len, uint32_t rate, uint8_t channels) noexcept try {
    struct Spec {
        int format;
        uint32_t rate;
        uint8_t channels;
    };
    using Open = void *(*)(const char *, const char *, int, const char *, const char *, const Spec *,
                           const void *, const void *, int *);
    using Write = int (*)(void *, const void *, size_t, int *);
    QLibrary lib("pulse-simple", 0);
    auto open = reinterpret_cast<Open>(lib.resolve("pa_simple_new"));
    auto write = reinterpret_cast<Write>(lib.resolve("pa_simple_write"));
    auto drain = reinterpret_cast<int (*)(void *, int *)>(lib.resolve("pa_simple_drain"));
    auto release = reinterpret_cast<void (*)(void *)>(lib.resolve("pa_simple_free"));
    if (!open || !write || !release || !drain)
        return;
    // A user-selected WAV contains little-endian signed 16-bit samples.
    const Spec spec = pcm ? Spec{3, rate, channels}
                          : Spec{Q_BYTE_ORDER == Q_LITTLE_ENDIAN ? 3 : 4, 24000, 1};
    auto *stream = open(nullptr, "DynaIS", 1, nullptr, "DynaIS", &spec, nullptr, nullptr, nullptr);
    if (!stream)
        return;
    if (pcm) {
        if (!write(stream, pcm, len, nullptr))
            drain(stream, nullptr);
        release(stream);
        return;
    }
    std::array<int16_t, 12000> tone{};
    for (int i = 0; i < 12000; ++i) {
        const auto t = (i % 6000) / 24000.;
        tone[i] = int16_t(7500 * std::sin(6.283185307 * (i < 6000 ? 660 : 880) * t) * std::min(1., t * 200) *
                          std::exp(-18 * t));
    }
    if (!write(stream, tone.data(), sizeof(tone), nullptr))
        drain(stream, nullptr);
    release(stream);
} catch (...) {
}
