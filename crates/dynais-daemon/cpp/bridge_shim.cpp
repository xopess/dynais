#include "bridge_shim.h"

#include <QCache>
#include <QDateTime>
#include <QDir>
#include <QSaveFile>
#include <QStandardPaths>
#include <QFileInfo>
#include <QMetaProperty>
#include <QMutex>
#include <QSet>
#include <QClipboard>
#include <QColor>
#include <QCoreApplication>
#include <QDBusArgument>
#include <QDBusConnection>
#include <QDBusConnectionInterface>
#include <QDBusInterface>
#include <QDBusMessage>
#include <QDBusMetaType>
#include <QDBusObjectPath>
#include <QDBusReply>
#include <QDBusVariant>
#include <QFile>
#include <QGuiApplication>
#include <QIcon>
#include <QImage>
#include <QImageReader>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QKeySequence>
#include <QMetaObject>
#include <QMouseEvent>
#include <QPainter>
#include <QPixmap>
#include <QPixmapCache>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickImageProvider>
#include <QRegion>
#include <QSGRendererInterface>
#include <QScreen>
#include <QSurfaceFormat>
#include <QThread>
#include <QUrl>
#include <QWheelEvent>
#include <algorithm>
#include <cmath>
#include <cstring>
#include <vector>

namespace {
struct CoverImages {
    QImage rounded;
    QImage samples;
    qint64 fileSize;
    QDateTime modified;
};

// Both clients run on worker threads. Serializing misses prevents two large
// PNG decodes when the provider and the palette request arrive together.
CoverImages readCover(const QString &path, int requestedEdge = 96) {
    static QMutex mutex;
    static QCache<QString, CoverImages> cache(8);
    QMutexLocker lock(&mutex);
    const QFileInfo file(path);
    const auto modified = file.lastModified();
    const auto fileSize = file.size();
    const int edge = std::max(96, requestedEdge);
    if (const auto *hit = cache.object(path)) {
        if (hit->modified == modified && hit->fileSize == fileSize && hit->rounded.width() >= edge)
            return *hit;
    }
    QImageReader reader(path);
    reader.setAutoTransform(true);
    const QSize original = reader.size();
    if (reader.supportsOption(QImageIOHandler::ScaledSize)
        && std::min(original.width(), original.height()) > edge) {
        reader.setScaledSize(original.scaled(QSize(edge, edge), Qt::KeepAspectRatioByExpanding));
    }
    const QImage image = reader.read();
    if (image.isNull()) return {};
    CoverImages result{QImage(edge, edge, QImage::Format_ARGB32_Premultiplied),
                       QImage(20, 20, QImage::Format_ARGB32), fileSize, modified};
    result.rounded.fill(Qt::transparent);
    QPainter painter(&result.rounded);
    painter.setRenderHints(QPainter::Antialiasing | QPainter::SmoothPixmapTransform);
    painter.setPen(Qt::NoPen);
    painter.setBrush(Qt::white);
    const QRectF target(0, 0, edge, edge);
    painter.drawRoundedRect(target, edge * 0.29, edge * 0.29);
    painter.setCompositionMode(QPainter::CompositionMode_SourceIn);
    const int crop = std::min(image.width(), image.height());
    painter.drawImage(target, image, QRectF((image.width() - crop) / 2,
                                            (image.height() - crop) / 2, crop, crop));
    painter.end();

    // Sample the entire original, including artwork outside the square crop.
    for (int y = 0; y < result.samples.height(); ++y) {
        const int sy = (2LL * y + 1) * image.height() / (2 * result.samples.height());
        auto *dest = reinterpret_cast<QRgb *>(result.samples.scanLine(y));
        const auto *row = reinterpret_cast<const QRgb *>(image.constScanLine(sy));
        for (int x = 0; x < result.samples.width(); ++x) {
            const int sx = (2LL * x + 1) * image.width() / (2 * result.samples.width());
            dest[x] = (image.format() == QImage::Format_RGB32 || image.format() == QImage::Format_ARGB32)
                ? row[sx] : image.pixelColor(sx, sy).rgba();
        }
    }
    cache.insert(path, new CoverImages(result));
    return result;
}

class MediaCoverProvider final : public QQuickImageProvider {
public:
    MediaCoverProvider() : QQuickImageProvider(QQuickImageProvider::Image) {}

    QImage requestImage(const QString &id, QSize *size, const QSize &requestedSize) override {
        const auto url = QUrl::fromEncoded(QByteArray::fromPercentEncoding(id.toUtf8()));
        if (!url.isLocalFile()) return {};
        const int edge = requestedSize.isEmpty() ? 96 : requestedSize.width();
        const QImage thumb = readCover(url.toLocalFile(), edge).rounded;
        if (thumb.isNull()) return {};
        if (size) *size = QSize(edge, edge);
        return thumb.width() == edge ? thumb : thumb.scaled(edge, edge, Qt::IgnoreAspectRatio, Qt::SmoothTransformation);
    }
};
} // namespace

static DynaisQtBridge *g_bridge = nullptr;
static QQmlApplicationEngine *g_qml_engine = nullptr;

static QVariant unwrapDbusVariant(const QVariant &v);

static double queryMutterPrimaryHz() {
    QDBusConnection bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) return 0.0;
    QDBusMessage msg = QDBusMessage::createMethodCall(
        QStringLiteral("org.gnome.Mutter.DisplayConfig"),
        QStringLiteral("/org/gnome/Mutter/DisplayConfig"),
        QStringLiteral("org.gnome.Mutter.DisplayConfig"),
        QStringLiteral("GetCurrentState")
    );
    QDBusMessage rep = bus.call(msg, QDBus::Block, 300);
    if (rep.type() != QDBusMessage::ReplyMessage || rep.arguments().size() < 2) {
        return 0.0;
    }
    const QVariant vMons = rep.arguments().at(1);
    if (vMons.userType() != qMetaTypeId<QDBusArgument>()) return 0.0;
    const QDBusArgument a1 = vMons.value<QDBusArgument>();
    if (a1.currentType() != QDBusArgument::ArrayType) return 0.0;

    double foundHz = 0.0;
    a1.beginArray();
    while (!a1.atEnd()) {
        a1.beginStructure();
        a1.beginStructure();
        QString conn, vendor, product, monSer;
        a1 >> conn >> vendor >> product >> monSer;
        a1.endStructure();

        a1.beginArray();
        while (!a1.atEnd()) {
            a1.beginStructure();
            QString mid;
            int mw = 0, mh = 0;
            double mhz = 60.0, prefScale = 1.0;
            QList<double> scales;
            QVariantMap mprops;
            a1 >> mid >> mw >> mh >> mhz >> prefScale >> scales >> mprops;
            a1.endStructure();

            if (unwrapDbusVariant(mprops.value(QStringLiteral("is-current"))).toBool()) {
                if (foundHz <= 0.0) {
                    foundHz = mhz;
                }
            }
        }
        a1.endArray();
        QVariantMap monProps;
        a1 >> monProps;
        a1.endStructure();
    }
    a1.endArray();
    return foundHz;
}

DynaisQtBridge::DynaisQtBridge(void *rustCtx, bool useLayerShell, QObject *parent)
    : QObject(parent), m_rust(rustCtx), m_useLayerShell(useLayerShell) {
    m_gamescopeInputWatchdog.setSingleShot(true);
    connect(&m_gamescopeInputWatchdog, &QTimer::timeout, this, &DynaisQtBridge::stopGamescopeInput);
    updateScreenRefreshRate();
    if (auto *app = qobject_cast<QGuiApplication *>(QCoreApplication::instance())) {
        connect(app, &QGuiApplication::primaryScreenChanged, this, [this](QScreen *scr) {
            if (scr) {
                connect(scr, &QScreen::refreshRateChanged, this, &DynaisQtBridge::updateScreenRefreshRate, Qt::UniqueConnection);
                connect(scr, &QScreen::geometryChanged, this, &DynaisQtBridge::updateScreenRefreshRate, Qt::UniqueConnection);
                connect(scr, &QScreen::availableGeometryChanged, this, &DynaisQtBridge::updateScreenRefreshRate, Qt::UniqueConnection);
            }
            updateScreenRefreshRate();
            if (m_useLayerShell && scr && !scr->name().isEmpty()
                && (m_sawScreenLoss || (m_window && (!m_window->isVisible() || !m_window->isExposed())))) {
                scheduleLayerSurfaceRecovery();
            }
        });
        connect(app, &QGuiApplication::screenRemoved, this, [this](QScreen *removed) {
            if (m_useLayerShell && (!m_window || m_window->screen() == removed || QGuiApplication::screens().size() <= 1)) {
                m_sawScreenLoss = true;
            }
        });
        connect(app, &QGuiApplication::screenAdded, this, [this](QScreen *scr) {
            if (scr) {
                connect(scr, &QScreen::refreshRateChanged, this, &DynaisQtBridge::updateScreenRefreshRate, Qt::UniqueConnection);
                connect(scr, &QScreen::geometryChanged, this, &DynaisQtBridge::updateScreenRefreshRate, Qt::UniqueConnection);
                connect(scr, &QScreen::availableGeometryChanged, this, &DynaisQtBridge::updateScreenRefreshRate, Qt::UniqueConnection);
            }
            updateScreenRefreshRate();
            if (m_useLayerShell && scr && !scr->name().isEmpty()
                && (m_sawScreenLoss || (m_window && (!m_window->isVisible() || !m_window->isExposed())))) {
                scheduleLayerSurfaceRecovery();
            }
        });
    }
    if (!m_useLayerShell) {
        QDBusConnection::sessionBus().connect(
            QStringLiteral("org.gnome.Mutter.DisplayConfig"),
            QStringLiteral("/org/gnome/Mutter/DisplayConfig"),
            QStringLiteral("org.gnome.Mutter.DisplayConfig"),
            QStringLiteral("MonitorsChanged"),
            this,
            SLOT(updateScreenRefreshRate())
        );
    }
}

void DynaisQtBridge::attachWindow(QQuickWindow *win) {
    m_window = win;
    if (!m_window) return;
    updateScreenRefreshRate();
    connect(m_window, &QWindow::screenChanged, this, [this](QScreen *scr) {
        if (scr) {
            connect(scr, &QScreen::refreshRateChanged, this, &DynaisQtBridge::updateScreenRefreshRate, Qt::UniqueConnection);
            connect(scr, &QScreen::geometryChanged, this, &DynaisQtBridge::updateScreenRefreshRate, Qt::UniqueConnection);
            connect(scr, &QScreen::availableGeometryChanged, this, &DynaisQtBridge::updateScreenRefreshRate, Qt::UniqueConnection);
        }
        updateScreenRefreshRate();
    });
    if (QScreen *scr = m_window->screen()) {
        connect(scr, &QScreen::refreshRateChanged, this, &DynaisQtBridge::updateScreenRefreshRate, Qt::UniqueConnection);
        connect(scr, &QScreen::geometryChanged, this, &DynaisQtBridge::updateScreenRefreshRate, Qt::UniqueConnection);
        connect(scr, &QScreen::availableGeometryChanged, this, &DynaisQtBridge::updateScreenRefreshRate, Qt::UniqueConnection);
    }
    connect(m_window, &QWindow::activeChanged, this, [this]() {
        if (m_window && !m_window->isActive()) {
            callRust("onOutsideWindowClicked");
        }
    });
    if (m_useLayerShell) {
        connect(m_window, &QWindow::visibleChanged, this, [this](bool vis) {
            if (!vis && !m_layerRecoverPending) {
                // KWin/compositor closed the zwlr_layer_surface_v1 (e.g. DPMS/suspend/output loss).
                m_sawScreenLoss = true;
                scheduleLayerSurfaceRecovery();
            }
        });
    }
}

void DynaisQtBridge::scheduleLayerSurfaceRecovery() {
    if (!m_useLayerShell || !m_window || m_layerRecoverPending) return;
    m_layerRecoverPending = true;
    QTimer::singleShot(200, m_window, [this]() {
        if (!m_window) {
            m_layerRecoverPending = false;
            return;
        }
        QScreen *scr = QGuiApplication::primaryScreen();
        if (!scr || scr->name().isEmpty()) {
            // Still on placeholder screen while display is asleep: keep retrying every second
            // so the island always comes back after DPMS/suspend, even if screenAdded was missed.
            m_layerRecoverPending = false;
            QTimer::singleShot(1000, this, [this]() { scheduleLayerSurfaceRecovery(); });
            return;
        }
        m_sawScreenLoss = false;
        const QRect prevMask = m_maskedRect;
        m_window->setScreen(scr);
        m_window->hide();
        QTimer::singleShot(80, m_window, [this, prevMask, scr]() {
            m_layerRecoverPending = false;
            if (!m_window) return;
            if (QGuiApplication::screens().contains(scr)) {
                m_window->setScreen(scr);
            }
            m_window->show();
            const QRect mask = m_maskedRect.isNull() ? prevMask : m_maskedRect;
            if (!mask.isNull()) {
                m_window->setMask(QRegion(mask, QRegion::Rectangle));
            }
            updateScreenRefreshRate();
        });
    });
}

void DynaisQtBridge::updateScreenRefreshRate() {
    QScreen *scr = QGuiApplication::primaryScreen();
    if (!scr && m_window) scr = m_window->screen();
    double hz = scr ? static_cast<double>(scr->refreshRate()) : 60.0;
    if (!m_useLayerShell) {
        double mhz = queryMutterPrimaryHz();
        if (mhz >= 24.0 && mhz <= 500.0) {
            hz = mhz;
        }
    }
    if (hz < 24.0 || hz > 500.0) hz = 60.0;

    int gx = 0, gy = 0, gw = 1920, topInset = 0;
    if (scr) {
        const QRect g = scr->geometry();
        gx = g.x();
        gy = g.y();
        gw = std::max(320, g.width());
    }

    const bool hzChanged = std::abs(hz - m_refreshRate) > 0.1;
    const bool largeHzJump = m_hasInitialRefresh && std::abs(hz - m_refreshRate) > 2.0;
    m_hasInitialRefresh = true;

    if (hzChanged
        || gx != m_screenGeomX
        || gy != m_screenGeomY
        || gw != m_screenGeomW
        || topInset != m_screenTopInset) {
        m_refreshRate = hz;
        m_screenGeomX = gx;
        m_screenGeomY = gy;
        m_screenGeomW = gw;
        m_screenTopInset = topInset;
        emit screenRefreshRateChanged();

        // On X11/XWayland, Qt's QSGThreadedRenderLoop caches initial screen VSync delta once per process
        // in QSGAnimationDriver, and XWayland updates XRandR asynchronously after Mutter emits MonitorsChanged.
        // Wait 400ms for XRandR sync, then exit(43) so main() cleanly re-execs in-place (same PID)
        // and QSGThreadedRenderLoop locks VSync immediately to the new refresh rate (e.g. 60Hz <-> 165Hz).
        if (!m_useLayerShell && largeHzJump && m_window && m_window->isVisible() && !m_reexposePending) {
            m_reexposePending = true;
            QTimer::singleShot(400, m_window, []() {
                QCoreApplication::exit(43);
            });
        }
    }
}

void DynaisQtBridge::applyPatch(uint32_t sigMask, int taskSwitchDir, const QByteArray &jsonBytes) {
    const bool centerWasOpen = mode() == QStringLiteral("control_center");
    const bool wasFullscreenHidden = fullscreenHidden() || gameCursorBlocked();
    static const auto notifications = [] {
        QHash<QString, int> indices;
        const auto &meta = DynaisQtBridge::staticMetaObject;
        for (int i = meta.propertyOffset(); i < meta.propertyCount(); ++i) {
            const auto property = meta.property(i);
            indices.insert(QString::fromLatin1(property.name()), property.notifySignalIndex());
        }
        return indices;
    }();
    QSet<int> changed;
    if (!jsonBytes.isEmpty()) {
        QJsonParseError err;
        QJsonDocument doc = QJsonDocument::fromJson(jsonBytes, &err);
        if (err.error == QJsonParseError::NoError && doc.isObject()) {
            const QVariantMap patch = doc.object().toVariantMap();
            for (auto it = patch.constBegin(); it != patch.constEnd(); ++it) {
                const auto old = m_props.constFind(it.key());
                if (old != m_props.cend() && old.value() == it.value()) continue;
                m_props.insert(it.key(), it.value());
                changed.insert(notifications.value(it.key(), -1));
            }
        }
    }

    const auto hasChanged = [&](auto signal) {
        return sigMask && changed.contains(QMetaMethod::fromSignal(signal).methodIndex());
    };

    // Resolve the page before QML observes the mode and constructs its Loader.
    if (sigMask & SIG_OPEN_TAB) {
        emit openTabRequested(strProp(QStringLiteral("requestedCcTab")));
    } else if ((sigMask & SIG_STATE) && !centerWasOpen && mode() == QStringLiteral("control_center")) {
        emit openTabRequested(defaultCcTab());
    }
    if (hasChanged(&DynaisQtBridge::configChanged)) emit configChanged();
    if (hasChanged(&DynaisQtBridge::shortcutsChanged)) emit shortcutsChanged();
    if (hasChanged(&DynaisQtBridge::ccLayoutChanged)) emit ccLayoutChanged();
    if (hasChanged(&DynaisQtBridge::systemChanged)) emit systemChanged();
    if (hasChanged(&DynaisQtBridge::mediaChanged)) emit mediaChanged();
    if (hasChanged(&DynaisQtBridge::mediaProgressChanged)) emit mediaProgressChanged();
    if (hasChanged(&DynaisQtBridge::wifiListChanged)) emit wifiListChanged();
    if (hasChanged(&DynaisQtBridge::btListChanged)) emit btListChanged();
    if (hasChanged(&DynaisQtBridge::searchChanged)) emit searchChanged();
    if (hasChanged(&DynaisQtBridge::fsCursorChanged)) emit fsCursorChanged();
    if (hasChanged(&DynaisQtBridge::taskListChanged)) emit taskListChanged();
    if (hasChanged(&DynaisQtBridge::notifHistoryChanged)) emit notifHistoryChanged();
    if (hasChanged(&DynaisQtBridge::calendarChanged)) emit calendarChanged();
    if (hasChanged(&DynaisQtBridge::audioDevicesChanged)) emit audioDevicesChanged();
    if (hasChanged(&DynaisQtBridge::displayListChanged)) emit displayListChanged();
    if (sigMask & SIG_STATE) {
        if (hasChanged(&DynaisQtBridge::stateChanged)) emit stateChanged();
        syncGamescopeInput();
        syncMediaTimer();
        if (centerWasOpen && mode() != QStringLiteral("control_center")) {
            QTimer::singleShot(0, this, [this] {
                if (mode() != QStringLiteral("control_center")) callRust("releaseCenterCaches");
            });
        }
        if (wasFullscreenHidden && !fullscreenHidden() && !gameCursorBlocked()
            && m_window && (!m_window->isVisible() || !m_window->isExposed())) {
            scheduleLayerSurfaceRecovery();
        }
    }
    if (sigMask & SIG_TASK_SWITCHED) emit taskSwitched(taskSwitchDir);
    if (sigMask & SIG_DND_GLOW) emit dndGlowTriggered();
}

namespace {
QMutex mediaNamesMutex;
QStringList mediaNames;
bool mediaNamesKnown = false;
constexpr int periodicTimer = 3;
constexpr int mediaRefreshTimer = 13;
}

void DynaisQtBridge::startMediaWatch() {
    auto bus = QDBusConnection::sessionBus();
    const auto path = QStringLiteral("/org/mpris/MediaPlayer2");
    const bool watching = bus.connect(QStringLiteral("org.freedesktop.DBus"), QStringLiteral("/org/freedesktop/DBus"),
        QStringLiteral("org.freedesktop.DBus"), QStringLiteral("NameOwnerChanged"), this,
        SLOT(mediaOwnerChanged(QString,QString,QString)));
    bus.connect({}, path, QStringLiteral("org.freedesktop.DBus.Properties"), QStringLiteral("PropertiesChanged"),
                this, SLOT(mediaUpdated()));
    bus.connect({}, path, QStringLiteral("org.mpris.MediaPlayer2.Player"), QStringLiteral("Seeked"),
                this, SLOT(mediaUpdated()));
    if (watching && bus.interface()) {
        const auto names = bus.interface()->registeredServiceNames();
        if (names.isValid()) {
            QMutexLocker guard(&mediaNamesMutex);
            for (const auto &name : names.value())
                if (name.startsWith(QLatin1String("org.mpris.MediaPlayer2."))) mediaNames.append(name);
            mediaNamesKnown = true;
        }
    }
    m_mediaWatchStarted = true;
    syncMediaTimer();
}

void DynaisQtBridge::mediaOwnerChanged(const QString &name, const QString &, const QString &owner) {
    if (!name.startsWith(QLatin1String("org.mpris.MediaPlayer2."))) return;
    {
        QMutexLocker guard(&mediaNamesMutex);
        mediaNames.removeAll(name);
        if (!owner.isEmpty()) mediaNames.append(name);
    }
    syncMediaTimer();
    mediaUpdated();
}

void DynaisQtBridge::mediaUpdated() {
    if (!m_timers.contains(mediaRefreshTimer) || !m_timers[mediaRefreshTimer]->isActive())
        armTimer(mediaRefreshTimer, 40, true);
}

void DynaisQtBridge::syncMediaTimer() {
    if (!m_mediaWatchStarted) return;
    QMutexLocker guard(&mediaNamesMutex);
    const bool needed = !mediaNamesKnown || !mediaNames.isEmpty() || mode() == QStringLiteral("control_center");
    if (!needed) stopTimer(periodicTimer);
    else if (!m_timers.contains(periodicTimer) || !m_timers[periodicTimer]->isActive())
        armTimer(periodicTimer, 1000, false);
}

void DynaisQtBridge::armTimer(int timerId, int intervalMs, bool singleShot) {
    QTimer *t = m_timers.value(timerId, nullptr);
    if (!t) {
        t = new QTimer(this);
        m_timers.insert(timerId, t);
        void *rctx = m_rust;
        connect(t, &QTimer::timeout, this, [rctx, timerId]() {
            rust_dynais_on_timer(rctx, timerId);
        });
    }
    t->setSingleShot(singleShot);
    t->setInterval(std::max(1, intervalMs));
    t->start();
}

void DynaisQtBridge::stopTimer(int timerId) {
    if (QTimer *t = m_timers.value(timerId, nullptr)) {
        t->stop();
    }
}

void DynaisQtBridge::callRust(const char *method, const QVariantList &args) {
    if (!m_rust) return;
    QByteArray json = QJsonDocument(QJsonArray::fromVariantList(args)).toJson(QJsonDocument::Compact);
    rust_dynais_on_slot(m_rust, method, json.constData());
}

static void collectAndTrimQmlCache() {
    if (g_qml_engine) {
        g_qml_engine->collectGarbage();
        g_qml_engine->trimComponentCache();
    }
}

void DynaisQtBridge::trimClosedCenter() {
    // Loader items are deleted after the current QML signal finishes.
    QTimer::singleShot(0, this, [this]() {
        if (mode() != QStringLiteral("control_center")) {
            collectAndTrimQmlCache();
        }
    });
}

void DynaisQtBridge::setInputRegion(int x, int y, int w, int h) {
    const bool cursorWasVisible = gamescopeCursorVisible();
    m_islandInputRect = QRect(x, y, w, h);
    if (gamescopeCursorVisible() != cursorWasVisible) emit gamescopeCursorChanged();
    if (!m_window) return;
    // Qt interprets an empty mask as the entire window. An offscreen mask gives click-through.
    const QRect rect = (m_useLayerShell && gamePointerGrabbed()) || m_islandInputRect.isEmpty()
        ? QRect(-100, -100, 1, 1) : m_islandInputRect;
    if (rect != m_maskedRect) {
        m_maskedRect = rect;
        m_window->setMask(QRegion(rect));
    }
    syncGamescopeInput();
}

void DynaisQtBridge::syncGamescopeInput() {
    const auto target = m_props.value(QStringLiteral("gamePointerTarget")).toList();
    QScreen *screen = m_window ? m_window->screen() : nullptr;
    if (!fullscreenActive() || !gamePointerGrabbed() || target.size() != 2 || !screen) {
        stopGamescopeInput();
        return;
    }
    const QStringList args{QStringLiteral("--internal-gamescope-input"),
        QStringLiteral(":%1").arg(target[0].toUInt()), target[1].toString()};
    if (m_gamescopeInput && m_gamescopeInputTarget != args) stopGamescopeInput();
    if (!m_gamescopeInput && gameCursorBlocked() && m_islandInputRect.isEmpty()) return;
    if (!m_gamescopeInput) {
        auto *process = new QProcess(this);
        m_gamescopeInput = process;
        m_gamescopeInputTarget = args;
        process->setProgram(QCoreApplication::applicationFilePath());
        process->setArguments(args);
        connect(process, &QProcess::started, this, [this, process]() {
            if (m_gamescopeInput == process) process->write(m_gamescopeInputRequest);
        });
        connect(process, &QProcess::readyReadStandardOutput, this, [this, process]() {
            while (m_gamescopeInput == process && process->canReadLine()) {
                m_gamescopeInputWatchdog.start(900);
                onGamescopeInputMessage(QJsonDocument::fromJson(process->readLine()).array());
            }
        });
        connect(process, &QProcess::finished, this, [this, process]() {
            if (m_gamescopeInput == process) stopGamescopeInput();
            process->deleteLater();
        });
        connect(process, &QProcess::errorOccurred, this, [this, process](QProcess::ProcessError error) {
            if (m_gamescopeInput == process && error == QProcess::FailedToStart) stopGamescopeInput();
        });
        m_gamescopeInputWatchdog.start(900);
        process->start();
    }
    const QSizeF size = screen->geometry().size();
    if (size.isEmpty()) return;
    const QRectF r = m_islandInputRect;
    const double offset = (size.width() - m_window->width()) / 2.0;
    const QJsonArray region = r.isEmpty() ? QJsonArray() : QJsonArray{
        (offset + r.x()) / size.width(), r.y() / size.height(),
        r.width() / size.width(), r.height() / size.height()};
    const auto request = QJsonDocument(region).toJson(QJsonDocument::Compact) + '\n';
    if (m_gamescopeInputRequest != request) {
        m_gamescopeInputRequest = request;
        if (m_gamescopeInput->state() == QProcess::Running) m_gamescopeInput->write(request);
    }
}

void DynaisQtBridge::stopGamescopeInput() {
    if (!m_gamescopeInput) return;
    auto *process = m_gamescopeInput;
    m_gamescopeInput = nullptr;
    m_gamescopeInputWatchdog.stop();
    m_gamescopeInputRequest.clear();
    if (process->state() == QProcess::NotRunning) process->deleteLater();
    else process->kill();
    releaseGamescopeMouse();
}

void DynaisQtBridge::releaseGamescopeMouse() {
    if (!m_gamescopeMouseCaptured) return;
    m_gamescopeMouseCaptured = false;
    m_gamescopeButtons = Qt::NoButton;
    m_gamescopeCursorImage.clear();
    emit gamescopeCursorChanged();
    if (m_window) {
        QEvent ungrab(QEvent::UngrabMouse);
        QCoreApplication::sendEvent(m_window, &ungrab);
        QEvent leave(QEvent::Leave);
        QCoreApplication::sendEvent(m_window, &leave);
    }
    callRust("setGamescopePointerCaptured", {false});
}

QPointF DynaisQtBridge::gamescopeCursorPosition() const {
    const qreal scale = m_window ? m_window->devicePixelRatio() : 1.0;
    return m_gamescopeMousePosition - m_gamescopeCursorHotspot / scale;
}

bool DynaisQtBridge::gamescopeCursorVisible() const {
    return m_gamescopeMouseCaptured && !m_gamescopeCursorImage.isEmpty()
        && QRectF(m_islandInputRect).contains(m_gamescopeMousePosition);
}

void DynaisQtBridge::onGamescopeInputMessage(const QJsonArray &message) {
    const auto kind = message.at(0).toString();
    if (kind == QLatin1String("captureEnded")) {
        releaseGamescopeMouse();
        return;
    }
    if (message.size() < 4 || !m_window || !m_window->screen()) return;
    const QRect screen = m_window->screen()->geometry();
    const QPointF screenPos(message.at(1).toDouble() * screen.width(), message.at(2).toDouble() * screen.height());
    const QPointF local(screenPos.x() - (screen.width() - m_window->width()) / 2.0, screenPos.y());
    const QPointF global = screenPos + screen.topLeft();
    if (kind == QLatin1String("capture")) {
        m_gamescopeMouseCaptured = true;
        m_gamescopeMousePosition = local;
        m_gamescopeCursorHotspot = QPointF(message.at(3).toInt(), message.at(4).toInt());
        m_gamescopeCursorImage = QUrl(QStringLiteral("data:image/png;base64,") + message.at(5).toString());
        emit gamescopeCursorChanged();
        callRust("setGamescopePointerCaptured", {true});
        return;
    }
    if (!m_gamescopeMouseCaptured) return;
    if (m_gamescopeMousePosition != local) {
        m_gamescopeMousePosition = local;
        emit gamescopeCursorChanged();
    }
    const int detail = message.at(4).toInt();
    const bool press = kind == QLatin1String("press");
    if (detail >= 4 && detail <= 7) {
        if (press) {
            const QPoint delta(detail == 6 ? -120 : detail == 7 ? 120 : 0,
                detail == 4 ? 120 : detail == 5 ? -120 : 0);
            QWheelEvent event(local, global, {}, delta, m_gamescopeButtons, Qt::NoModifier, Qt::NoScrollPhase, false);
            QCoreApplication::sendEvent(m_window, &event);
        }
        return;
    }
    const Qt::MouseButton button = detail == 1 ? Qt::LeftButton : detail == 2 ? Qt::MiddleButton
        : detail == 3 ? Qt::RightButton : Qt::NoButton;
    const auto type = kind == QLatin1String("move") ? QEvent::MouseMove
        : press ? QEvent::MouseButtonPress : QEvent::MouseButtonRelease;
    if (button != Qt::NoButton) m_gamescopeButtons.setFlag(button, press);
    QMouseEvent event(type, local, local, global, button, m_gamescopeButtons, Qt::NoModifier);
    QCoreApplication::sendEvent(m_window, &event);
}

void DynaisQtBridge::setFullscreen(bool isFs) { callRust("setFullscreen", {isFs}); }
void DynaisQtBridge::setFullscreenInfo(bool isFs, const QString &winClass) {
    callRust("setFullscreenInfo", {isFs, winClass});
}
void DynaisQtBridge::setKWinFullscreenInfo(bool isFs, const QString &winClass, const QString &window, int pid, bool inZone) {
    callRust("setKWinFullscreenInfo", {isFs, winClass, window, pid, inZone});
}
void DynaisQtBridge::setGnomeFullscreenInfo(bool isFs, const QString &winClass, const QString &window, int pid, bool inZone) {
    callRust("setGnomeFullscreenInfo", {isFs, winClass, window, pid, inZone});
}
void DynaisQtBridge::setGnomeBridgeDisabled() { callRust("setGnomeBridgeDisabled"); }
void DynaisQtBridge::setCursorPeek(bool peek) { callRust("setCursorPeek", {peek}); }
void DynaisQtBridge::setDesktopFocused(bool focused) { callRust("setDesktopFocused", {focused}); }
void DynaisQtBridge::requestWindowActivate() {
    if (m_window && !fullscreenActive()) {
        m_window->requestActivate();
    }
}
void DynaisQtBridge::onDesktopSearchTyped(const QString &term) {
    callRust("onDesktopSearchTyped", {term});
}
void DynaisQtBridge::onKGlobalAccelPressed(const QString &componentUnique, const QString &actionUnique, qlonglong) {
    if (componentUnique == QLatin1String("dynais")) {
        callRust("onGlobalHotkey", {actionUnique});
    }
}
void DynaisQtBridge::onKdeBrightnessChanged(int value) {
    callRust("onKdeBrightnessChanged", {value});
}
void DynaisQtBridge::setSearchQuery(const QString &q) { callRust("setSearchQuery", {q}); }
void DynaisQtBridge::clearSearch() { callRust("clearSearch"); }
void DynaisQtBridge::executeSearchResult(const QString &cmd) { callRust("executeSearchResult", {cmd}); }
void DynaisQtBridge::swapActiveTask() { callRust("swapActiveTask"); }
void DynaisQtBridge::cycleTask(int delta) { callRust("cycleTask", {delta}); }
void DynaisQtBridge::selectTask(const QString &key) { callRust("selectTask", {key}); }
void DynaisQtBridge::setHovered(bool hovered) { callRust("setHovered", {hovered}); }
void DynaisQtBridge::openMediaExpanded() { callRust("openMediaExpanded"); }
void DynaisQtBridge::onPillClicked() { callRust("onPillClicked"); }
void DynaisQtBridge::closeControlCenter() { callRust("closeControlCenter"); }
void DynaisQtBridge::dismissNotification() { callRust("dismissNotification"); }
void DynaisQtBridge::setAppNotifRule(const QString &appKey, const QString &appLabel, const QString &iconUrl, const QString &mode) {
    callRust("setAppNotifRule", {appKey, appLabel, iconUrl, mode});
}
void DynaisQtBridge::invokeCurrentNotificationAction(const QString &actionKey) { callRust("invokeCurrentNotificationAction", {actionKey}); }
void DynaisQtBridge::activateCurrentNotification() { callRust("activateCurrentNotification"); }
void DynaisQtBridge::invokeHistoryNotificationAction(int histId, const QString &actionKey) { callRust("invokeHistoryNotificationAction", {histId, actionKey}); }
void DynaisQtBridge::activateHistoryNotification(int histId) { callRust("activateHistoryNotification", {histId}); }
void DynaisQtBridge::removeNotification(int notifId) { callRust("removeNotification", {notifId}); }
void DynaisQtBridge::clearNotifications() { callRust("clearNotifications"); }

void DynaisQtBridge::calChangeMonth(int delta) { callRust("calChangeMonth", {delta}); }
void DynaisQtBridge::calSelectDate(const QString &dateStr) { callRust("calSelectDate", {dateStr}); }
void DynaisQtBridge::calAddEvent(const QString &timeStr, const QString &title) { callRust("calAddEvent", {timeStr, title}); }
void DynaisQtBridge::calToggleEventDone(int eventId) { callRust("calToggleEventDone", {eventId}); }
void DynaisQtBridge::calRemoveEvent(int eventId) { callRust("calRemoveEvent", {eventId}); }
void DynaisQtBridge::setCalInputActive(bool active) { callRust("setCalInputActive", {active}); }

void DynaisQtBridge::setCcEditActive(bool active) { callRust("setCcEditActive", {active}); }
void DynaisQtBridge::beginCcEdit() { callRust("beginCcEdit"); }
void DynaisQtBridge::saveCcEdit() { callRust("saveCcEdit"); }
void DynaisQtBridge::cancelCcEdit() { callRust("cancelCcEdit"); }
void DynaisQtBridge::moveCcTab(int idx, int delta) { callRust("moveCcTab", {idx, delta}); }
void DynaisQtBridge::setCcTileStyle(const QString &page, const QString &style) { callRust("setCcTileStyle", {page, style}); }
void DynaisQtBridge::setCcShortcutSize(const QString &size) { callRust("setCcShortcutSize", {size}); }
void DynaisQtBridge::toggleShortcutLabels() { callRust("toggleShortcutLabels"); }
void DynaisQtBridge::toggleCcTileLabels() { callRust("toggleCcTileLabels"); }
void DynaisQtBridge::onOutsideWindowClicked() { callRust("onOutsideWindowClicked"); }
void DynaisQtBridge::moveCcTile(const QString &page, int idx, int delta) { callRust("moveCcTile", {page, idx, delta}); }
void DynaisQtBridge::moveCcSection(const QString &page, int idx, int delta) { callRust("moveCcSection", {page, idx, delta}); }
void DynaisQtBridge::toggleCcSection(const QString &page, const QString &secId) { callRust("toggleCcSection", {page, secId}); }
void DynaisQtBridge::moveAppShortcut(int idx, int delta) { callRust("moveAppShortcut", {idx, delta}); }
void DynaisQtBridge::resetCcLayout() { callRust("resetCcLayout"); }

void DynaisQtBridge::openSubMenu(const QString &menuName) { callRust("openSubMenu", {menuName}); }
void DynaisQtBridge::closeSubMenu() { callRust("closeSubMenu"); }
void DynaisQtBridge::toggleBtHideUnnamed() { callRust("toggleBtHideUnnamed"); }
void DynaisQtBridge::setWifiPasswordSsid(const QString &ssid) { callRust("setWifiPasswordSsid", {ssid}); }
void DynaisQtBridge::scanWifi(bool forceRescan) { callRust("scanWifi", {forceRescan}); }
void DynaisQtBridge::clickWifiNetwork(const QString &ssid, bool connected, bool needsPassword) {
    callRust("clickWifiNetwork", {ssid, connected, needsPassword});
}
void DynaisQtBridge::connectWifiWithPassword(const QString &ssid, const QString &password) {
    callRust("connectWifiWithPassword", {ssid, password});
}
void DynaisQtBridge::scanBluetooth(bool forceRescan) { callRust("scanBluetooth", {forceRescan}); }
void DynaisQtBridge::toggleBtDevice(const QString &mac, bool connected) { callRust("toggleBtDevice", {mac, connected}); }
void DynaisQtBridge::refreshAudioDevices() { callRust("refreshAudioDevices"); }
void DynaisQtBridge::setDefaultAudioOutput(const QString &name) { callRust("setDefaultAudioOutput", {name}); }
void DynaisQtBridge::setDefaultAudioInput(const QString &name) { callRust("setDefaultAudioInput", {name}); }
void DynaisQtBridge::setMicVolume(int pct) { callRust("setMicVolume", {pct}); }
void DynaisQtBridge::toggleMicMute() { callRust("toggleMicMute"); }
void DynaisQtBridge::refreshDisplays() { callRust("refreshDisplays"); }
void DynaisQtBridge::applyDisplayConfig(
    const QString &backend,
    const QString &outputName,
    const QString &resWh,
    double hz,
    const QString &modeId,
    const QString &rotation
) {
    callRust("applyDisplayConfig", {backend, outputName, resWh, hz, modeId, rotation});
}
void DynaisQtBridge::confirmDisplayChange() { callRust("confirmDisplayChange"); }
void DynaisQtBridge::revertDisplayChange() { callRust("revertDisplayChange"); }
void DynaisQtBridge::toggleCaffeine() { callRust("toggleCaffeine"); }
void DynaisQtBridge::cyclePowerProfile() { callRust("cyclePowerProfile"); }

void DynaisQtBridge::openGuiSettings() { callRust("openGuiSettings"); }
void DynaisQtBridge::launchShortcut(const QString &cmd) { callRust("launchShortcut", {cmd}); }
void DynaisQtBridge::powerAction(const QString &action) { callRust("powerAction", {action}); }
void DynaisQtBridge::scrollVolume(int delta) { callRust("scrollVolume", {delta}); }
void DynaisQtBridge::setSystemVolume(int pct) { callRust("setSystemVolume", {pct}); }
void DynaisQtBridge::toggleMute() { callRust("toggleMute"); }
void DynaisQtBridge::setSystemBrightness(int pct) { callRust("setSystemBrightness", {pct}); }
void DynaisQtBridge::toggleWifi() { callRust("toggleWifi"); }
void DynaisQtBridge::toggleBluetooth() { callRust("toggleBluetooth"); }
void DynaisQtBridge::toggleDarkTheme() { callRust("toggleDarkTheme"); }
void DynaisQtBridge::toggleHotspot() { callRust("toggleHotspot"); }
void DynaisQtBridge::toggleNightLight() { callRust("toggleNightLight"); }
void DynaisQtBridge::toggleAirplaneMode() { callRust("toggleAirplaneMode"); }
void DynaisQtBridge::toggleDnd() { callRust("toggleDnd"); }

void DynaisQtBridge::setTaskManagerActive(bool active) { callRust("setTaskManagerActive", {active}); }
void DynaisQtBridge::setTaskSort(const QString &sortKey) { callRust("setTaskSort", {sortKey}); }
void DynaisQtBridge::refreshTaskManager() { callRust("refreshTaskManager"); }
void DynaisQtBridge::taskAction(const QString &pidsCsv, const QString &action) { callRust("taskAction", {pidsCsv, action}); }
void DynaisQtBridge::copyText(const QString &txt) {
    if (QClipboard *cb = QGuiApplication::clipboard()) {
        if (!txt.isEmpty()) cb->setText(txt);
    }
}

void DynaisQtBridge::mediaPlayPause() { callRust("mediaPlayPause"); }
void DynaisQtBridge::mediaNext() { callRust("mediaNext"); }
void DynaisQtBridge::mediaPrev() { callRust("mediaPrev"); }
void DynaisQtBridge::seekMediaRatio(double ratio) { callRust("seekMediaRatio", {ratio}); }

// ---------------------------------------------------------------------------
// C FFI Functions Called from Rust
// ---------------------------------------------------------------------------

static QVariant unwrapDbusVariant(const QVariant &v) {
    if (v.userType() == qMetaTypeId<QDBusVariant>()) {
        return v.value<QDBusVariant>().variant();
    }
    return v;
}

void KRunnerFdoAdaptor::ActivateAction(
    const QString &action_name,
    const QVariantList &parameter,
    const QVariantMap &
) {
    if (action_name == QLatin1String("Query") && !parameter.isEmpty()) {
        QVariant unwrapped = unwrapDbusVariant(parameter.first());
        m_bridge->onDesktopSearchTyped(unwrapped.toString());
    } else {
        m_bridge->onDesktopSearchTyped(QString());
    }
}

static QVariantMap decodeDbusVarMap(const QVariant &raw) {
    QVariant u = unwrapDbusVariant(raw);
    if (u.typeId() == QMetaType::QVariantMap) {
        return u.toMap();
    }
    if (u.userType() == qMetaTypeId<QDBusArgument>()) {
        const QDBusArgument arg = u.value<QDBusArgument>();
        if (arg.currentType() == QDBusArgument::MapType) {
            return qdbus_cast<QVariantMap>(arg);
        }
    }
    return QVariantMap();
}

struct MutterMonSpec {
    QString connector;
    QString modeId;
    QVariantMap props;
};
Q_DECLARE_METATYPE(MutterMonSpec)

static QDBusArgument &operator<<(QDBusArgument &arg, const MutterMonSpec &m) {
    arg.beginStructure();
    arg << m.connector << m.modeId << m.props;
    arg.endStructure();
    return arg;
}
static const QDBusArgument &operator>>(const QDBusArgument &arg, MutterMonSpec &m) {
    arg.beginStructure();
    arg >> m.connector >> m.modeId >> m.props;
    arg.endStructure();
    return arg;
}

struct MutterLogicalSpec {
    int x = 0;
    int y = 0;
    double scale = 1.0;
    uint transform = 0;
    bool primary = false;
    QList<MutterMonSpec> monitors;
};
Q_DECLARE_METATYPE(MutterLogicalSpec)

static QDBusArgument &operator<<(QDBusArgument &arg, const MutterLogicalSpec &lm) {
    arg.beginStructure();
    arg << lm.x << lm.y << lm.scale << lm.transform << lm.primary << lm.monitors;
    arg.endStructure();
    return arg;
}
static const QDBusArgument &operator>>(const QDBusArgument &arg, MutterLogicalSpec &lm) {
    arg.beginStructure();
    arg >> lm.x >> lm.y >> lm.scale >> lm.transform >> lm.primary >> lm.monitors;
    arg.endStructure();
    return arg;
}

extern "C" {

void qt_bridge_push_patch(uint32_t sig_mask, int task_switch_dir, const char *json_ptr, size_t json_len) {
    if (!g_bridge) return;
    QByteArray bytes(json_ptr ? json_ptr : "", static_cast<qsizetype>(json_len));
    if (QThread::currentThread() == g_bridge->thread()) {
        g_bridge->applyPatch(sig_mask, task_switch_dir, bytes);
    } else {
        QMetaObject::invokeMethod(
            g_bridge,
            [sig_mask, task_switch_dir, bytes]() {
                if (g_bridge) g_bridge->applyPatch(sig_mask, task_switch_dir, bytes);
            },
            Qt::QueuedConnection
        );
    }
}

void qt_bridge_arm_timer(int timer_id, int interval_ms, bool single_shot) {
    if (!g_bridge) return;
    if (QThread::currentThread() == g_bridge->thread()) {
        g_bridge->armTimer(timer_id, interval_ms, single_shot);
    } else {
        QMetaObject::invokeMethod(
            g_bridge,
            [timer_id, interval_ms, single_shot]() {
                if (g_bridge) g_bridge->armTimer(timer_id, interval_ms, single_shot);
            },
            Qt::QueuedConnection
        );
    }
}

void qt_bridge_stop_timer(int timer_id) {
    if (!g_bridge) return;
    if (QThread::currentThread() == g_bridge->thread()) {
        g_bridge->stopTimer(timer_id);
    } else {
        QMetaObject::invokeMethod(
            g_bridge,
            [timer_id]() {
                if (g_bridge) g_bridge->stopTimer(timer_id);
            },
            Qt::QueuedConnection
        );
    }
}

void qt_set_clipboard_text(const char *txt_utf8) {
    if (!g_bridge || !txt_utf8) return;
    QString s = QString::fromUtf8(txt_utf8);
    QMetaObject::invokeMethod(
        g_bridge,
        [s]() {
            if (QClipboard *cb = QGuiApplication::clipboard()) {
                cb->setText(s);
            }
        },
        Qt::AutoConnection
    );
}

const char *qt_resolve_theme_icon(const char *icon_name_utf8, const char *out_png_utf8) {
    if (!icon_name_utf8 || !out_png_utf8) return nullptr;
    const QString name = QString::fromUtf8(icon_name_utf8);
    thread_local QByteArray result;
    auto *app = QCoreApplication::instance();
    if (app && QThread::currentThread() == app->thread()) {
        const QIcon icon = QIcon::fromTheme(name);
        if (!icon.isNull()) {
            QSaveFile out(QString::fromUtf8(out_png_utf8));
            if (out.open(QIODevice::WriteOnly) && icon.pixmap(64, 64).save(&out, "PNG") && out.commit()) {
                result = out_png_utf8;
                return result.constData();
            }
        }
    }

    // The sampler can hold Rust state locks. Use filesystem paths on workers
    // so icon lookup never needs a blocking round trip to the GUI thread.
    static const auto directories = [] {
        QStringList roots{QDir::homePath() + QStringLiteral("/.local/share/icons"),
                          QDir::homePath() + QStringLiteral("/.icons")};
        for (const auto &base : QStandardPaths::standardLocations(QStandardPaths::GenericDataLocation)) {
            roots << base + QStringLiteral("/icons") << base + QStringLiteral("/pixmaps");
        }
        roots << QStringLiteral("/usr/share/icons") << QStringLiteral("/usr/local/share/icons")
              << QStringLiteral("/var/lib/flatpak/exports/share/icons") << QStringLiteral("/usr/share/pixmaps");
        roots.removeDuplicates();
        QStringList paths;
        for (const auto &root : roots) {
            for (const auto *context : {"hicolor/128x128/apps",
                                        "hicolor/64x64/apps",
                                        "hicolor/48x48/apps",
                                        "hicolor/256x256/apps",
                                        "hicolor/scalable/apps",
                                        "breeze-dark/apps/48",
                                        "breeze/apps/48",
                                        "Adwaita/scalable/apps",
                                        "Papirus/64x64/apps",
                                        "hicolor/scalable/mimetypes",
                                        "hicolor/scalable/categories",
                                        "hicolor/scalable/status",
                                        "hicolor/scalable/devices",
                                        "hicolor/48x48/mimetypes",
                                        "hicolor/48x48/categories",
                                        "hicolor/48x48/status",
                                        "hicolor/48x48/devices",
                                        "breeze/mimetypes/64",
                                        "breeze/categories/32",
                                        "breeze/status/22",
                                        "breeze/devices/64",
                                        "Adwaita/scalable/mimetypes",
                                        "Adwaita/scalable/categories",
                                        "Adwaita/scalable/status",
                                        "Adwaita/scalable/devices",
                                        ""}) {
                const auto dir = QDir(root).filePath(QString::fromLatin1(context));
                if (QFileInfo(dir).isDir()) paths << dir;
            }
        }
        return paths;
    }();
    for (const auto &dir : directories) {
        for (const auto *extension : {".png", ".svg", ".xpm"}) {
            const auto file = QDir(dir).filePath(name + QLatin1String(extension));
            if (QFileInfo(file).isFile()) {
                result = file.toUtf8();
                return result.constData();
            }
        }
    }
    return nullptr;
}

void qt_extract_colors_from_image(
    const char *img_path_utf8,
    const char *fallback_utf8,
    char *out_c1_buf,
    char *out_c2_buf
) {
    QString fb = QString::fromUtf8(fallback_utf8 ? fallback_utf8 : "#89b4fa");
    auto writeDefaults = [&]() {
        QByteArray b1 = fb.toUtf8();
        std::strncpy(out_c1_buf, b1.constData(), 15);
        out_c1_buf[15] = '\0';
        std::strcpy(out_c2_buf, "#cba6f7");
    };

    if (!img_path_utf8 || !*img_path_utf8) {
        writeDefaults();
        return;
    }
    const QImage small = readCover(QString::fromUtf8(img_path_utf8)).samples;
    if (small.isNull()) {
        writeDefaults();
        return;
    }
    struct ScoredCol {
        double score;
        int h;
        QColor col;
    };
    std::vector<ScoredCol> scored;
    scored.reserve(400);

    for (int y = 0; y < small.height(); ++y) {
        for (int x = 0; x < small.width(); ++x) {
            QColor c = small.pixelColor(x, y);
            if (c.alpha() < 128) continue;
            int h = 0, s = 0, v = 0, a = 0;
            c.getHsv(&h, &s, &v, &a);
            if (v < 45 || (s < 35 && v > 210)) continue;
            double sc = (s * 1.6) + (v * 0.5);
            scored.push_back({sc, h, c});
        }
    }
    if (scored.empty()) {
        writeDefaults();
        return;
    }
    std::sort(scored.begin(), scored.end(), [](const ScoredCol &a, const ScoredCol &b) {
        return a.score > b.score;
    });

    QColor c1 = scored[0].col;
    int h1 = scored[0].h;
    QColor c2;
    bool foundC2 = false;
    for (size_t i = 1; i < scored.size(); ++i) {
        int h = scored[i].h;
        int diff = (h >= 0 && h1 >= 0) ? std::min(std::abs(h - h1), 360 - std::abs(h - h1)) : 0;
        if (diff >= 35) {
            c2 = scored[i].col;
            foundC2 = true;
            break;
        }
    }
    if (!foundC2) {
        c2 = QColor::fromHsv(
            (std::max(0, h1) + 45) % 360,
            std::min(255, std::max(160, c1.saturation())),
            std::min(255, std::max(180, c1.value()))
        );
    }

    QByteArray b1 = c1.name().toUtf8();
    QByteArray b2 = c2.name().toUtf8();
    std::strncpy(out_c1_buf, b1.constData(), 15);
    out_c1_buf[15] = '\0';
    std::strncpy(out_c2_buf, b2.constData(), 15);
    out_c2_buf[15] = '\0';
}

void qt_get_window_screen_geom(double *out_root_w, double *out_sw, double *out_sh) {
    *out_root_w = 680.0;
    *out_sw = 1920.0;
    *out_sh = 1080.0;
    if (!g_bridge || !g_bridge->window()) return;
    QQuickWindow *w = g_bridge->window();
    if (w->width() > 0) *out_root_w = static_cast<double>(w->width());
    if (QScreen *scr = w->screen()) {
        QRect g = scr->geometry();
        if (g.width() > 0 && g.height() > 0) {
            *out_sw = static_cast<double>(g.width());
            *out_sh = static_cast<double>(g.height());
        }
    }
}

void qt_post_synthetic_mouse(double local_x, double local_y, uint32_t btn_mask, uint32_t prev_mask) {
    if (!g_bridge || !g_bridge->window()) return;
    QQuickWindow *win = g_bridge->window();
    QPointF pos(local_x, local_y);
    Qt::MouseButtons btns = Qt::NoButton;
    if (btn_mask & (1u << 8)) btns |= Qt::LeftButton;
    if (btn_mask & (1u << 9)) btns |= Qt::MiddleButton;
    if (btn_mask & (1u << 10)) btns |= Qt::RightButton;

    QCoreApplication::postEvent(
        win,
        new QMouseEvent(QEvent::MouseMove, pos, pos, Qt::NoButton, btns, Qt::NoModifier)
    );

    const std::pair<uint32_t, Qt::MouseButton> checks[] = {
        {1u << 8, Qt::LeftButton},
        {1u << 9, Qt::MiddleButton},
        {1u << 10, Qt::RightButton},
    };
    for (const auto &pr : checks) {
        bool wasDown = (prev_mask & pr.first) != 0;
        bool isDown = (btn_mask & pr.first) != 0;
        if (isDown && !wasDown) {
            QCoreApplication::postEvent(
                win,
                new QMouseEvent(QEvent::MouseButtonPress, pos, pos, pr.second, btns, Qt::NoModifier)
            );
        } else if (!isDown && wasDown) {
            QCoreApplication::postEvent(
                win,
                new QMouseEvent(QEvent::MouseButtonRelease, pos, pos, pr.second, btns, Qt::NoModifier)
            );
        }
    }
}

// --- Native Qt6DBus Helpers (MPRIS2, BlueZ, KDE Power/NightLight/KWin, Notifications) ---

static QVariant dbusGetProperty(QDBusConnection &bus, const QString &service, const QString &path, const QString &iface, const QString &prop) {
    QDBusMessage msg = QDBusMessage::createMethodCall(
        service, path, QStringLiteral("org.freedesktop.DBus.Properties"), QStringLiteral("Get")
    );
    msg << iface << prop;
    QDBusMessage reply = bus.call(msg, QDBus::Block, 600);
    if (reply.type() == QDBusMessage::ReplyMessage && !reply.arguments().isEmpty()) {
        return unwrapDbusVariant(reply.arguments().at(0));
    }
    return QVariant();
}

int qt_power_profile() {
    auto bus = QDBusConnection::systemBus();
    for (const auto *service : {"org.freedesktop.UPower.PowerProfiles", "net.hadess.PowerProfiles"}) {
        QString iface = QString::fromLatin1(service);
        QString path = QLatin1Char('/') + QString(iface).replace(QLatin1Char('.'), QLatin1Char('/'));
        const QString profile = dbusGetProperty(bus, iface, path, iface, QStringLiteral("ActiveProfile")).toString();
        if (profile == QLatin1String("power-saver")) return 1;
        if (profile == QLatin1String("balanced")) return 2;
        if (profile == QLatin1String("performance")) return 3;
    }
    return 0;
}

bool qt_set_brightness(bool kde, int value) {
    const auto bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) return false;
    auto msg = kde ? QDBusMessage::createMethodCall(QStringLiteral("org.kde.Solid.PowerManagement"),
                         QStringLiteral("/org/kde/Solid/PowerManagement/Actions/BrightnessControl"),
                         QStringLiteral("org.kde.Solid.PowerManagement.Actions.BrightnessControl"), QStringLiteral("setBrightnessSilent"))
                   : QDBusMessage::createMethodCall(QStringLiteral("org.gnome.SettingsDaemon.Power"),
                         QStringLiteral("/org/gnome/SettingsDaemon/Power"), QStringLiteral("org.freedesktop.DBus.Properties"),
                         QStringLiteral("Set"));
    if (kde) msg << value;
    else msg << QStringLiteral("org.gnome.SettingsDaemon.Power.Screen") << QStringLiteral("Brightness")
             << QVariant::fromValue(QDBusVariant(value));
    return bus.send(msg);
}

void qt_send_mpris_method(const char *service, const char *method) {
    QDBusConnection::sessionBus().send(QDBusMessage::createMethodCall(QString::fromUtf8(service),
        QStringLiteral("/org/mpris/MediaPlayer2"), QStringLiteral("org.mpris.MediaPlayer2.Player"), QString::fromLatin1(method)));
}

size_t qt_mpris_poll_json(bool fetch_pos, char *out_buf, size_t out_cap) {
    thread_local QDBusConnection bus = QDBusConnection::connectToBus(QDBusConnection::SessionBus,
        QStringLiteral("dynais_mpris_%1").arg(reinterpret_cast<quintptr>(QThread::currentThreadId())));
    if (!bus.isConnected() || !bus.interface()) return 0;
    QStringList names;
    bool known;
    {
        QMutexLocker guard(&mediaNamesMutex);
        names = mediaNames;
        known = mediaNamesKnown;
    }
    if (!known) {
        const auto reply = bus.interface()->registeredServiceNames();
        if (!reply.isValid()) return 0;
        names = reply.value();
    }
    QJsonArray arr;
    for (const QString &srv : names) {
        if (!srv.startsWith(QLatin1String("org.mpris.MediaPlayer2."))) continue;

        const auto path = QStringLiteral("/org/mpris/MediaPlayer2");
        const auto playerIface = QStringLiteral("org.mpris.MediaPlayer2.Player");
        const auto rootIface = QStringLiteral("org.mpris.MediaPlayer2");
        const auto getAll = [&](const QString &iface) {
            auto msg = QDBusMessage::createMethodCall(srv, path, QStringLiteral("org.freedesktop.DBus.Properties"),
                                                       QStringLiteral("GetAll"));
            msg << iface;
            const auto reply = bus.call(msg, QDBus::Block, 600);
            return reply.type() == QDBusMessage::ReplyMessage ? decodeDbusVarMap(reply.arguments().value(0)) : QVariantMap();
        };
        const auto property = [&](const QVariantMap &values, const QString &iface, const QString &key) {
            // Some players expose a property through Get only.
            const auto it = values.constFind(key);
            return it != values.cend() ? unwrapDbusVariant(*it) : dbusGetProperty(bus, srv, path, iface, key);
        };
        const auto player = getAll(playerIface);
        const auto status = property(player, playerIface, QStringLiteral("PlaybackStatus")).toString();
        if (status != QLatin1String("Playing") && status != QLatin1String("Paused")) continue;
        const auto meta = decodeDbusVarMap(property(player, playerIface, QStringLiteral("Metadata")));
        const auto info = getAll(rootIface);
        const auto de = property(info, rootIface, QStringLiteral("DesktopEntry")).toString();
        const auto ident = property(info, rootIface, QStringLiteral("Identity")).toString();

        QString title = unwrapDbusVariant(meta.value(QStringLiteral("xesam:title"))).toString();
        if (title.isEmpty()) title = QStringLiteral("Medya");

        QString artist;
        QVariant rawArtists = unwrapDbusVariant(meta.value(QStringLiteral("xesam:artist")));
        QStringList artistList = rawArtists.toStringList();
        if (!artistList.isEmpty()) {
            artist = artistList.first();
        } else {
            artist = rawArtists.toString();
        }

        QString artUrl = unwrapDbusVariant(meta.value(QStringLiteral("mpris:artUrl"))).toString();

        QString trackId;
        QVariant rawTid = unwrapDbusVariant(meta.value(QStringLiteral("mpris:trackid")));
        if (rawTid.userType() == qMetaTypeId<QDBusObjectPath>()) {
            trackId = rawTid.value<QDBusObjectPath>().path();
        } else {
            trackId = rawTid.toString();
        }

        qint64 lenUs = unwrapDbusVariant(meta.value(QStringLiteral("mpris:length"))).toLongLong();
        qint64 posUs = 0;
        if (fetch_pos) {
            posUs = property(player, playerIface, QStringLiteral("Position")).toLongLong();
        }

        QJsonObject obj;
        obj.insert(QStringLiteral("service"), srv);
        obj.insert(QStringLiteral("status"), status);
        obj.insert(QStringLiteral("de"), de);
        obj.insert(QStringLiteral("ident"), ident);
        obj.insert(QStringLiteral("title"), title);
        obj.insert(QStringLiteral("artist"), artist);
        obj.insert(QStringLiteral("art_url"), artUrl);
        obj.insert(QStringLiteral("track_id"), trackId);
        obj.insert(QStringLiteral("len_us"), static_cast<qint64>(std::max<qint64>(0, lenUs)));
        obj.insert(QStringLiteral("pos_us"), static_cast<qint64>(std::max<qint64>(0, posUs)));
        arr.append(obj);
    }

    QByteArray json = QJsonDocument(arr).toJson(QJsonDocument::Compact);
    if (static_cast<size_t>(json.size()) + 1 > out_cap) return 0;
    std::memcpy(out_buf, json.constData(), static_cast<size_t>(json.size()));
    out_buf[json.size()] = '\0';
    return static_cast<size_t>(json.size());
}

void qt_mpris_seek(const char *service_utf8, const char *track_id_utf8, int64_t target_us, int64_t delta_us) {
    if (!service_utf8 || !*service_utf8) return;
    QDBusConnection bus = QDBusConnection::sessionBus();
    QString srv = QString::fromUtf8(service_utf8);
    QString tid = QString::fromUtf8(track_id_utf8 ? track_id_utf8 : "");

    if (tid.startsWith(QLatin1Char('/'))) {
        QDBusMessage setPos = QDBusMessage::createMethodCall(
            srv, QStringLiteral("/org/mpris/MediaPlayer2"),
            QStringLiteral("org.mpris.MediaPlayer2.Player"), QStringLiteral("SetPosition")
        );
        setPos << QVariant::fromValue(QDBusObjectPath(tid)) << static_cast<qlonglong>(target_us);
        QDBusMessage rep = bus.call(setPos, QDBus::Block, 500);
        if (rep.type() == QDBusMessage::ReplyMessage) return;
    }

    QDBusMessage seekMsg = QDBusMessage::createMethodCall(
        srv, QStringLiteral("/org/mpris/MediaPlayer2"),
        QStringLiteral("org.mpris.MediaPlayer2.Player"), QStringLiteral("Seek")
    );
    seekMsg << static_cast<qlonglong>(delta_us);
    bus.call(seekMsg, QDBus::Block, 500);
}

size_t qt_bluez_collect_json(char *out_buf, size_t out_cap) {
    QDBusConnection bus = QDBusConnection::systemBus();
    if (!bus.isConnected()) return 0;

    QDBusMessage msg = QDBusMessage::createMethodCall(
        QStringLiteral("org.bluez"), QStringLiteral("/"),
        QStringLiteral("org.freedesktop.DBus.ObjectManager"), QStringLiteral("GetManagedObjects")
    );
    QDBusMessage rep = bus.call(msg, QDBus::Block, 1200);
    if (rep.type() != QDBusMessage::ReplyMessage || rep.arguments().isEmpty()) return 0;

    const QVariant first = rep.arguments().at(0);
    if (first.userType() != qMetaTypeId<QDBusArgument>()) return 0;
    const QDBusArgument rootArg = first.value<QDBusArgument>();
    if (rootArg.currentType() != QDBusArgument::MapType) return 0;

    QJsonArray devs;
    rootArg.beginMap();
    while (!rootArg.atEnd()) {
        rootArg.beginMapEntry();
        QDBusObjectPath objPath;
        rootArg >> objPath;
        rootArg.beginMap();
        bool hasDev = false;
        QJsonObject d;
        int batteryPct = -1;
        while (!rootArg.atEnd()) {
            rootArg.beginMapEntry();
            QString ifaceName;
            QVariantMap props;
            rootArg >> ifaceName >> props;
            rootArg.endMapEntry();

            if (ifaceName == QLatin1String("org.bluez.Device1")) {
                QString mac = unwrapDbusVariant(props.value(QStringLiteral("Address"))).toString().trimmed();
                if (!mac.isEmpty()) {
                    hasDev = true;
                    d.insert(QStringLiteral("mac"), mac);
                    d.insert(QStringLiteral("name"), unwrapDbusVariant(props.value(QStringLiteral("Name"))).toString().trimmed());
                    d.insert(QStringLiteral("alias"), unwrapDbusVariant(props.value(QStringLiteral("Alias"))).toString().trimmed());
                    d.insert(QStringLiteral("connected"), unwrapDbusVariant(props.value(QStringLiteral("Connected"))).toBool());
                    d.insert(QStringLiteral("paired"), unwrapDbusVariant(props.value(QStringLiteral("Paired"))).toBool());
                    int rssi = props.contains(QStringLiteral("RSSI"))
                        ? unwrapDbusVariant(props.value(QStringLiteral("RSSI"))).toInt()
                        : -100;
                    d.insert(QStringLiteral("rssi"), rssi);
                }
            } else if (ifaceName == QLatin1String("org.bluez.Battery1")) {
                if (props.contains(QStringLiteral("Percentage"))) {
                    int pct = unwrapDbusVariant(props.value(QStringLiteral("Percentage"))).toInt();
                    if (pct >= 0 && pct <= 100) {
                        batteryPct = pct;
                    }
                }
            }
        }
        rootArg.endMap();
        rootArg.endMapEntry();
        if (hasDev) {
            d.insert(QStringLiteral("battery"), batteryPct);
            devs.append(d);
        }
    }
    rootArg.endMap();

    QByteArray json = QJsonDocument(devs).toJson(QJsonDocument::Compact);
    if (static_cast<size_t>(json.size()) + 1 > out_cap) return 0;
    std::memcpy(out_buf, json.constData(), static_cast<size_t>(json.size()));
    out_buf[json.size()] = '\0';
    return static_cast<size_t>(json.size());
}

bool qt_bluez_set_discovery(bool start) {
    QDBusConnection bus = QDBusConnection::systemBus();
    if (!bus.isConnected()) return false;

    QDBusMessage msg = QDBusMessage::createMethodCall(
        QStringLiteral("org.bluez"), QStringLiteral("/"),
        QStringLiteral("org.freedesktop.DBus.ObjectManager"), QStringLiteral("GetManagedObjects")
    );
    QDBusMessage rep = bus.call(msg, QDBus::Block, 1200);
    if (rep.type() != QDBusMessage::ReplyMessage || rep.arguments().isEmpty()) return false;

    const QVariant first = rep.arguments().at(0);
    if (first.userType() != qMetaTypeId<QDBusArgument>()) return false;
    const QDBusArgument rootArg = first.value<QDBusArgument>();
    if (rootArg.currentType() != QDBusArgument::MapType) return false;

    bool okAny = false;
    rootArg.beginMap();
    while (!rootArg.atEnd()) {
        rootArg.beginMapEntry();
        QDBusObjectPath objPath;
        rootArg >> objPath;
        rootArg.beginMap();
        while (!rootArg.atEnd()) {
            rootArg.beginMapEntry();
            QString ifaceName;
            QVariantMap props;
            rootArg >> ifaceName >> props;
            rootArg.endMapEntry();

            if (ifaceName == QLatin1String("org.bluez.Adapter1")) {
                QString p = objPath.path();
                if (start) {
                    if (!unwrapDbusVariant(props.value(QStringLiteral("Powered"))).toBool()) {
                        QDBusMessage setPow = QDBusMessage::createMethodCall(
                            QStringLiteral("org.bluez"), p,
                            QStringLiteral("org.freedesktop.DBus.Properties"), QStringLiteral("Set")
                        );
                        setPow << QStringLiteral("org.bluez.Adapter1")
                               << QStringLiteral("Powered")
                               << QVariant::fromValue(QDBusVariant(true));
                        bus.call(setPow, QDBus::Block, 600);
                    }
                    QVariantMap filter;
                    filter.insert(QStringLiteral("Transport"), QStringLiteral("auto"));
                    QDBusMessage setFlt = QDBusMessage::createMethodCall(
                        QStringLiteral("org.bluez"), p,
                        QStringLiteral("org.bluez.Adapter1"), QStringLiteral("SetDiscoveryFilter")
                    );
                    setFlt << filter;
                    bus.call(setFlt, QDBus::Block, 600);

                    if (!unwrapDbusVariant(props.value(QStringLiteral("Discovering"))).toBool()) {
                        QDBusMessage stMsg = QDBusMessage::createMethodCall(
                            QStringLiteral("org.bluez"), p,
                            QStringLiteral("org.bluez.Adapter1"), QStringLiteral("StartDiscovery")
                        );
                        bus.call(stMsg, QDBus::Block, 800);
                    }
                    okAny = true;
                } else {
                    QDBusMessage spMsg = QDBusMessage::createMethodCall(
                        QStringLiteral("org.bluez"), p,
                        QStringLiteral("org.bluez.Adapter1"), QStringLiteral("StopDiscovery")
                    );
                    bus.call(spMsg, QDBus::Block, 600);
                    okAny = true;
                }
            }
        }
        rootArg.endMap();
        rootArg.endMapEntry();
    }
    rootArg.endMap();
    return okAny;
}

bool qt_kde_get_brightness(int *out_cur, int *out_max) {
    QDBusConnection bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) return false;
    QDBusMessage m1 = QDBusMessage::createMethodCall(
        QStringLiteral("org.kde.Solid.PowerManagement"),
        QStringLiteral("/org/kde/Solid/PowerManagement/Actions/BrightnessControl"),
        QStringLiteral("org.kde.Solid.PowerManagement.Actions.BrightnessControl"),
        QStringLiteral("brightness")
    );
    QDBusMessage r1 = bus.call(m1, QDBus::Block, 500);
    QDBusMessage m2 = QDBusMessage::createMethodCall(
        QStringLiteral("org.kde.Solid.PowerManagement"),
        QStringLiteral("/org/kde/Solid/PowerManagement/Actions/BrightnessControl"),
        QStringLiteral("org.kde.Solid.PowerManagement.Actions.BrightnessControl"),
        QStringLiteral("brightnessMax")
    );
    QDBusMessage r2 = bus.call(m2, QDBus::Block, 500);
    if (r1.type() == QDBusMessage::ReplyMessage && !r1.arguments().isEmpty() &&
        r2.type() == QDBusMessage::ReplyMessage && !r2.arguments().isEmpty()) {
        int cur = r1.arguments().at(0).toInt();
        int mx = r2.arguments().at(0).toInt();
        if (mx > 0) {
            *out_cur = cur;
            *out_max = mx;
            return true;
        }
    }
    return false;
}

bool qt_kde_nightlight_preview(bool enable) {
    QDBusConnection bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) return false;
    QDBusMessage msg = QDBusMessage::createMethodCall(
        QStringLiteral("org.kde.KWin.NightLight"),
        QStringLiteral("/org/kde/KWin/NightLight"),
        QStringLiteral("org.kde.KWin.NightLight"),
        enable ? QStringLiteral("preview") : QStringLiteral("stopPreview")
    );
    if (enable) {
        msg << static_cast<uint>(4000);
    }
    QDBusMessage rep = bus.call(msg, QDBus::Block, 700);
    return rep.type() == QDBusMessage::ReplyMessage;
}

size_t qt_mutter_collect_json(char *out_buf, size_t out_cap) {
    QDBusConnection bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) return 0;

    QDBusMessage msg = QDBusMessage::createMethodCall(
        QStringLiteral("org.gnome.Mutter.DisplayConfig"),
        QStringLiteral("/org/gnome/Mutter/DisplayConfig"),
        QStringLiteral("org.gnome.Mutter.DisplayConfig"),
        QStringLiteral("GetCurrentState")
    );
    QDBusMessage rep = bus.call(msg, QDBus::Block, 1000);
    if (rep.type() != QDBusMessage::ReplyMessage || rep.arguments().size() < 4) return 0;

    // Parse logical monitors first to map connector -> (scale, transform)
    struct LogInfo {
        double scale = 1.0;
        uint transform = 0;
        bool active = false;
    };
    QMap<QString, LogInfo> logByConn;
    const QVariant vLog = rep.arguments().at(2);
    if (vLog.userType() == qMetaTypeId<QDBusArgument>()) {
        const QDBusArgument a2 = vLog.value<QDBusArgument>();
        if (a2.currentType() == QDBusArgument::ArrayType) {
            a2.beginArray();
            while (!a2.atEnd()) {
                a2.beginStructure();
                int lx = 0, ly = 0;
                double lscale = 1.0;
                uint ltrans = 0;
                bool lprim = false;
                a2 >> lx >> ly >> lscale >> ltrans >> lprim;
                a2.beginArray();
                while (!a2.atEnd()) {
                    a2.beginStructure();
                    QString mc, mv, mp, ms;
                    a2 >> mc >> mv >> mp >> ms;
                    a2.endStructure();
                    logByConn.insert(mc, {lscale, ltrans, true});
                }
                a2.endArray();
                QVariantMap lprops;
                a2 >> lprops;
                a2.endStructure();
            }
            a2.endArray();
        }
    }

    QJsonArray outArr;
    const QVariant vMons = rep.arguments().at(1);
    if (vMons.userType() != qMetaTypeId<QDBusArgument>()) return 0;
    const QDBusArgument a1 = vMons.value<QDBusArgument>();
    if (a1.currentType() != QDBusArgument::ArrayType) return 0;

    a1.beginArray();
    while (!a1.atEnd()) {
        a1.beginStructure();
        a1.beginStructure();
        QString conn, vendor, product, monSer;
        a1 >> conn >> vendor >> product >> monSer;
        a1.endStructure();

        QJsonArray modesArr;
        QString curModeId;
        a1.beginArray();
        while (!a1.atEnd()) {
            a1.beginStructure();
            QString mid;
            int mw = 0, mh = 0;
            double mhz = 60.0, prefScale = 1.0;
            QList<double> scales;
            QVariantMap mprops;
            a1 >> mid >> mw >> mh >> mhz >> prefScale >> scales >> mprops;
            a1.endStructure();

            bool isCur = unwrapDbusVariant(mprops.value(QStringLiteral("is-current"))).toBool();
            bool isPref = unwrapDbusVariant(mprops.value(QStringLiteral("is-preferred"))).toBool();
            bool isVrr = unwrapDbusVariant(mprops.value(QStringLiteral("refresh-rate-mode"))).toString() == QLatin1String("variable");
            if (isCur) curModeId = mid;

            QJsonArray scArr;
            for (double sc : scales) {
                if (sc >= 0.5 && sc <= 4.0) scArr.append(sc);
            }
            QJsonObject mobj;
            mobj.insert(QStringLiteral("id"), mid);
            mobj.insert(QStringLiteral("width"), mw);
            mobj.insert(QStringLiteral("height"), mh);
            mobj.insert(QStringLiteral("hz"), mhz);
            mobj.insert(QStringLiteral("isCurrent"), isCur);
            mobj.insert(QStringLiteral("isPreferred"), isPref);
            mobj.insert(QStringLiteral("isVrr"), isVrr);
            mobj.insert(QStringLiteral("scales"), scArr);
            modesArr.append(mobj);
        }
        a1.endArray();

        QVariantMap monProps;
        a1 >> monProps;
        a1.endStructure();

        if (logByConn.contains(conn) && !modesArr.isEmpty()) {
            const LogInfo li = logByConn.value(conn);
            QJsonObject o;
            o.insert(QStringLiteral("connector"), conn);
            o.insert(QStringLiteral("curModeId"), curModeId);
            o.insert(QStringLiteral("curScale"), li.scale);
            o.insert(QStringLiteral("curTransform"), static_cast<int>(li.transform));
            o.insert(QStringLiteral("modes"), modesArr);
            outArr.append(o);
        }
    }
    a1.endArray();

    QByteArray json = QJsonDocument(outArr).toJson(QJsonDocument::Compact);
    if (static_cast<size_t>(json.size()) + 1 > out_cap) return 0;
    std::memcpy(out_buf, json.constData(), static_cast<size_t>(json.size()));
    out_buf[json.size()] = '\0';
    return static_cast<size_t>(json.size());
}

bool qt_mutter_apply(
    const char *connector_utf8,
    const char *mode_id_utf8,
    double target_scale,
    uint32_t target_transform
) {
    if (!connector_utf8 || !mode_id_utf8) return false;
    QDBusConnection bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) return false;

    static bool s_mutterTypesReg = false;
    if (!s_mutterTypesReg) {
        qDBusRegisterMetaType<MutterMonSpec>();
        qDBusRegisterMetaType<QList<MutterMonSpec>>();
        qDBusRegisterMetaType<MutterLogicalSpec>();
        qDBusRegisterMetaType<QList<MutterLogicalSpec>>();
        s_mutterTypesReg = true;
    }

    QString targetConn = QString::fromUtf8(connector_utf8);
    QString targetModeId = QString::fromUtf8(mode_id_utf8);

    QDBusMessage getMsg = QDBusMessage::createMethodCall(
        QStringLiteral("org.gnome.Mutter.DisplayConfig"),
        QStringLiteral("/org/gnome/Mutter/DisplayConfig"),
        QStringLiteral("org.gnome.Mutter.DisplayConfig"),
        QStringLiteral("GetCurrentState")
    );
    QDBusMessage rep = bus.call(getMsg, QDBus::Block, 1000);
    if (rep.type() != QDBusMessage::ReplyMessage || rep.arguments().size() < 4) return false;

    uint serial = rep.arguments().at(0).toUInt();

    struct PhysModeInfo {
        int w = 1920;
        int h = 1080;
        double prefScale = 1.0;
        QList<double> scales;
    };
    struct PhysMonInfo {
        QString curModeId;
        QMap<QString, PhysModeInfo> modes;
        QVariantMap monProps;
    };
    QMap<QString, PhysMonInfo> physByConn;

    const QDBusArgument a1 = rep.arguments().at(1).value<QDBusArgument>();
    a1.beginArray();
    while (!a1.atEnd()) {
        a1.beginStructure();
        a1.beginStructure();
        QString conn, vendor, product, monSer;
        a1 >> conn >> vendor >> product >> monSer;
        a1.endStructure();

        PhysMonInfo pmi;
        a1.beginArray();
        while (!a1.atEnd()) {
            a1.beginStructure();
            QString mid;
            int mw = 0, mh = 0;
            double mhz = 60.0, prefScale = 1.0;
            QList<double> scales;
            QVariantMap mprops;
            a1 >> mid >> mw >> mh >> mhz >> prefScale >> scales >> mprops;
            a1.endStructure();
            if (unwrapDbusVariant(mprops.value(QStringLiteral("is-current"))).toBool()) {
                pmi.curModeId = mid;
            }
            pmi.modes.insert(mid, {mw, mh, prefScale, scales});
        }
        a1.endArray();
        a1 >> pmi.monProps;
        a1.endStructure();
        physByConn.insert(conn, pmi);
    }
    a1.endArray();

    uint layoutMode = 1;
    bool supportsLayoutMode = false;
    QVariantMap globalProps = decodeDbusVarMap(rep.arguments().at(3));
    if (globalProps.contains(QStringLiteral("layout-mode"))) {
        layoutMode = unwrapDbusVariant(globalProps.value(QStringLiteral("layout-mode"))).toUInt();
    }
    if (globalProps.contains(QStringLiteral("supports-changing-layout-mode"))) {
        supportsLayoutMode = unwrapDbusVariant(globalProps.value(QStringLiteral("supports-changing-layout-mode"))).toBool();
    }

    QList<MutterLogicalSpec> outLogicals;
    const QDBusArgument a2 = rep.arguments().at(2).value<QDBusArgument>();
    a2.beginArray();
    while (!a2.atEnd()) {
        a2.beginStructure();
        MutterLogicalSpec lm;
        a2 >> lm.x >> lm.y >> lm.scale >> lm.transform >> lm.primary;
        a2.beginArray();
        while (!a2.atEnd()) {
            a2.beginStructure();
            QString mc, mv, mp, ms;
            a2 >> mc >> mv >> mp >> ms;
            a2.endStructure();

            const PhysMonInfo pmi = physByConn.value(mc);
            QString useMode = pmi.curModeId;
            if (mc == targetConn && !targetModeId.isEmpty() && pmi.modes.contains(targetModeId)) {
                useMode = targetModeId;
                lm.transform = target_transform;
                const PhysModeInfo minfo = pmi.modes.value(useMode);
                double bestScale = minfo.prefScale > 0.1 ? minfo.prefScale : 1.0;
                double bestDist = 999.0;
                for (double sc : minfo.scales) {
                    double d = std::abs(sc - target_scale);
                    if (d < bestDist) {
                        bestDist = d;
                        bestScale = sc;
                    }
                }
                lm.scale = bestScale;
            }
            QVariantMap opts;
            if (pmi.monProps.contains(QStringLiteral("color-mode"))) {
                uint cm = unwrapDbusVariant(pmi.monProps.value(QStringLiteral("color-mode"))).toUInt();
                if (cm != 0) opts.insert(QStringLiteral("color-mode"), QVariant::fromValue(QDBusVariant(cm)));
            }
            if (pmi.monProps.contains(QStringLiteral("rgb-range"))) {
                uint rr = unwrapDbusVariant(pmi.monProps.value(QStringLiteral("rgb-range"))).toUInt();
                if (rr != 0) opts.insert(QStringLiteral("rgb-range"), QVariant::fromValue(QDBusVariant(rr)));
            }
            lm.monitors.append({mc, useMode, opts});
        }
        a2.endArray();
        QVariantMap lprops;
        a2 >> lprops;
        a2.endStructure();
        if (!lm.monitors.isEmpty()) {
            outLogicals.append(lm);
        }
    }
    a2.endArray();

    if (outLogicals.isEmpty()) return false;

    // Re-pack horizontal x positions if multi-monitor so logical monitors never overlap or leave gaps
    if (outLogicals.size() > 1) {
        std::sort(outLogicals.begin(), outLogicals.end(), [](const MutterLogicalSpec &a, const MutterLogicalSpec &b) {
            return a.x < b.x;
        });
        int curX = 0;
        for (int i = 0; i < outLogicals.size(); ++i) {
            outLogicals[i].x = curX;
            const QString c0 = outLogicals[i].monitors.first().connector;
            const QString m0 = outLogicals[i].monitors.first().modeId;
            const auto minfo = physByConn.value(c0).modes.value(m0);
            int w = minfo.w;
            int h = minfo.h;
            if (outLogicals[i].transform == 1 || outLogicals[i].transform == 3 ||
                outLogicals[i].transform == 5 || outLogicals[i].transform == 6) {
                std::swap(w, h);
            }
            int advW = (layoutMode == 1 && outLogicals[i].scale > 0.1)
                ? static_cast<int>(std::lround(w / outLogicals[i].scale))
                : w;
            curX += std::max(100, advW);
        }
    } else {
        outLogicals[0].x = 0;
        outLogicals[0].y = 0;
    }

    QVariantMap applyProps;
    if (supportsLayoutMode) {
        applyProps.insert(QStringLiteral("layout-mode"), QVariant::fromValue(QDBusVariant(layoutMode)));
    }

    QDBusMessage applyMsg = QDBusMessage::createMethodCall(
        QStringLiteral("org.gnome.Mutter.DisplayConfig"),
        QStringLiteral("/org/gnome/Mutter/DisplayConfig"),
        QStringLiteral("org.gnome.Mutter.DisplayConfig"),
        QStringLiteral("ApplyMonitorsConfig")
    );
    // method = 1u (TEMPORARY: instant apply with zero GNOME modal dialog, managed by DynaIS 10s confirmation!)
    applyMsg << serial << static_cast<uint>(1u) << QVariant::fromValue(outLogicals) << applyProps;
    QDBusMessage applyRep = bus.call(applyMsg, QDBus::Block, 1500);
    return applyRep.type() == QDBusMessage::ReplyMessage;
}

uint32_t qt_notif_inhibit(bool enable, uint32_t prev_cookie, const char *reason_utf8) {
    QDBusConnection bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) return 0;
    if (enable) {
        QDBusMessage msg = QDBusMessage::createMethodCall(
            QStringLiteral("org.freedesktop.Notifications"),
            QStringLiteral("/org/freedesktop/Notifications"),
            QStringLiteral("org.freedesktop.Notifications"),
            QStringLiteral("Inhibit")
        );
        msg << QStringLiteral("dynais")
            << QString::fromUtf8(reason_utf8 ? reason_utf8 : "DynaIS")
            << QVariantMap();
        QDBusMessage rep = bus.call(msg, QDBus::Block, 700);
        if (rep.type() == QDBusMessage::ReplyMessage && !rep.arguments().isEmpty()) {
            return rep.arguments().at(0).toUInt();
        }
        return 0;
    } else if (prev_cookie != 0) {
        QDBusMessage msg = QDBusMessage::createMethodCall(
            QStringLiteral("org.freedesktop.Notifications"),
            QStringLiteral("/org/freedesktop/Notifications"),
            QStringLiteral("org.freedesktop.Notifications"),
            QStringLiteral("UnInhibit")
        );
        msg << static_cast<uint>(prev_cookie);
        bus.call(msg, QDBus::Block, 700);
    }
    return 0;
}

uint32_t qt_screensaver_inhibit(bool enable, uint32_t prev_cookie) {
    QDBusConnection bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) return 0;
    const QPair<QString, QString> targets[] = {
        {QStringLiteral("org.freedesktop.ScreenSaver"), QStringLiteral("/ScreenSaver")},
        {QStringLiteral("org.freedesktop.ScreenSaver"), QStringLiteral("/org/freedesktop/ScreenSaver")},
        {QStringLiteral("org.gnome.SessionManager"), QStringLiteral("/org/gnome/SessionManager")},
    };
    if (enable) {
        for (int i = 0; i < 2; ++i) {
            QDBusMessage msg = QDBusMessage::createMethodCall(
                targets[i].first,
                targets[i].second,
                QStringLiteral("org.freedesktop.ScreenSaver"),
                QStringLiteral("Inhibit")
            );
            msg << QStringLiteral("dynais") << QStringLiteral("DynaIS Keep Awake");
            QDBusMessage rep = bus.call(msg, QDBus::Block, 600);
            if (rep.type() == QDBusMessage::ReplyMessage && !rep.arguments().isEmpty()) {
                uint32_t ck = rep.arguments().at(0).toUInt();
                if (ck != 0) return ck;
            }
        }
        return 0;
    } else if (prev_cookie != 0) {
        for (int i = 0; i < 2; ++i) {
            QDBusMessage msg = QDBusMessage::createMethodCall(
                targets[i].first,
                targets[i].second,
                QStringLiteral("org.freedesktop.ScreenSaver"),
                QStringLiteral("UnInhibit")
            );
            msg << static_cast<uint>(prev_cookie);
            bus.call(msg, QDBus::Block, 500);
        }
    }
    return 0;
}

bool qt_kde_register_notif_watcher(uint32_t *out_suppress_cookie) {
    // IMPORTANT: Keep a dedicated persistent session D-Bus connection alive so Inhibit & RegisterWatcher stay active!
    static QDBusConnection watchBus = QDBusConnection::connectToBus(
        QDBusConnection::SessionBus, QStringLiteral("dynais_notif_suppress_bus")
    );
    if (!watchBus.isConnected()) return false;

    QDBusMessage inh = QDBusMessage::createMethodCall(
        QStringLiteral("org.freedesktop.Notifications"),
        QStringLiteral("/org/freedesktop/Notifications"),
        QStringLiteral("org.freedesktop.Notifications"),
        QStringLiteral("Inhibit")
    );
    inh << QStringLiteral("dynais") << QStringLiteral("DynaIS bildirimleri gosteriyor") << QVariantMap();
    QDBusMessage inhRep = watchBus.call(inh, QDBus::Block, 800);
    if (inhRep.type() == QDBusMessage::ReplyMessage && !inhRep.arguments().isEmpty()) {
        *out_suppress_cookie = inhRep.arguments().at(0).toUInt();
    }

    QDBusMessage reg = QDBusMessage::createMethodCall(
        QStringLiteral("org.freedesktop.Notifications"),
        QStringLiteral("/org/freedesktop/Notifications"),
        QStringLiteral("org.kde.NotificationManager"),
        QStringLiteral("RegisterWatcher")
    );
    QDBusMessage regRep = watchBus.call(reg, QDBus::Block, 800);
    return regRep.type() == QDBusMessage::ReplyMessage;
}

void qt_kde_invoke_notif_action(uint32_t dbus_id, const char *action_key_utf8) {
    if (dbus_id == 0 || !action_key_utf8) return;
    QDBusConnection bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) return;
    QDBusMessage msg = QDBusMessage::createMethodCall(
        QStringLiteral("org.freedesktop.Notifications"),
        QStringLiteral("/org/freedesktop/Notifications"),
        QStringLiteral("org.kde.NotificationManager"),
        QStringLiteral("InvokeAction")
    );
    msg << static_cast<uint>(dbus_id) << QString::fromUtf8(action_key_utf8);
    bus.call(msg, QDBus::Block, 600);
}

bool qt_setup_kwin_watcher(const char *js_file_path_utf8) {
    if (!g_bridge || !js_file_path_utf8) return false;
    QDBusConnection bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) return false;

    if (!bus.objectRegisteredAt(QStringLiteral("/Dynais"))) {
        bus.registerService(QStringLiteral("org.dynais.Daemon"));
        auto *adapter = new KWinDBusAdapter(g_bridge);
        if (!bus.registerObject(QStringLiteral("/Dynais"), adapter, QDBusConnection::ExportAllSlots)) {
            delete adapter;
            return false;
        }
    }

    QDBusMessage chk = QDBusMessage::createMethodCall(
        QStringLiteral("org.kde.KWin"), QStringLiteral("/Scripting"),
        QStringLiteral("org.kde.kwin.Scripting"), QStringLiteral("isScriptLoaded")
    );
    chk << QStringLiteral("dynais_fs_watcher");
    QDBusMessage chkRep = bus.call(chk, QDBus::Block, 600);
    if (chkRep.type() != QDBusMessage::ReplyMessage) {
        return false;
    }
    if (!chkRep.arguments().isEmpty() && chkRep.arguments().at(0).toBool()) {
        QDBusMessage unl = QDBusMessage::createMethodCall(
            QStringLiteral("org.kde.KWin"), QStringLiteral("/Scripting"),
            QStringLiteral("org.kde.kwin.Scripting"), QStringLiteral("unloadScript")
        );
        unl << QStringLiteral("dynais_fs_watcher");
        bus.call(unl, QDBus::Block, 600);
    }

    QDBusMessage loadMsg = QDBusMessage::createMethodCall(
        QStringLiteral("org.kde.KWin"), QStringLiteral("/Scripting"),
        QStringLiteral("org.kde.kwin.Scripting"), QStringLiteral("loadScript")
    );
    loadMsg << QString::fromUtf8(js_file_path_utf8) << QStringLiteral("dynais_fs_watcher");
    QDBusMessage loadRep = bus.call(loadMsg, QDBus::Block, 800);
    if (loadRep.type() != QDBusMessage::ReplyMessage || loadRep.arguments().isEmpty()) {
        return false;
    }
    int sid = loadRep.arguments().at(0).toInt();
    // KWin 6 uses /Scripting/ScriptN (and older KWin 5 used /N — try /Scripting/ScriptN then /N)
    for (const QString &scriptPath : {
             QStringLiteral("/Scripting/Script%1").arg(sid),
             QStringLiteral("/%1").arg(sid),
         }) {
        QDBusMessage runMsg = QDBusMessage::createMethodCall(
            QStringLiteral("org.kde.KWin"), scriptPath,
            QStringLiteral("org.kde.kwin.Script"), QStringLiteral("run")
        );
        QDBusMessage runRep = bus.call(runMsg, QDBus::Block, 600);
        if (runRep.type() == QDBusMessage::ReplyMessage) {
            return true;
        }
    }
    return false;
}

void qt_sync_kglobalaccel_shortcuts(const char *json_utf8) {
    if (!g_bridge || !json_utf8) return;
    QByteArray bytes(json_utf8);
    auto applySync = [bytes]() {
        if (!g_bridge) return;
        QDBusConnection bus = QDBusConnection::sessionBus();
        if (!bus.isConnected()) return;

        static bool s_metaReg = false;
        if (!s_metaReg) {
            qDBusRegisterMetaType<QList<int>>();
            s_metaReg = true;
        }

        QJsonParseError err;
        QJsonDocument doc = QJsonDocument::fromJson(bytes, &err);
        if (err.error != QJsonParseError::NoError || !doc.isArray()) return;

        bool anyRegistered = false;
        const QJsonArray arr = doc.array();
        for (const QJsonValue &val : arr) {
            if (!val.isObject()) continue;
            const QJsonObject obj = val.toObject();
            const QString id = obj.value(QStringLiteral("id")).toString();
            const QString label = obj.value(QStringLiteral("label")).toString();
            const QString scStr = obj.value(QStringLiteral("shortcut")).toString().trimmed();
            if (id.isEmpty()) continue;

            QStringList actionId = {
                QStringLiteral("dynais"),
                id,
                QStringLiteral("DynaIS"),
                label.isEmpty() ? id : label,
            };

            if (!scStr.isEmpty()) {
                QKeySequence seq = QKeySequence::fromString(scStr, QKeySequence::PortableText);
                if (!seq.isEmpty()) {
                    int keyInt = seq[0].toCombined();
                    QDBusMessage regMsg = QDBusMessage::createMethodCall(
                        QStringLiteral("org.kde.kglobalaccel"),
                        QStringLiteral("/kglobalaccel"),
                        QStringLiteral("org.kde.KGlobalAccel"),
                        QStringLiteral("doRegister")
                    );
                    regMsg << actionId;
                    bus.call(regMsg, QDBus::Block, 400);

                    QDBusMessage setMsg = QDBusMessage::createMethodCall(
                        QStringLiteral("org.kde.kglobalaccel"),
                        QStringLiteral("/kglobalaccel"),
                        QStringLiteral("org.kde.KGlobalAccel"),
                        QStringLiteral("setShortcut")
                    );
                    QList<int> keys = {keyInt};
                    // flags = 2 (SetPresent) | 4 (NoAutoloading)
                    setMsg << actionId << QVariant::fromValue(keys) << static_cast<uint>(6u);
                    bus.call(setMsg, QDBus::Block, 400);
                    anyRegistered = true;
                    continue;
                }
            }

            // Empty or invalid shortcut -> clear & unregister
            QDBusMessage clrMsg = QDBusMessage::createMethodCall(
                QStringLiteral("org.kde.kglobalaccel"),
                QStringLiteral("/kglobalaccel"),
                QStringLiteral("org.kde.KGlobalAccel"),
                QStringLiteral("setShortcut")
            );
            QList<int> emptyKeys;
            clrMsg << actionId << QVariant::fromValue(emptyKeys) << static_cast<uint>(6u);
            bus.call(clrMsg, QDBus::Block, 300);

            QDBusMessage unregMsg = QDBusMessage::createMethodCall(
                QStringLiteral("org.kde.kglobalaccel"),
                QStringLiteral("/kglobalaccel"),
                QStringLiteral("org.kde.KGlobalAccel"),
                QStringLiteral("unregister")
            );
            unregMsg << QStringLiteral("dynais") << id;
            bus.call(unregMsg, QDBus::Block, 300);
        }

        static bool s_kgaConnected = false;
        if (anyRegistered && !s_kgaConnected) {
            s_kgaConnected = bus.connect(
                QStringLiteral("org.kde.kglobalaccel"),
                QStringLiteral("/component/dynais"),
                QStringLiteral("org.kde.kglobalaccel.Component"),
                QStringLiteral("globalShortcutPressed"),
                g_bridge,
                SLOT(onKGlobalAccelPressed(QString,QString,qlonglong))
            );
        }
    };

    if (QThread::currentThread() == g_bridge->thread()) {
        applySync();
    } else {
        QMetaObject::invokeMethod(g_bridge, applySync, Qt::QueuedConnection);
    }
}

bool qt_set_krunner_service_takeover(bool enable) {
    if (!g_bridge) return false;
    auto doSync = [enable]() {
        if (!g_bridge) return;
        QDBusConnection bus = QDBusConnection::sessionBus();
        if (!bus.isConnected()) return;

        static QObject *s_fdoObj = nullptr;
        static QObject *s_appObj = nullptr;
        if (enable) {
            if (!s_fdoObj) {
                s_fdoObj = new QObject(g_bridge);
                new KRunnerFdoAdaptor(s_fdoObj, g_bridge);
                bus.registerObject(QStringLiteral("/org/kde/krunner"), s_fdoObj, QDBusConnection::ExportAdaptors);
            }
            if (!s_appObj) {
                s_appObj = new QObject(g_bridge);
                new KRunnerLegacyAdaptor(s_appObj, g_bridge);
                bus.registerObject(QStringLiteral("/App"), s_appObj, QDBusConnection::ExportAdaptors);
            }
            if (QDBusConnectionInterface *ifc = bus.interface()) {
                ifc->registerService(
                    QStringLiteral("org.kde.krunner"),
                    QDBusConnectionInterface::ReplaceExistingService,
                    QDBusConnectionInterface::AllowReplacement
                );
            } else {
                bus.registerService(QStringLiteral("org.kde.krunner"));
            }
        } else {
            bus.unregisterService(QStringLiteral("org.kde.krunner"));
        }
    };

    if (QThread::currentThread() == g_bridge->thread()) {
        doSync();
    } else {
        QMetaObject::invokeMethod(g_bridge, doSync, Qt::QueuedConnection);
    }
    return true;
}

void qt_hide_krunner() {
    QDBusConnection bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) return;
    QDBusMessage msg = QDBusMessage::createMethodCall(
        QStringLiteral("org.kde.krunner"),
        QStringLiteral("/MainApplication"),
        QStringLiteral("org.qtproject.Qt.QApplication"),
        QStringLiteral("closeAllWindows")
    );
    bus.send(msg);
}

void qt_trim_qml_gc() {
    if (!g_qml_engine) return;
    if (QThread::currentThread() == g_qml_engine->thread()) {
        collectAndTrimQmlCache();
    } else {
        QMetaObject::invokeMethod(g_qml_engine, collectAndTrimQmlCache, Qt::QueuedConnection);
    }
}

int qt_run_daemon_app(
    int argc,
    char **argv,
    const char *version_utf8,
    void *rust_ctx,
    const char *initial_json_ptr,
    size_t initial_json_len,
    bool use_layer_shell,
    void (*on_ready_cb)(void *)
) {
    // Lock swap interval to 1 (VSync) so Qt Quick animations run smoothly at the
    // monitor's native refresh rate. Opt into software rendering only if requested.
    QSurfaceFormat fmt = QSurfaceFormat::defaultFormat();
    fmt.setSwapInterval(1);
    QSurfaceFormat::setDefaultFormat(fmt);

    if (qEnvironmentVariableIsSet("DYNAIS_SOFTWARE")) {
        QQuickWindow::setGraphicsApi(QSGRendererInterface::Software);
    } else {
        // Keep the overlay on OpenGL across fullscreen/output changes. The
        // Vulkan swapchain can crash in the driver when exposing the window.
        QQuickWindow::setGraphicsApi(QSGRendererInterface::OpenGL);
    }

    QGuiApplication app(argc, argv);
    // At 1x the island uses small icons. A 512px atlas accommodates them
    // without reserving a 1024px texture for the full overlay surface.
    if (app.devicePixelRatio() <= 1.0 && !qEnvironmentVariableIsSet("QSG_ATLAS_WIDTH")
        && !qEnvironmentVariableIsSet("QSG_ATLAS_HEIGHT")) {
        qputenv("QSG_ATLAS_WIDTH", "512");
        qputenv("QSG_ATLAS_HEIGHT", "512");
    }
    QPixmapCache::setCacheLimit(4096);
    app.setApplicationName(QStringLiteral("dynais"));
    app.setApplicationVersion(QString::fromUtf8(version_utf8 ? version_utf8 : "3.1.0"));
    app.setDesktopFileName(QStringLiteral("dev.dynais.Overlay"));

    DynaisQtBridge bridge(rust_ctx, use_layer_shell);
    g_bridge = &bridge;
    bridge.applyPatch(0, 0, QByteArray(initial_json_ptr, static_cast<qsizetype>(initial_json_len)));

    QQmlApplicationEngine engine;
    engine.addImageProvider(QStringLiteral("media-cover"), new MediaCoverProvider);
    g_qml_engine = &engine;
    engine.rootContext()->setContextProperty(QStringLiteral("Bridge"), &bridge);

    const QUrl qmlUrl(use_layer_shell ? QStringLiteral("qrc:/dynais/main.qml")
                                    : QStringLiteral("qrc:/dynais/fallback.qml"));
    engine.load(qmlUrl);

    if (engine.rootObjects().isEmpty() && use_layer_shell) {
        g_qml_engine = nullptr;
        g_bridge = nullptr;
        // Signal Rust main() to re-exec cleanly on XCB/XWayland if compositor lacks zwlr_layer_shell_v1!
        return 42;
    }

    if (engine.rootObjects().isEmpty()) {
        g_qml_engine = nullptr;
        g_bridge = nullptr;
        return 1;
    }

    if (auto *win = qobject_cast<QQuickWindow *>(engine.rootObjects().first())) {
        if (!qEnvironmentVariableIsSet("DYNAIS_SOFTWARE")) {
            QObject::connect(win, &QQuickWindow::sceneGraphError, &app, [](QQuickWindow::SceneGraphError, const QString &) {
                QCoreApplication::exit(44);
            }, Qt::QueuedConnection);
        }
        bridge.attachWindow(win);
    }

    // Native D-Bus brightness signal subscription (eliminates 6.5 MB external gdbus subprocess!)
    QDBusConnection::sessionBus().connect(
        QStringLiteral("org.kde.Solid.PowerManagement"),
        QStringLiteral("/org/kde/Solid/PowerManagement/Actions/BrightnessControl"),
        QStringLiteral("org.kde.Solid.PowerManagement.Actions.BrightnessControl"),
        QStringLiteral("brightnessChanged"),
        &bridge,
        SLOT(onKdeBrightnessChanged(int))
    );

    bridge.startMediaWatch();
    if (on_ready_cb) {
        on_ready_cb(rust_ctx);
    }

    int code = app.exec();
    g_qml_engine = nullptr;
    g_bridge = nullptr;
    return code;
}

} // extern "C"

#include "moc_bridge_shim.cpp"
#include "qrc_dynais.cpp"
