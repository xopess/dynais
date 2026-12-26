extern "C" void rust_shutdown() noexcept;
#include "bridge_shim.h"
#include "studio.h"

#ifdef DYNAIS_HAVE_OUTPUT_ORDER
#include "output_order.h"
#endif

#include <QCache>
#include "../../bridge_lifetime.h"
#include "../../icon_provider.h"
#include <QLibrary>
#include <QPainterPath>
#ifdef DYNAIS_HAVE_XCB
#include <xcb/xcb.h>
#endif
#include <memory>
#include <chrono>
#include "live_desktop.h"
#include "lyric_strip.h"
#include "productivity.h"
#include <QTimeZone>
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
#include <QPalette>
#include <QStyleHints>
#include <QDesktopServices>
#include <QRegularExpression>
#include <QJsonArray>
#include <QDBusArgument>
#include <QDBusConnection>
#include <QDBusConnectionInterface>
#include <QDBusInterface>
#include <QDBusMessage>
#include <QDBusMetaType>
#include <QDBusObjectPath>
#include <QDBusReply>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QDBusVariant>
#include <QDBusUnixFileDescriptor>
#include <fcntl.h>
#include <QFile>
#include <QGuiApplication>
#include <QIcon>
#include <QImage>
#include <QImageReader>
#include <QCryptographicHash>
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
#include <QQmlProperty>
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
    if (!file.isFile() || fileSize <= 0 || fileSize > 4 * 1024 * 1024) return {};
    const int edge = std::clamp(requestedEdge, 96, 512);
    if (const auto *hit = cache.object(path)) {
        if (hit->modified == modified && hit->fileSize == fileSize && hit->rounded.width() >= edge)
            return *hit;
    }
    QImageReader reader(path);
    reader.setAutoTransform(true);
    const QSize original = reader.size();
    if (!original.isValid() || original.isEmpty() ||
        qint64(original.width())*original.height() > 16*1024*1024) return {};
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
        if (thumb.isNull()) {
            // A browser can unlink temporary artwork between lookup and decode.
            QImage empty(1, 1, QImage::Format_ARGB32_Premultiplied);
            empty.fill(Qt::transparent);
            if (size) *size = empty.size();
            return empty;
        }
        if (size) *size = QSize(edge, edge);
        return thumb.width() == edge ? thumb : thumb.scaled(edge, edge, Qt::IgnoreAspectRatio, Qt::SmoothTransformation);
    }
};
} // namespace

static std::atomic<uint64_t> overlayId{0};
struct ScreenGeometry { double x, y, width, height, scale; };
static std::mutex screenLock;
static ScreenGeometry screenGeometry{};
static DynaisQtBridge *g_bridge = nullptr;
static QQmlApplicationEngine *g_qml_engine = nullptr;

static QVariant unwrapDbusVariant(const QVariant &v);

static double mutterPrimaryHz(const QDBusMessage &rep) {
    if (rep.type() != QDBusMessage::ReplyMessage || rep.arguments().size() < 2) {
        return 0.0;
    }
    const QVariant vMons = rep.arguments().at(1);
    if (vMons.userType() != qMetaTypeId<QDBusArgument>()) return 0.0;
    const QDBusArgument a1 = vMons.value<QDBusArgument>();
    if (a1.currentType() != QDBusArgument::ArrayType) return 0.0;

    QHash<QString, double> rates;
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
                rates.insert(conn, mhz);
            }
        }
        a1.endArray();
        QVariantMap monProps;
        a1 >> monProps;
        a1.endStructure();
    }
    a1.endArray();
    if (rep.arguments().size() < 3) return 0.0;
    const auto logical = rep.arguments().at(2).value<QDBusArgument>();
    if (logical.currentType() != QDBusArgument::ArrayType) return 0.0;
    double primaryHz = 0.0;
    logical.beginArray();
    while (!logical.atEnd()) {
        int x, y;
        double scale;
        uint transform;
        bool primary;
        logical.beginStructure();
        logical >> x >> y >> scale >> transform >> primary;
        logical.beginArray();
        while (!logical.atEnd()) {
            QString connector, vendor, product, serial;
            logical.beginStructure();
            logical >> connector >> vendor >> product >> serial;
            logical.endStructure();
            if (primary && primaryHz == 0.0) primaryHz = rates.value(connector);
        }
        logical.endArray();
        QVariantMap properties;
        logical >> properties;
        logical.endStructure();
    }
    logical.endArray();
    return primaryHz;
}

// Focus changes must not wait for a compositor round trip. Only Mutter
// monitor events invalidate the cached rate, even on a busy multi-head setup.
void DynaisQtBridge::refreshMutterRate() {
    auto bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) return;
    auto msg = QDBusMessage::createMethodCall(
        QStringLiteral("org.gnome.Mutter.DisplayConfig"),
        QStringLiteral("/org/gnome/Mutter/DisplayConfig"),
        QStringLiteral("org.gnome.Mutter.DisplayConfig"),
        QStringLiteral("GetCurrentState"));
    msg.setAutoStartService(false);
    const auto request = ++m_mutterRequest;
    auto *call = new QDBusPendingCallWatcher(bus.asyncCall(msg, 300), this);
    connect(call, &QDBusPendingCallWatcher::finished, this, [this, request, call] {
        call->deleteLater();
        if (request != m_mutterRequest) return;
        const auto hz = mutterPrimaryHz(call->reply());
        if (hz == m_mutterPrimaryHz) return;
        // The first answer refines Qt's startup estimate. It is not a mode change.
        if (!m_mutterPrimaryHz || !hz) m_hasInitialRefresh = false;
        m_mutterPrimaryHz = hz;
        updateScreenRefreshRate();
    });
}

bool DynaisQtBridge::autoLight() const {
    if (!autoTheme()) {
        const QColor c(strProp(QStringLiteral("bgColor"), QStringLiteral("#0d0e13")));
        if (!c.isValid()) return false;
        const auto ch = [](double v) { return v <= 0.04045 ? v / 12.92 : std::pow((v + 0.055) / 1.055, 2.4); };
        const double lum = 0.2126 * ch(c.redF()) + 0.7152 * ch(c.greenF()) + 0.0722 * ch(c.blueF());
        return lum > 0.42;
    }
#if QT_VERSION >= QT_VERSION_CHECK(6,5,0)
    const auto scheme=QGuiApplication::styleHints()->colorScheme();
    if(scheme!=Qt::ColorScheme::Unknown) return scheme==Qt::ColorScheme::Light;
#endif
    return QGuiApplication::palette().color(QPalette::Window).lightness()>127;
}

DynaisQtBridge::DynaisQtBridge(void *rustCtx, bool useLayerShell, QObject *parent)
    : QObject(parent), m_rust(rustCtx), m_useLayerShell(useLayerShell) {
    m_gamescopeInputWatchdog.setSingleShot(true);
    connect(&m_gamescopeInputWatchdog, &QTimer::timeout, this, &DynaisQtBridge::stopGamescopeInput);
    updateScreenRefreshRate();
    if (auto *app = qobject_cast<QGuiApplication *>(QCoreApplication::instance())) {
#if QT_VERSION >= QT_VERSION_CHECK(6,5,0)
        connect(app->styleHints(),&QStyleHints::colorSchemeChanged,this,[this]{if(autoTheme())emit configChanged();});
#else
        connect(app,&QGuiApplication::paletteChanged,this,[this]{if(autoTheme())emit configChanged();});
#endif
        auto watch = [this](QScreen *scr) {
            if (!scr) return;
            connect(scr, &QScreen::refreshRateChanged, this, &DynaisQtBridge::updateScreenRefreshRate, Qt::UniqueConnection);
            connect(scr, &QScreen::logicalDotsPerInchChanged, this, &DynaisQtBridge::updateScreenRefreshRate, Qt::UniqueConnection);
            connect(scr, &QScreen::geometryChanged, this, &DynaisQtBridge::updateScreenRefreshRate, Qt::UniqueConnection);
            connect(scr, &QScreen::availableGeometryChanged, this, &DynaisQtBridge::updateScreenRefreshRate, Qt::UniqueConnection);
        };
        for (auto *scr : app->screens()) watch(scr);
        connect(app, &QGuiApplication::screenAdded, this, [this, watch](QScreen *scr) {
            watch(scr);
            updateScreenRefreshRate();
        });
        connect(app, &QGuiApplication::primaryScreenChanged, this, &DynaisQtBridge::updateScreenRefreshRate);
        connect(app, &QGuiApplication::screenRemoved, this, [this](QScreen *removed) {
            if (removed->name() == m_focusedOutput) m_focusedOutput.clear();
            if (m_useLayerShell && m_window && m_window->screen() == removed) m_sawScreenLoss = true;
            QTimer::singleShot(0, this, &DynaisQtBridge::updateScreenRefreshRate);
        });
#ifdef DYNAIS_HAVE_OUTPUT_ORDER
        if (m_useLayerShell && app->platformName().startsWith(QStringLiteral("wayland"))) {
            new OutputOrder(this, [this](const QString &name) {
                m_primaryOutput = name;
                updateScreenRefreshRate();
            });
        }
#endif
    }
    if (!m_useLayerShell) {
        QDBusConnection::sessionBus().connect(
            QStringLiteral("org.gnome.Mutter.DisplayConfig"),
            QStringLiteral("/org/gnome/Mutter/DisplayConfig"),
            QStringLiteral("org.gnome.Mutter.DisplayConfig"),
            QStringLiteral("MonitorsChanged"),
            this,
            SLOT(refreshMutterRate())
        );
        refreshMutterRate();
    }
}

void DynaisQtBridge::attachWindow(QQuickWindow *win) {
    m_window = win;
    if (!m_window) return;
    connect(win,&QObject::destroyed,this,[this]{m_window=nullptr;overlayId=0;});
    connect(win,&QWindow::visibleChanged,this,[win](bool visible){if(visible) overlayId=win->winId();});
    if (win->isVisible()) overlayId=win->winId();
    updateScreenRefreshRate();
    connect(m_window, &QWindow::screenChanged, this, &DynaisQtBridge::updateScreenRefreshRate, Qt::QueuedConnection);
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
        QScreen *scr = preferredScreen();
        if (!scr || scr->name().isEmpty()) {
            // Still on placeholder screen while display is asleep: keep retrying every second
            // so the island always comes back after DPMS/suspend, even if screenAdded was missed.
            m_layerRecoverPending = false;
            QTimer::singleShot(1000, this, [this]() { scheduleLayerSurfaceRecovery(); });
            return;
        }
        m_sawScreenLoss = false;
        const QRect prevMask = m_maskedRect;
        m_window->hide();
        QTimer::singleShot(80, m_window, [this, prevMask]() {
            if (!m_window) { m_layerRecoverPending = false; return; }
            if (auto *target = preferredScreen()) {
                // Newer layer-shell-qt can bind the wl_output explicitly even
                // before Qt reports the first compositor surface-enter event.
                QQmlProperty layerOutput(m_window, QStringLiteral("LayerShell.Window.screen"), qmlContext(m_window));
                if (layerOutput.isWritable()) layerOutput.write(QVariant::fromValue(target));
                m_window->setScreen(target);
            }
            m_window->show();
            const QRect mask = m_maskedRect.isNull() ? prevMask : m_maskedRect;
            if (!mask.isNull()) {
                m_window->setMask(QRegion(mask, QRegion::Rectangle));
            }
            m_layerRecoverPending = false;
            updateScreenRefreshRate();
        });
    });
}

void DynaisQtBridge::setFocusedOutput(const QString &name, int x, int y, bool nativePixels) {
    const auto screens = QGuiApplication::screens();
    QScreen *target = nullptr;
    for (auto *screen : screens) {
        if (!name.isEmpty() && screen->name() == name) {
            target = screen;
            break;
        }
        auto bounds = screen->geometry();
        if (nativePixels) bounds.setSize(bounds.size() * screen->devicePixelRatio());
        if (bounds.contains(x, y)) target = screen;
    }
    if (!target || target->name().isEmpty() || target->name() == m_focusedOutput) return;
    const auto previous = preferredScreen();
    m_focusedOutput = target->name();
    if (previous != preferredScreen()) updateScreenRefreshRate();
}

QScreen *DynaisQtBridge::preferredScreen() const {
    if (monitorFollow() == QStringLiteral("focused") && !m_focusedOutput.isEmpty()) {
        for (auto *screen : QGuiApplication::screens())
            if (screen->name() == m_focusedOutput) return screen;
    }
    for (auto *screen : QGuiApplication::screens()) {
        if (!m_primaryOutput.isEmpty() && screen->name() == m_primaryOutput) return screen;
    }
    return QGuiApplication::primaryScreen();
}

// Qt/XCB may report full monitor bounds for availableGeometry on multi-head X11.
static int panelTopInset(QScreen *screen) {
    const QRect bounds = screen->geometry();
    const int qtInset = std::max(0, screen->availableGeometry().top() - bounds.top());
#if defined(DYNAIS_HAVE_XCB) && defined(QT_FEATURE_xcb) && QT_FEATURE_xcb == 1
    if (QGuiApplication::platformName() != QStringLiteral("xcb")) return qtInset;
    static QLibrary xcb(QStringLiteral("libxcb.so.1"));
    if (!xcb.isLoaded() && !xcb.load()) return qtInset;
#define XCB_API(fn) const auto fn = reinterpret_cast<decltype(&::fn)>(xcb.resolve(#fn)); if (!fn) return qtInset
    XCB_API(xcb_get_setup);
    XCB_API(xcb_setup_roots_iterator);
    XCB_API(xcb_intern_atom);
    XCB_API(xcb_intern_atom_reply);
    XCB_API(xcb_get_property);
    XCB_API(xcb_get_property_reply);
    XCB_API(xcb_get_property_value);
#undef XCB_API
    const auto *x11 = qGuiApp->nativeInterface<QNativeInterface::QX11Application>();
    if (!x11) return qtInset;
    auto *connection = x11->connection();
    if (!connection) return qtInset;
    const auto *setup=xcb_get_setup(connection);
    if (!setup) return qtInset;
    const auto iter=xcb_setup_roots_iterator(setup);
    if (!iter.data || !iter.rem) return qtInset;
    const auto root=iter.data->root;
    const auto cardinals = [&](const QByteArray &name) {
        QList<uint32_t> values;
        const auto atomCookie = xcb_intern_atom(connection, true, name.size(), name.constData());
        std::unique_ptr<xcb_intern_atom_reply_t, decltype(&free)> atom(
            xcb_intern_atom_reply(connection, atomCookie, nullptr), free);
        if (!atom || atom->atom == XCB_ATOM_NONE) return values;
        const auto cookie = xcb_get_property(connection, false, root, atom->atom, XCB_ATOM_CARDINAL, 0, 1024);
        std::unique_ptr<xcb_get_property_reply_t, decltype(&free)> reply(
            xcb_get_property_reply(connection, cookie, nullptr), free);
        if (reply && reply->format == 32 && reply->type == XCB_ATOM_CARDINAL) {
            const auto *data = static_cast<const uint32_t *>(xcb_get_property_value(reply.get()));
            for (uint32_t i = 0; i < reply->value_len; ++i) values.append(data[i]);
        }
        return values;
    };
    const auto desktop = cardinals("_NET_CURRENT_DESKTOP").value(0);
    const auto areas = cardinals("_GTK_WORKAREAS_D" + QByteArray::number(desktop));
    const auto scale = screen->devicePixelRatio();
    const QRect native(bounds.topLeft(), bounds.size() * scale);
    for (qsizetype i = 0; i + 3 < areas.size(); i += 4) {
        const QRect area(int32_t(areas[i]), int32_t(areas[i+1]), areas[i+2], areas[i+3]);
        if (!area.isEmpty() && native.contains(area))
            return qRound((area.top() - native.top()) / scale);
    }
#endif
    return qtInset;
}

void DynaisQtBridge::updateScreenRefreshRate() {
    QScreen *scr = preferredScreen();
    if (!scr && m_window) scr = m_window->screen();
    if (m_useLayerShell && scr && !scr->name().isEmpty() && m_window
        && (m_sawScreenLoss || m_window->screen() != scr || !m_window->isVisible())) {
        scheduleLayerSurfaceRecovery();
    }
    if (scr) {
        const QRectF g = scr->geometry();
        const double scale = scr->devicePixelRatio();
        {
            std::lock_guard guard(screenLock);
            screenGeometry = {g.x(), g.y(), g.width(), g.height(), scale};
        }
        if (m_gamescopeInput) syncGamescopeInput();
    }
    double hz = scr ? static_cast<double>(scr->refreshRate()) : 60.0;
    if (!m_useLayerShell && scr == QGuiApplication::primaryScreen()) {
        const double mhz = m_mutterPrimaryHz;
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
        if (!m_useLayerShell) topInset = panelTopInset(scr);
    }

    const double previousHz = m_refreshRate;
    const bool hzChanged = std::abs(hz - previousHz) > 0.1;
    // Moving between e.g. 60 and 144 Hz outputs must never restart the daemon.
    const QString output = scr ? scr->name() : QString();
    const bool largeHzJump = m_hasInitialRefresh && output == m_refreshOutput
        && std::abs(hz - m_refreshRate) > 2.0;
    m_refreshOutput = output;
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
            restartAfterDisplayPreview(previousHz);
        }
    }
}

// A primary-output switch can change the refresh rate while Rust owns a rollback timer.
void DynaisQtBridge::restartAfterDisplayPreview(double previousHz) {
    QTimer::singleShot(400, this, [this, previousHz, output = m_refreshOutput] {
        if (m_refreshOutput != output || std::abs(m_refreshRate - previousHz) <= 2.0) {
            m_reexposePending = false;
        } else if (displayScanning() || displayConfirmSec() > 0) {
            restartAfterDisplayPreview(previousHz);
        } else {
            QCoreApplication::exit(43);
        }
    });
}

void DynaisQtBridge::applyPatch(uint32_t sigMask, int taskSwitchDir, const QByteArray &jsonBytes) {
    const auto previousFollow = monitorFollow();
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
            auto patch = doc.object().toVariantMap();
            // A queued worker result can arrive after a newer synchronous
            // keystroke or dismissal even when Rust validated its generation.
            if (patch.contains("timing") && patch.value("timing").toMap().value("revision").toULongLong()
                    < timing().value("revision").toULongLong()) patch.remove("timing");
            const auto generation = patch.constFind("searchGeneration");
            if (generation != patch.cend()) {
                const auto current = m_props.value("searchGeneration").toULongLong();
                if (generation->toULongLong() < current) {
                    patch.remove("searchGeneration");
                    patch.remove("searchQuery");
                    patch.remove("searchResults");
                }
            }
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
    if (previousFollow != monitorFollow()) updateScreenRefreshRate();
    if (hasChanged(&DynaisQtBridge::configChanged)) emit configChanged();
    if (hasChanged(&DynaisQtBridge::shortcutsChanged)) emit shortcutsChanged();
    if (hasChanged(&DynaisQtBridge::ccLayoutChanged)) emit ccLayoutChanged();
    if (hasChanged(&DynaisQtBridge::systemChanged)) emit systemChanged();
    if (hasChanged(&DynaisQtBridge::pulseCaptureChanged)) emit pulseCaptureChanged();
    if (hasChanged(&DynaisQtBridge::toolsChanged)) emit toolsChanged();
    if (hasChanged(&DynaisQtBridge::timingChanged)) emit timingChanged();
    if (hasChanged(&DynaisQtBridge::progressChanged)) emit progressChanged();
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
QHash<QString, QString> mediaOwners;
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
    if (watching) {
        auto msg=QDBusMessage::createMethodCall("org.freedesktop.DBus","/org/freedesktop/DBus",
                                                "org.freedesktop.DBus","ListNames");
        auto *query=new QDBusPendingCallWatcher(bus.asyncCall(msg,1500),this);
        connect(query,&QDBusPendingCallWatcher::finished,this,[this](QDBusPendingCallWatcher *w){
            QDBusPendingReply<QStringList> names=*w;
            w->deleteLater();
            if (names.isError()) return;
            {
                QMutexLocker guard(&mediaNamesMutex);
                mediaNames.clear();
                for (const auto &name:names.value())
                    if (name.startsWith(QLatin1String("org.mpris.MediaPlayer2."))) mediaNames.append(name);
                mediaNamesKnown=true;
            }
            syncMediaTimer();
        });
    }
    m_mediaWatchStarted = true;
    syncMediaTimer();
}

void DynaisQtBridge::mediaOwnerChanged(const QString &name, const QString &, const QString &owner) {
    if (!name.startsWith(QLatin1String("org.mpris.MediaPlayer2."))) return;
    {
        QMutexLocker guard(&mediaNamesMutex);
        mediaNames.removeAll(name);
        if (owner.isEmpty()) {
            mediaOwners.remove(name);
        } else {
            mediaNames.append(name);
            mediaOwners.insert(name, owner);
        }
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
    if (std::strcmp(method, "submitSudoPassword") == 0) {
        // The FFI parser has consumed this buffer. Do not leave our UTF-8
        // copy in the allocator until the next allocation.
        volatile char *p = json.data();
        for (qsizetype i = 0; i < json.size(); ++i) p[i] = 0;
    }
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

void DynaisQtBridge::setGlassBlur(const QRectF &bounds, qreal radius) {
    if (!m_window) return;
    const auto platform = QGuiApplication::platformName();
    if (!platform.startsWith(QStringLiteral("wayland")) && platform != QStringLiteral("xcb")) return;
    // Keep KF6 optional on non-KDE installations. This is the Linux C++ ABI
    // for KWindowEffects::enableBlurBehind(QWindow*, bool, const QRegion&).
    using BlurBehind = void (*)(QWindow *, bool, const QRegion &);
    static QLibrary effects(QStringLiteral("libKF6WindowSystem.so.6"));
    static const auto blur = reinterpret_cast<BlurBehind>(
        effects.resolve("_ZN14KWindowEffects16enableBlurBehindEP7QWindowbRK7QRegion"));
    if (!blur) return;
    QPainterPath path;
    if (!bounds.isEmpty()) path.addRoundedRect(bounds, radius, radius);
    const QRegion region(path.toFillPolygon().toPolygon());
    // An enabled empty region would blur the entire transparent overlay.
    blur(m_window, !region.isEmpty(), region);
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
    if (!fullscreenActive() || !gamePointerGrabbed() || target.size() != 2 || !screen || m_islandInputRect.isEmpty()) {
        stopGamescopeInput();
        return;
    }
    const QStringList args{QStringLiteral("--internal-gamescope-input"),
        QStringLiteral(":%1").arg(target[0].toUInt()), target[1].toString()};
    if (m_gamescopeInput && m_gamescopeInputTarget != args) stopGamescopeInput();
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
    const QJsonArray region{
        (offset + r.x()) / size.width(), r.y() / size.height(),
        r.width() / size.width(), r.height() / size.height(), size.width(), size.height()};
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
void DynaisQtBridge::onGnomeBrightnessChanged(int pct) {
    callRust("onGnomeBrightnessChanged", {pct});
}
void DynaisQtBridge::onGnomePowerPropsChanged(const QString &iface, const QVariantMap &changed, const QStringList &) {
    if (iface != QStringLiteral("org.gnome.SettingsDaemon.Power.Screen")) return;
    auto it = changed.find(QStringLiteral("Brightness"));
    if (it != changed.end()) {
        bool ok = false;
        int pct = it.value().toInt(&ok);
        if (ok && pct >= 0 && pct <= 100) {
            callRust("onGnomeBrightnessChanged", {pct});
        }
    }
}
void DynaisQtBridge::setSearchQuery(const QString &q) { callRust("setSearchQuery", {q}); }
void DynaisQtBridge::clearSearch() { callRust("clearSearch"); }
void DynaisQtBridge::executeSearchResult(const QString &cmd) { callRust("executeSearchResult", {cmd}); }
void DynaisQtBridge::progressAction(const QString &key, uint ticket, const QString &action) {
    callRust("progressAction", {key, ticket, action});
}
void DynaisQtBridge::copyShelfFile(const QString &source, const QString &target,
                                   const QString &sourceId, const QString &targetId) {
    callRust("copyShelfFile", {source, target, sourceId, targetId});
}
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
void DynaisQtBridge::replyHistory(int id,const QString &text){callRust("replyHistory",{id,text});}
QString DynaisQtBridge::notificationLink(const QString &body) const {
    static const QRegularExpression link(QStringLiteral(R"rx(https?://[^\s<>"']+)rx"),QRegularExpression::CaseInsensitiveOption);
    QString value=link.match(body).captured();
    while (!value.isEmpty() && QStringLiteral(".,;!?").contains(value.back())) value.chop(1);
    if (value.isEmpty() || value.size()>4096) return {};
    const QUrl url(value,QUrl::StrictMode);
    if (!url.isValid() || url.host().isEmpty() || !url.userInfo().isEmpty() ||
        (url.scheme()!="http" && url.scheme()!="https")) return {};
    return url.toString(QUrl::FullyEncoded);
}
void DynaisQtBridge::openNotificationLink(const QString &body){
    const auto link=notificationLink(body);
    if (!link.isEmpty()) QDesktopServices::openUrl(QUrl(link,QUrl::StrictMode));
}
static bool ownsDesktopId(const QString &app,const QString &owner){
    static const QRegularExpression valid(QStringLiteral(R"(^[A-Za-z_][A-Za-z0-9_-]*(\.[A-Za-z_][A-Za-z0-9_-]*)+$)"));
    if (!owner.startsWith(':') || app.size()>255 || !valid.match(app).hasMatch()) return false;
    auto *bus=QDBusConnection::sessionBus().interface();
    return bus && bus->serviceOwner(app).value()==owner;
}
extern "C" bool qt_notification_owner(const uint8_t *app,size_t n,const uint8_t *owner,size_t m) noexcept try{
    return ownsDesktopId(QString::fromUtf8(reinterpret_cast<const char*>(app),n),QString::fromUtf8(reinterpret_cast<const char*>(owner),m));
}catch(...){return false;}
extern "C" void qt_notification_reply(const uint8_t *json,size_t n) noexcept try{
    const auto args=QJsonDocument::fromJson(QByteArray::fromRawData(reinterpret_cast<const char*>(json),n)).array();
    if(args.size()!=5) return;
    QString app=args[0].toString();
    const QString owner=args[1].toString();
    if(!ownsDesktopId(app,owner)) return;
    auto msg=QDBusMessage::createMethodCall(owner,QStringLiteral("/")+app.replace('.','/').replace('-','_'),
        QStringLiteral("org.freedesktop.Application"),QStringLiteral("ActivateAction"));
    msg.setAutoStartService(false);
    msg<<args[2].toString()<<QVariantList{args[3].toString(),args[4].toString()}<<QVariantMap{};
    QDBusConnection::sessionBus().send(msg);
}catch(...){}
void DynaisQtBridge::invokeHistoryNotificationAction(int histId, const QString &actionKey) { callRust("invokeHistoryNotificationAction", {histId, actionKey}); }
void DynaisQtBridge::activateHistoryNotification(int histId) { callRust("activateHistoryNotification", {histId}); }
void DynaisQtBridge::removeNotification(int notifId) { callRust("removeNotification", {notifId}); }
void DynaisQtBridge::clearNotifications() { callRust("clearNotifications"); }
void DynaisQtBridge::submitSudoPassword(const QString &password) { callRust("submitSudoPassword", {password}); }
void DynaisQtBridge::cancelSudoPrompt() { callRust("cancelSudoPrompt"); }

#include <QTimeZone>
extern "C" bool qt_calendar_local(const uint8_t *raw, const char *zone, uint8_t *out) noexcept try {
    const QTimeZone tz{QByteArray(zone)};
    if (!tz.isValid()) return false;
    const auto input = QString::fromLatin1(reinterpret_cast<const char *>(raw), 15);
    const QDateTime dt(QDate::fromString(input.left(8), "yyyyMMdd"), QTime::fromString(input.right(6), "hhmmss"), tz);
    if (!dt.isValid()) return false;
    const auto local = dt.toLocalTime().toString("yyyy-MM-dd hh:mm").toLatin1();
    if (local.size() != 16) return false;
    std::copy_n(local.constData(), 16, out);
    return true;
} catch (...) { return false; }

void DynaisQtBridge::calChangeMonth(int delta) { callRust("calChangeMonth", {delta}); }
void DynaisQtBridge::calSelectDate(const QString &dateStr) { callRust("calSelectDate", {dateStr}); }
void DynaisQtBridge::calAddEvent(const QString &timeStr, const QString &title, int remindBeforeMin) { callRust("calAddEvent", {timeStr, title, remindBeforeMin}); }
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
void DynaisQtBridge::setCaffeineTimer(int minutes) { callRust("setCaffeineTimer", {minutes}); }
void DynaisQtBridge::cyclePowerProfile() { callRust("cyclePowerProfile"); }
void DynaisQtBridge::setPowerProfile(const QString &profile) { callRust("setPowerProfile", {profile}); }
void DynaisQtBridge::setDndTimer(int minutes) { callRust("setDndTimer", {minutes}); }
void DynaisQtBridge::setDndGlowEffect(const QString &effect) { callRust("setDndGlowEffect", {effect}); }
void DynaisQtBridge::previewDndGlow() { callRust("previewDndGlow"); }
void DynaisQtBridge::startHotspotWithConfig(const QString &ssid, const QString &password) {
    callRust("startHotspotWithConfig", {ssid, password});
}
void DynaisQtBridge::stopHotspot() { callRust("stopHotspot"); }
void DynaisQtBridge::setHotspotInputActive(bool active) { callRust("setHotspotInputActive", {active}); }

void DynaisQtBridge::openGuiSettings() { callRust("openGuiSettings"); }
void DynaisQtBridge::launchShortcut(const QString &cmd) { callRust("launchShortcut", {cmd}); }
void DynaisQtBridge::powerAction(const QString &action) { callRust("powerAction", {action}); }
void DynaisQtBridge::scrollVolume(int delta) { callRust("scrollVolume", {delta}); }
void DynaisQtBridge::setSystemVolume(int pct) { callRust("setSystemVolume", {pct}); }
void DynaisQtBridge::toggleMute() { callRust("toggleMute"); }
void DynaisQtBridge::setSystemBrightness(int pct) { callRust("setSystemBrightness", {pct}); }
void DynaisQtBridge::setOsdSliderValue(int pct) { callRust("setOsdSliderValue", {pct}); }
void DynaisQtBridge::toggleWifi() { callRust("toggleWifi"); }
void DynaisQtBridge::toggleBluetooth() { callRust("toggleBluetooth"); }
void DynaisQtBridge::toggleDarkTheme() { callRust("toggleDarkTheme"); }
void DynaisQtBridge::toggleHotspot() { callRust("toggleHotspot"); }
void DynaisQtBridge::toggleNightLight() { callRust("toggleNightLight"); }
void DynaisQtBridge::toggleAirplaneMode() { callRust("toggleAirplaneMode"); }
void DynaisQtBridge::toggleDnd() { callRust("toggleDnd"); }

void DynaisQtBridge::setTaskManagerActive(bool active) { callRust("setTaskManagerActive", {active}); }
void DynaisQtBridge::taskSearch(const QString &query){callRust("taskSearch",{query});}
void DynaisQtBridge::taskLocation(const QString &path){
    if(!QDir::isAbsolutePath(path)) return;
    for(const auto &task: taskList()){
        if(task.toMap().value("executable").toString()!=path) continue;
        auto msg=QDBusMessage::createMethodCall("org.freedesktop.FileManager1",
            "/org/freedesktop/FileManager1","org.freedesktop.FileManager1","ShowItems");
        msg<<QStringList{QUrl::fromLocalFile(path).toString(QUrl::FullyEncoded)}<<QString();
        auto *watcher=new QDBusPendingCallWatcher(QDBusConnection::sessionBus().asyncCall(msg),this);
        connect(watcher,&QDBusPendingCallWatcher::finished,this,[watcher,path]{
            watcher->deleteLater();
            if(watcher->isError()) QDesktopServices::openUrl(QUrl::fromLocalFile(QFileInfo(path).absolutePath()));
        });
        return;
    }
}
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

struct MutterMonitorIdentity { QString connector, vendor, product, serial; };
Q_DECLARE_METATYPE(MutterMonitorIdentity)

static QDBusArgument &operator<<(QDBusArgument &arg, const MutterMonitorIdentity &id) {
    arg.beginStructure();
    arg << id.connector << id.vendor << id.product << id.serial;
    arg.endStructure();
    return arg;
}
static const QDBusArgument &operator>>(const QDBusArgument &arg, MutterMonitorIdentity &id) {
    arg.beginStructure();
    arg >> id.connector >> id.vendor >> id.product >> id.serial;
    arg.endStructure();
    return arg;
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

// Capture by value and resolve QScreen only on its owning thread.
void qt_focus_point(int x, int y, bool nativePixels) noexcept try {
    dynais::Lease lease;
    if (!lease.valid || !g_bridge) return;
    QMetaObject::invokeMethod(g_bridge, [x,y,nativePixels] {
        if (g_bridge) g_bridge->setFocusedOutput({}, x, y, nativePixels);
    }, Qt::QueuedConnection);
} catch (...) {}

void qt_cards_changed(bool widgets, const uint8_t *data, size_t len) noexcept try {
    dynais::Lease lease;
    if (!lease.valid || !g_bridge || !data || len > 65536) return;
    // Coalesce bursts of IPC updates while the scene thread is busy.
    static std::mutex mutex;
    static QByteArray pending[2];
    std::lock_guard lock(mutex);
    const bool queued = !pending[widgets].isEmpty();
    pending[widgets] = QByteArray(reinterpret_cast<const char *>(data), qsizetype(len));
    if (queued) return;
    QMetaObject::invokeMethod(g_bridge, [widgets] {
        QByteArray bytes;
        {
            std::lock_guard lock(mutex);
            bytes.swap(pending[widgets]);
        }
        if (g_bridge)
            emit g_bridge->cardsChanged(widgets, QJsonDocument::fromJson(bytes).array().toVariantList());
    }, Qt::QueuedConnection);
} catch (...) {}

void qt_watch_event(uint64_t id, const uint8_t *name, size_t len, uint8_t kind, uint8_t code, uint64_t elapsed) noexcept try {
    dynais::Lease lease;
    if (!lease.valid || !g_bridge || !name || len > 96 || kind > 4) return;
    const auto label = QString::fromUtf8(reinterpret_cast<const char *>(name), len);
    QMetaObject::invokeMethod(g_bridge, [id, label, kind, code, elapsed] {
        if (g_bridge) emit g_bridge->watchEvent(id, label, kind, code, elapsed);
    }, Qt::QueuedConnection);
} catch (...) {}

void qt_phone_event(const uint8_t *owner, size_t n, const uint8_t *device, size_t m, bool call) noexcept try {
    dynais::Lease lease;
    if (!lease.valid || !g_bridge || !owner || !device || n > 128 || m > 160) return;
    const auto service = QString::fromUtf8(reinterpret_cast<const char *>(owner), n);
    const auto id = QString::fromUtf8(reinterpret_cast<const char *>(device), m);
    QMetaObject::invokeMethod(g_bridge, [service, id, call] {
        if (g_bridge) emit g_bridge->phoneEvent(service, id, call);
    }, Qt::QueuedConnection);
} catch (...) {}

void qt_bridge_push_patch(uint32_t sig_mask, int task_switch_dir, const char *json_ptr, size_t json_len) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return;
    if (!g_bridge) return;
    auto copy=dynais::copyBytes(json_ptr,json_len);
    if(!copy) return;
    const auto &bytes=*copy;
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
} catch (...) { return; }

void qt_bridge_arm_timer(int timer_id, int interval_ms, bool single_shot) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return;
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
} catch (...) { return; }

void qt_bridge_stop_timer(int timer_id) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return;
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
} catch (...) { return; }

// Worker-only lookup. Never change the process timezone.
size_t qt_zone_time(const char *query, int64_t epoch, char *out, size_t cap) noexcept try {
    if (!query || !out || !cap) return 0;
    auto name = QString::fromUtf8(query).trimmed().toLower();
    if (name.endsWith(" time") || name.endsWith(" saat")) name.chop(5);
    else if (name != "utc" && name != "gmt") return 0;
    name.replace("i̇","i").replace(' ', '_');
    if (name == "nyc") name = "new_york";
    if (name == "londra") name = "london";
    if (name == "san_francisco") name = "los_angeles";
    if (name == "delhi" || name == "mumbai") name = "kolkata";
    if (name == "beijing") name = "shanghai";
    QByteArray id;
    if (name == "utc" || name == "gmt") id = "UTC";
    else {
        const auto key = name.toUtf8();
        static const auto zones = QTimeZone::availableTimeZoneIds();
        for (const auto &z : zones) {
            if (z.toLower() == key) { id = z; break; }
            if (z.toLower().endsWith("/" + key)) {
                if (!id.isEmpty()) return 0;
                id = z;
            }
        }
    }
    if (id.isEmpty()) return 0;
    const auto tz = id == "UTC" ? QTimeZone::utc() : QTimeZone(id);
    if (!tz.isValid()) return 0;
    const auto value = QDateTime::fromSecsSinceEpoch(epoch, tz).toString(QStringLiteral("yyyy-MM-dd HH:mm ")).toUtf8() + id;
    if (size_t(value.size()) >= cap) return 0;
    std::memcpy(out, value.constData(), value.size());
    return size_t(value.size());
} catch (...) { return 0; }

void qt_set_clipboard_text(const char *txt_utf8) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return;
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
} catch (...) { return; }

const char *qt_resolve_theme_icon(const char *icon_name_utf8, const char *out_png_utf8) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return nullptr;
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
} catch (...) { return nullptr; }

void qt_extract_colors_from_image(
    const char *img_path_utf8,
    const char *fallback_utf8,
    char *out_c1_buf, size_t cap1,
    char *out_c2_buf, size_t cap2
) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return;
    if(!out_c1_buf || !out_c2_buf || cap1<8 || cap2<8) return;
    QString fb = QString::fromUtf8(fallback_utf8 ? fallback_utf8 : "#89b4fa");
    auto writeDefaults = [&]() {
        const auto color=QColor(fb);
        const auto b1=color.isValid()?color.name().toLatin1():QByteArray("#89b4fa");
        std::memcpy(out_c1_buf,b1.constData(),8);
        std::memcpy(out_c2_buf,"#cba6f7",8);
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
    std::memcpy(out_c1_buf,b1.constData(),8);
    std::memcpy(out_c2_buf,b2.constData(),8);
} catch (...) { return; }

uint64_t qt_overlay_window_id() noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return 0;
    return overlayId.load();
} catch (...) { return 0; }

void qt_get_window_screen_geom(ScreenGeometry *out) noexcept try {
    dynais::Lease lease;
    if (!lease.valid || !out) return;
    std::lock_guard guard(screenLock);
    *out = screenGeometry;
} catch (...) { return; }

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

// Read on the controls worker. A failed or partial query leaves the entire
// snapshot to the existing nmcli/rfkill/iw fallback, including adapter state.
size_t qt_nm_snapshot(char *out, size_t capacity) noexcept try {
    dynais::Lease lease;
    if (!lease.valid || !out || !capacity) return 0;
    auto bus = QDBusConnection::systemBus();
    const QString nm = QStringLiteral("org.freedesktop.NetworkManager");
    const QString root = QStringLiteral("/org/freedesktop/NetworkManager");
    const auto radio = dbusGetProperty(bus, nm, root, nm, "WirelessEnabled");
    if (!radio.isValid()) return 0;
    auto msg = QDBusMessage::createMethodCall(nm, root, nm, "GetDevices");
    QDBusReply<QList<QDBusObjectPath>> reply = bus.call(msg, QDBus::Block, 600);
    if (!reply.isValid()) return 0;
    QString ssid;
    int strength = 0;
    bool hotspot = false;
    QJsonArray devices;
    for (const auto &dev : reply.value()) {
        auto get = [&](const QString &field) {
            return dbusGetProperty(bus, nm, dev.path(), nm + ".Device", field);
        };
        const auto kind = get("DeviceType");
        if (!kind.isValid()) return 0;
        if (kind.toUInt() != 1 && kind.toUInt() != 2) continue;
        const auto state = get("State");
        const QString iface = get("Interface").toString();
        if (iface.isEmpty() || !state.isValid()) return 0;
        const bool wifi = kind.toUInt() == 2;
        devices.append(QJsonObject{{"interface",iface},{"wifi",wifi},{"state",int(state.toUInt())}});
        if (!wifi || state.toUInt() != 100) continue;
        const QString wireless = nm + ".Device.Wireless";
        const auto mode = dbusGetProperty(bus, nm, dev.path(), wireless, "Mode");
        if (!mode.isValid()) return 0;
        if (mode.toUInt() == 3) { hotspot = true; continue; }
        const auto ap = dbusGetProperty(bus, nm, dev.path(), wireless, "ActiveAccessPoint")
                            .value<QDBusObjectPath>().path();
        if (ap.isEmpty() || ap == "/") return 0;
        const auto name = dbusGetProperty(bus, nm, ap, nm + ".AccessPoint", "Ssid");
        const auto signal = dbusGetProperty(bus, nm, ap, nm + ".AccessPoint", "Strength");
        if (!name.isValid() || !signal.isValid()) return 0;
        ssid = QString::fromUtf8(name.toByteArray());
        strength = qBound(0, signal.toInt(), 100);
    }
    const auto json = QJsonDocument(QJsonObject{{"devices",devices},{"radio",radio.toBool()},
        {"ssid",ssid},{"strength",strength},{"hotspot",hotspot}}).toJson(QJsonDocument::Compact);
    if (size_t(json.size()) > capacity) return 0;
    std::memcpy(out, json.constData(), json.size());
    return size_t(json.size());
} catch (...) { return 0; }

// UPower's aggregate display device is useful when a sandbox hides sysfs.
// Read a single snapshot to avoid mixing percentage and state across changes.
int qt_upower_display(bool *plugged) noexcept try {
    dynais::Lease lease;
    if (!lease.valid || !plugged) return -1;
    auto bus = QDBusConnection::systemBus();
    auto msg = QDBusMessage::createMethodCall("org.freedesktop.UPower",
        "/org/freedesktop/UPower/devices/DisplayDevice", "org.freedesktop.DBus.Properties", "GetAll");
    msg << QStringLiteral("org.freedesktop.UPower.Device");
    QDBusReply<QVariantMap> reply = bus.call(msg, QDBus::Block, 600);
    if (!reply.isValid()) return -1;
    const auto props = reply.value();
    if (!props.value("IsPresent").toBool()) return -1;
    bool ok = false;
    const double pct = props.value("Percentage").toDouble(&ok);
    if (!ok || !(pct >= 0 && pct <= 100)) return -1;
    const uint state = props.value("State").toUInt();
    *plugged = state == 1 || state == 4 || state == 5;
    return qRound(pct);
} catch (...) { return -1; }

int qt_upower_battery(const char *mac) noexcept try {
    dynais::Lease lease;
    if (!lease.valid || !mac || !*mac) return -1;
    auto bus = QDBusConnection::systemBus();
    const QString service = QStringLiteral("org.freedesktop.UPower");
    auto msg = QDBusMessage::createMethodCall(service, "/org/freedesktop/UPower", service, "EnumerateDevices");
    QDBusReply<QList<QDBusObjectPath>> reply = bus.call(msg, QDBus::Block, 600);
    if (!reply.isValid()) return -1;
    auto normalize = [](QString s) { return s.toLower().replace('-', ':').replace('_', ':'); };
    const auto key = normalize(QString::fromLatin1(mac));
    for (const auto &dev : reply.value()) {
        auto get = [&](const QString &field) {
            return dbusGetProperty(bus, service, dev.path(), service + ".Device", field);
        };
        if (!normalize(dev.path()).contains(key) && normalize(get("Serial").toString()) != key
            && !normalize(get("NativePath").toString()).contains(key)) continue;
        bool ok = false;
        const double pct = get("Percentage").toDouble(&ok);
        if (ok && pct >= 0 && pct <= 100) return qRound(pct);
    }
    return -1;
} catch (...) { return -1; }

int qt_power_profile() noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return 0;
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
} catch (...) { return 0; }

bool qt_set_brightness(bool kde, int value) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return false;
    auto bus = QDBusConnection::sessionBus();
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
    if (kde) return bus.send(msg);
    if (bus.call(msg, QDBus::Block, 600).type() == QDBusMessage::ReplyMessage) return true;

    // Newer GNOME versions expose panel backlights on Mutter.DisplayConfig.
    const QString service = QStringLiteral("org.gnome.Mutter.DisplayConfig");
    const QString path = QStringLiteral("/org/gnome/Mutter/DisplayConfig");
    const auto property = dbusGetProperty(bus, service, path, service, QStringLiteral("Backlight"));
    const auto data = property.value<QDBusArgument>();
    if (data.currentSignature() != QStringLiteral("(uaa{sv})")) return false;
    uint serial;
    data.beginStructure();
    data >> serial;
    data.beginArray();
    QVariantMap panel;
    while (!data.atEnd()) {
        QVariantMap output;
        data >> output;
        if (panel.isEmpty() && output.value("active").toBool()) panel = output;
    }
    data.endArray();
    data.endStructure();
    const QString connector = panel.value("connector").toString();
    const int min = panel.value("min").toInt(), max = panel.value("max").toInt();
    if (connector.isEmpty() || max <= min) return false;
    auto set = QDBusMessage::createMethodCall(service, path, service, QStringLiteral("SetBacklight"));
    set << serial << connector << (min + qRound((max - min) * std::clamp(value, 0, 100) / 100.0));
    return bus.call(set, QDBus::Block, 600).type() == QDBusMessage::ReplyMessage;
} catch (...) { return false; }

bool qt_handoff(const char *previous, const char *target) noexcept try {
    dynais::Lease lease;
    if(!lease.valid) return false;
    auto send=[](const char *owner, const char *method){
        if(!owner || *owner!=':')return false;
        auto msg=QDBusMessage::createMethodCall(QString::fromUtf8(owner),"/org/mpris/MediaPlayer2",
                                               "org.mpris.MediaPlayer2.Player",QString::fromLatin1(method));
        msg.setAutoStartService(false);
        return QDBusConnection::sessionBus().call(msg,QDBus::Block,1200).type()==QDBusMessage::ReplyMessage;
    };
    const bool pause=previous && *previous;
    if(pause && !send(previous,"Pause"))return false;
    if(send(target,"Play"))return true;
    if(pause)send(previous,"Play");
    return false;
} catch (...) {return false;}

void qt_send_mpris_method(const char *service, const char *method) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return;
    QDBusConnection::sessionBus().send(QDBusMessage::createMethodCall(QString::fromUtf8(service),
        QStringLiteral("/org/mpris/MediaPlayer2"), QStringLiteral("org.mpris.MediaPlayer2.Player"), QString::fromLatin1(method)));
} catch (...) { return; }

// Only compact keys cross the JSON boundary. A selected player can request
// its encoded bytes from the latest bounded snapshot, even after a UI switch.
static std::mutex coverMutex;
static QHash<QByteArray,QByteArray> inlineCovers;
size_t qt_mpris_cover(const char *key, size_t keyLen, char *out, size_t cap) noexcept try {
    dynais::Lease lease;
    if (!lease.valid || !key || keyLen!=64 || (!out && cap)) return 0;
    std::lock_guard lock(coverMutex);
    const auto it = inlineCovers.constFind(QByteArray(key,64));
    if (it == inlineCovers.cend()) return 0;
    const size_t n=size_t(it.value().size());
    if (cap>=n && out) memcpy(out,it.value().constData(),n);
    return n;
} catch (...) { return 0; }

size_t qt_mpris_poll_json(bool fetch_pos, char *out_buf, size_t out_cap, bool cached) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return 0;
    thread_local std::string pending;
    if(!out_buf) return 0;
    if(cached){
        if(pending.size()>out_cap) return 0;
        const size_t n=pending.size();
        std::memcpy(out_buf,pending.data(),n);
        std::string{}.swap(pending);
        return n;
    }
    std::string{}.swap(pending);
    auto bus=QDBusConnection::sessionBus();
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
    QHash<QByteArray,QByteArray> covers;
    qsizetype coverBudget=5592500;
    bool queryFailed=false;
    for (const QString &srv : names) {
        if (!srv.startsWith(QLatin1String("org.mpris.MediaPlayer2."))) continue;

        const auto path = QStringLiteral("/org/mpris/MediaPlayer2");
        const auto playerIface = QStringLiteral("org.mpris.MediaPlayer2.Player");
        const auto rootIface = QStringLiteral("org.mpris.MediaPlayer2");
        QString owner;
        // A GetAll reply can omit its sender, and some players only serve
        // individual properties. Resolve once on the media worker and follow
        // NameOwnerChanged to keep a snapshot tied to one player instance.
        {
            QMutexLocker guard(&mediaNamesMutex);
            owner = mediaOwners.value(srv);
        }
        if (owner.isEmpty()) {
            auto reply = bus.interface()->serviceOwner(srv);
            if (reply.isValid()) {
                owner = reply.value();
                QMutexLocker guard(&mediaNamesMutex);
                if (mediaNamesKnown && mediaNames.contains(srv) && !mediaOwners.contains(srv))
                    mediaOwners.insert(srv, owner);
            }
        }
        const auto destination = owner.isEmpty() ? srv : owner;
        const auto getAll = [&](const QString &iface) {
            auto msg = QDBusMessage::createMethodCall(destination, path, QStringLiteral("org.freedesktop.DBus.Properties"),
                                                       QStringLiteral("GetAll"));
            msg << iface;
            const auto reply = bus.call(msg, QDBus::Block, 600);
            if (owner.isEmpty() && iface == playerIface && reply.type() == QDBusMessage::ReplyMessage)
                owner = reply.service();
            return reply.type() == QDBusMessage::ReplyMessage ? decodeDbusVarMap(reply.arguments().value(0)) : QVariantMap();
        };
        const auto property = [&](const QVariantMap &values, const QString &iface, const QString &key) {
            // Some players expose a property through Get only.
            const auto it = values.constFind(key);
            return it != values.cend() ? unwrapDbusVariant(*it) : dbusGetProperty(bus, destination, path, iface, key);
        };
        const auto player = getAll(playerIface);
        auto stamp = std::chrono::steady_clock::now();
        const auto status = property(player, playerIface, QStringLiteral("PlaybackStatus")).toString();
        if (status.isEmpty()) queryFailed=true;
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
            bool valid = false;
            posUs = property(player, playerIface, QStringLiteral("Position")).toLongLong(&valid);
            if (!player.contains(QStringLiteral("Position"))) stamp = std::chrono::steady_clock::now();
            if (!valid) posUs = -1;
        }

        QJsonObject obj;
        obj.insert(QStringLiteral("service"), srv);
        obj.insert(QStringLiteral("status"), status);
        obj.insert(QStringLiteral("owner"), owner);
        obj.insert(QStringLiteral("de"), de.left(512));
        obj.insert(QStringLiteral("ident"), ident.left(512));
        obj.insert(QStringLiteral("title"), title.left(4096));
        obj.insert(QStringLiteral("artist"), artist.left(4096));
        if (artUrl.startsWith(QLatin1String("data:image/"))) {
            if (artUrl.size() > coverBudget) artUrl.clear();
            else {
                auto raw=artUrl.toUtf8();
                artUrl.clear();
                if (raw.size()<=coverBudget) {
                    auto hash=QCryptographicHash::hash(raw,QCryptographicHash::Sha256).toHex();
                    coverBudget-=raw.size();
                    covers.insert(hash,std::move(raw));
                    artUrl=QStringLiteral("inline:")+QString::fromLatin1(hash);
                }
            }
        } else if (artUrl.size()>8192 || artUrl.startsWith(QLatin1String("inline:"))) artUrl.clear();
        obj.insert(QStringLiteral("art_url"), artUrl);
        obj.insert(QStringLiteral("track_id"), trackId.left(4096));
        obj.insert(QStringLiteral("len_us"), static_cast<qint64>(std::max<qint64>(0, lenUs)));
        obj.insert(QStringLiteral("album"), unwrapDbusVariant(meta.value(QStringLiteral("xesam:album"))).toString().left(4096));
        obj.insert(QStringLiteral("rate"), unwrapDbusVariant(player.value(QStringLiteral("Rate"), 1.0)).toDouble());
        obj.insert(QStringLiteral("stamp"), fetch_pos && posUs >= 0 ?
                   qint64(std::chrono::duration_cast<std::chrono::microseconds>(stamp.time_since_epoch()).count()) : qint64(0));
        obj.insert(QStringLiteral("pos_us"), static_cast<qint64>(std::max<qint64>(0, posUs)));
        arr.append(obj);
    }

    QByteArray json = QJsonDocument(arr).toJson(QJsonDocument::Compact);
    const auto n=static_cast<size_t>(json.size());
    if(n>8*1024*1024 || (queryFailed && arr.isEmpty())) return 0;
    {
        std::lock_guard lock(coverMutex);
        inlineCovers.swap(covers);
    }
    if(n>out_cap) pending.assign(json.constData(),n);
    else std::memcpy(out_buf,json.constData(),n);
    return n;
} catch (...) { return 0; }

void qt_mpris_seek(const char *service_utf8, const char *track_id_utf8, int64_t target_us, int64_t delta_us) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return;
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
} catch (...) { return; }

size_t qt_bluez_collect_json(char *out_buf, size_t out_cap) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return 0;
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
                    d.insert(QStringLiteral("icon"), unwrapDbusVariant(props.value(QStringLiteral("Icon"))).toString().trimmed());
                    d.insert(QStringLiteral("connected"), unwrapDbusVariant(props.value(QStringLiteral("Connected"))).toBool());
                    d.insert(QStringLiteral("paired"), unwrapDbusVariant(props.value(QStringLiteral("Paired"))).toBool());
                    d.insert(QStringLiteral("trusted"), unwrapDbusVariant(props.value(QStringLiteral("Trusted"))).toBool());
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
    if (!out_buf || static_cast<size_t>(json.size()) + 1 > out_cap) return 0;
    std::memcpy(out_buf, json.constData(), static_cast<size_t>(json.size()));
    out_buf[json.size()] = '\0';
    return static_cast<size_t>(json.size());
} catch (...) { return 0; }

bool qt_bluez_set_discovery(bool start) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return false;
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
                    filter.insert(QStringLiteral("DuplicateData"), true);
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
} catch (...) { return false; }

bool qt_kde_get_brightness(int *out_cur, int *out_max) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return false;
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
} catch (...) { return false; }

bool qt_kde_reconfigure() noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return false;
    QDBusConnection bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) return false;
    QDBusMessage msg = QDBusMessage::createMethodCall(
        QStringLiteral("org.kde.KWin"), QStringLiteral("/KWin"),
        QStringLiteral("org.kde.KWin"), QStringLiteral("reconfigure")
    );
    QDBusMessage rep = bus.call(msg, QDBus::Block, 700);
    return rep.type() == QDBusMessage::ReplyMessage;
} catch (...) { return false; }

size_t qt_mutter_collect_json(char *out_buf, size_t out_cap) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return 0;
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

    QJsonArray groups;
    const auto global = decodeDbusVarMap(rep.arguments().at(3));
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
                QJsonArray connectors;
                a2.beginArray();
                while (!a2.atEnd()) {
                    a2.beginStructure();
                    QString mc, mv, mp, ms;
                    a2 >> mc >> mv >> mp >> ms;
                    a2.endStructure();
                    connectors.append(mc);
                }
                a2.endArray();
                QVariantMap lprops;
                groups.append(QJsonObject{{"x", lx}, {"y", ly}, {"scale", lscale}, {"transform", int(ltrans)},
                                          {"primary", lprim}, {"connectors", connectors}});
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

        QJsonObject opts;
        for (const auto key : {"color-mode", "rgb-range"}) {
            if (monProps.contains(key)) opts.insert(key, int(monProps.value(key).toUInt()));
        }
        if (monProps.contains("is-underscanning"))
            opts.insert("underscanning", monProps.value("is-underscanning").toBool());
        QJsonArray colors;
        const auto supported = monProps.value("supported-color-modes");
        for (uint color : qdbus_cast<QList<uint>>(supported)) colors.append(int(color));
        outArr.append(QJsonObject{{"connector", conn}, {"curModeId", curModeId}, {"modes", modesArr},
                                  {"colors", colors}, {"options", opts},
                                  {"leased", monProps.value("is-for-lease").toBool()},
                                  {"identity", QJsonArray{conn, vendor, product, monSer}}});
    }
    a1.endArray();

    QJsonObject state{{"serial", qint64(rep.arguments()[0].toUInt())}, {"monitors", outArr},
                      {"groups", groups}, {"layoutMode", int(global.value("layout-mode", 1).toUInt())},
                      {"changeLayoutMode", global.value("supports-changing-layout-mode").toBool()},
                      {"globalScale", global.value("global-scale-required").toBool()},
                      {"canMirror", global.value("supports-mirroring", true).toBool()}};
    QByteArray json = QJsonDocument(state).toJson(QJsonDocument::Compact);
    if (!out_buf || static_cast<size_t>(json.size()) + 1 > out_cap) return 0;
    std::memcpy(out_buf, json.constData(), static_cast<size_t>(json.size()));
    out_buf[json.size()] = '\0';
    return static_cast<size_t>(json.size());
} catch (...) { return 0; }

static bool submitMutterLayout(QDBusConnection &bus, uint serial, uint method,
                               const QList<MutterLogicalSpec> &logicals, const QVariantMap &applyProps) {
    [[maybe_unused]] static const auto types = [] {
        qDBusRegisterMetaType<MutterMonitorIdentity>();
        qDBusRegisterMetaType<QList<MutterMonitorIdentity>>();
        qDBusRegisterMetaType<MutterMonSpec>();
        qDBusRegisterMetaType<QList<MutterMonSpec>>();
        qDBusRegisterMetaType<MutterLogicalSpec>();
        return qDBusRegisterMetaType<QList<MutterLogicalSpec>>();
    }();
    QDBusMessage applyMsg = QDBusMessage::createMethodCall(
        QStringLiteral("org.gnome.Mutter.DisplayConfig"),
        QStringLiteral("/org/gnome/Mutter/DisplayConfig"),
        QStringLiteral("org.gnome.Mutter.DisplayConfig"),
        QStringLiteral("ApplyMonitorsConfig")
    );
    applyMsg << serial << method << QVariant::fromValue(logicals) << applyProps;
    QDBusMessage applyRep = bus.call(applyMsg, QDBus::Block, 1500);
    return applyRep.type() == QDBusMessage::ReplyMessage;
}

// A complete layout is also the rollback record for the ten-second preview.
bool qt_mutter_submit_layout(uint32_t serial, const char *json, bool verify) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return false;
    const auto config = QJsonDocument::fromJson(json).object();
    QList<MutterLogicalSpec> logicals;
    for (const auto entry : config.value("groups").toArray()) {
        const auto group = entry.toObject();
        MutterLogicalSpec lm;
        lm.x = group["x"].toInt();
        lm.y = group["y"].toInt();
        lm.scale = group["scale"].toDouble();
        lm.transform = group["transform"].toInt();
        lm.primary = group["primary"].toBool();
        for (const auto member : group["outputs"].toArray()) {
            const auto output = member.toObject();
            QVariantMap props;
            const auto options = output["options"].toObject();
            for (auto it = options.begin(); it != options.end(); ++it)
                props.insert(it.key(), it.value().isBool() ? QVariant(it.value().toBool())
                                                           : QVariant(uint(it.value().toInt())));
            lm.monitors.append({output["name"].toString(), output["mode"].toString(), props});
        }
        logicals.append(lm);
    }
    if (logicals.isEmpty()) return false;
    QVariantMap props;
    QList<MutterMonitorIdentity> leases;
    for (const auto value : config.value("leases").toArray()) {
        const auto id = value.toArray();
        if (id.size() != 4) return false;
        leases.append({id[0].toString(), id[1].toString(), id[2].toString(), id[3].toString()});
    }
    if (!leases.isEmpty()) props.insert("monitors-for-lease", QVariant::fromValue(leases));
    if (config.contains("layoutMode")) props.insert("layout-mode", uint(config["layoutMode"].toInt()));
    auto bus = QDBusConnection::sessionBus();
    return submitMutterLayout(bus, serial, verify ? 0 : 1, logicals, props);
} catch (...) { return false; }

bool qt_mutter_apply(
    const char *connector_utf8,
    const char *mode_id_utf8,
    double target_scale,
    uint32_t target_transform
) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return false;
    if (!connector_utf8 || !mode_id_utf8) return false;
    QDBusConnection bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) return false;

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

    return submitMutterLayout(bus, serial, 1, outLogicals, applyProps);
} catch (...) { return false; }

// Called on the networking worker. Never serialize a PSK into process argv.
int qt_hotspot(const char *ssid, size_t len, const char *psk, size_t size) noexcept try {
    dynais::Lease lease;
    if (!lease.valid || !ssid || !len || len > 32 || !psk || size < 8 || size > 63) return 0;
    using Profile = QMap<QString, QVariantMap>;
    static const auto type = qDBusRegisterMetaType<Profile>();
    Q_UNUSED(type);
    auto bus = QDBusConnection::systemBus();
    if (!bus.isConnected()) return -1;
    const QString service = QStringLiteral("org.freedesktop.NetworkManager");
    const QString path = QStringLiteral("/org/freedesktop/NetworkManager");
    auto request = [&](const QString &method) {
        return QDBusMessage::createMethodCall(service, path, service, method);
    };
    QDBusReply<QList<QDBusObjectPath>> devices = bus.call(request("GetDevices"), QDBus::Block, 1000);
    if (!devices.isValid()) return -1;
    for (const auto &dev : devices.value()) {
        auto get = QDBusMessage::createMethodCall(service, dev.path(), "org.freedesktop.DBus.Properties", "Get");
        get << QStringLiteral("org.freedesktop.NetworkManager.Device") << QStringLiteral("DeviceType");
        QDBusReply<QDBusVariant> kind = bus.call(get, QDBus::Block, 600);
        if (!kind.isValid() || kind.value().variant().toUInt() != 2) continue;
        const Profile profile = {
            {"connection", {{"id","Hotspot"},{"type","802-11-wireless"},{"autoconnect",false}}},
            {"802-11-wireless", {{"mode","ap"},{"ssid",QByteArray(ssid,qsizetype(len))}}},
            {"802-11-wireless-security", {{"key-mgmt","wpa-psk"},{"psk",QString::fromUtf8(psk,qsizetype(size))}}},
            {"ipv4", {{"method","shared"}}}
        };
        auto msg = request("AddAndActivateConnection2");
        msg << QVariant::fromValue(profile) << dev << QDBusObjectPath(QStringLiteral("/"))
            << QVariantMap{{"persist","volatile"}};
        const auto reply = bus.call(msg, QDBus::Block, 5000);
        if (reply.type() == QDBusMessage::ReplyMessage) return 1;
        if (reply.errorName().endsWith(".UnknownMethod") || reply.errorName().endsWith(".InvalidArgs")) return -1;
        return 0;
    }
    return -1;
} catch (...) { return 0; }

uint32_t qt_notif_inhibit(bool enable, uint32_t prev_cookie, const char *reason_utf8) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return 0;
    QDBusConnection bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) return 0;
    static thread_local std::string owner;
    if (enable) {
        QDBusMessage msg = QDBusMessage::createMethodCall(
            QStringLiteral("org.freedesktop.Notifications"),
            QStringLiteral("/org/freedesktop/Notifications"),
            QStringLiteral("org.freedesktop.Notifications"),
            QStringLiteral("Inhibit")
        );
        msg.setAutoStartService(false);
        msg << QStringLiteral("dynais")
            << QString::fromUtf8(reason_utf8 ? reason_utf8 : "DynaIS")
            << QVariantMap();
        QDBusMessage rep = bus.call(msg, QDBus::Block, 700);
        if (rep.type() == QDBusMessage::ReplyMessage && !rep.arguments().isEmpty()) {
            owner=rep.service().toStdString();
            return rep.arguments().at(0).toUInt();
        }
        return 0;
    } else if (prev_cookie != 0 && !owner.empty()) {
        QDBusMessage msg = QDBusMessage::createMethodCall(
            QString::fromStdString(owner),
            QStringLiteral("/org/freedesktop/Notifications"),
            QStringLiteral("org.freedesktop.Notifications"),
            QStringLiteral("UnInhibit")
        );
        msg << static_cast<uint>(prev_cookie);
        bus.call(msg, QDBus::Block, 700);
    }
    return 0;
} catch (...) { return 0; }

int qt_idle_inhibitor() noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return -1;
    auto bus=QDBusConnection::systemBus();
    if (!bus.isConnected()) return -1;
    auto msg=QDBusMessage::createMethodCall("org.freedesktop.login1","/org/freedesktop/login1",
                                           "org.freedesktop.login1.Manager","Inhibit");
    msg.setAutoStartService(false);
    msg << QStringLiteral("idle:sleep") << QStringLiteral("DynaIS")
        << QStringLiteral("Keep awake") << QStringLiteral("block");
    QDBusReply<QDBusUnixFileDescriptor> r=bus.call(msg,QDBus::Block,800);
    if (!r.isValid() || !r.value().isValid()) return -1;
    return fcntl(r.value().fileDescriptor(),F_DUPFD_CLOEXEC,3);
} catch (...) { return -1; }

uint32_t qt_screensaver_inhibit(bool enable, uint32_t prev_cookie) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return 0;
    QDBusConnection bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) return 0;
    const QPair<QString, QString> targets[] = {
        {QStringLiteral("org.freedesktop.ScreenSaver"), QStringLiteral("/ScreenSaver")},
        {QStringLiteral("org.freedesktop.ScreenSaver"), QStringLiteral("/org/freedesktop/ScreenSaver")},
        {QStringLiteral("org.gnome.SessionManager"), QStringLiteral("/org/gnome/SessionManager")},
    };
    static thread_local int acquired = -1;
    static thread_local std::string owner;
    if (enable) {
        for (int i = 0; i < 3; ++i) {
            QDBusMessage msg = QDBusMessage::createMethodCall(
                targets[i].first,
                targets[i].second,
                targets[i].first,
                QStringLiteral("Inhibit")
            );
            msg.setAutoStartService(false);
            if (i==2) msg << QStringLiteral("dynais") << uint(0) << QStringLiteral("DynaIS Keep Awake") << uint(12);
            else msg << QStringLiteral("dynais") << QStringLiteral("DynaIS Keep Awake");
            QDBusMessage rep = bus.call(msg, QDBus::Block, 600);
            if (rep.type() == QDBusMessage::ReplyMessage && !rep.arguments().isEmpty()) {
                uint32_t ck = rep.arguments().at(0).toUInt();
                if (ck != 0) { owner=rep.service().toStdString(); acquired = i; return ck; }
            }
        }
        return 0;
    } else if (prev_cookie != 0 && acquired >= 0) {
        const int i = std::exchange(acquired, -1);
        {
            QDBusMessage msg = QDBusMessage::createMethodCall(
                QString::fromStdString(owner),
                targets[i].second,
                targets[i].first,
                i==2 ? QStringLiteral("Uninhibit") : QStringLiteral("UnInhibit")
            );
            msg << static_cast<uint>(prev_cookie);
            bus.call(msg, QDBus::Block, 500);
        }
    }
    return 0;
} catch (...) { return 0; }

static std::mutex watcherMutex;
static std::string watcherOwner;
bool qt_kde_register_notif_watcher(char *names, size_t cap) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return false;
    if(!names || !cap) return false;
    QDBusConnection watchBus = QDBusConnection::connectToBus(
        QDBusConnection::SessionBus, QStringLiteral("dynais_notif_suppress_bus")
    );
    if (!watchBus.isConnected()) return false;

    const auto owner = watchBus.interface()->serviceOwner(QStringLiteral("org.freedesktop.Notifications"));
    if (!owner.isValid() || !owner.value().startsWith(':')) return false;
    const auto pair = (owner.value() + ' ' + watchBus.baseService()).toLatin1();
    if (size_t(pair.size()) >= cap) return false;
    memcpy(names, pair.constData(), size_t(pair.size())+1);
    QDBusMessage reg = QDBusMessage::createMethodCall(
        owner.value(),
        QStringLiteral("/org/freedesktop/Notifications"),
        QStringLiteral("org.kde.NotificationManager"),
        QStringLiteral("RegisterWatcher")
    );
    QDBusMessage regRep = watchBus.call(reg, QDBus::Block, 800);
    if (regRep.type() != QDBusMessage::ReplyMessage) return false;
    std::lock_guard lock(watcherMutex);
    watcherOwner=owner.value().toStdString();
    return true;
} catch (...) { return false; }

void qt_kde_invoke_notif_action(uint32_t dbus_id, const char *action_key_utf8) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return;
    if (dbus_id == 0 || !action_key_utf8) return;
    std::lock_guard lock(watcherMutex);
    if (watcherOwner.empty()) return;
    QDBusConnection bus(QStringLiteral("dynais_notif_suppress_bus"));
    if (!bus.isConnected()) return;
    QDBusMessage msg = QDBusMessage::createMethodCall(
        QString::fromStdString(watcherOwner),
        QStringLiteral("/org/freedesktop/Notifications"),
        QStringLiteral("org.kde.NotificationManager"),
        QStringLiteral("InvokeAction")
    );
    msg << static_cast<uint>(dbus_id) << QString::fromUtf8(action_key_utf8);
    bus.send(msg);
} catch (...) { return; }

bool qt_setup_kwin_watcher(const char *js_file_path_utf8) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return false;
    if (!g_bridge || !js_file_path_utf8) return false;
    QDBusConnection bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) return false;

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
} catch (...) { return false; }

void qt_sync_kglobalaccel_shortcuts(const char *json_utf8) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return;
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
                    bus.send(regMsg);

                    QDBusMessage setMsg = QDBusMessage::createMethodCall(
                        QStringLiteral("org.kde.kglobalaccel"),
                        QStringLiteral("/kglobalaccel"),
                        QStringLiteral("org.kde.KGlobalAccel"),
                        QStringLiteral("setShortcut")
                    );
                    QList<int> keys = {keyInt};
                    // flags = 2 (SetPresent) | 4 (NoAutoloading)
                    setMsg << actionId << QVariant::fromValue(keys) << static_cast<uint>(6u);
                    bus.send(setMsg);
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
            bus.send(clrMsg);

            QDBusMessage unregMsg = QDBusMessage::createMethodCall(
                QStringLiteral("org.kde.kglobalaccel"),
                QStringLiteral("/kglobalaccel"),
                QStringLiteral("org.kde.KGlobalAccel"),
                QStringLiteral("unregister")
            );
            unregMsg << QStringLiteral("dynais") << id;
            bus.send(unregMsg);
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
} catch (...) { return; }

bool qt_set_krunner_service_takeover(bool enable) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return false;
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
} catch (...) { return false; }

void qt_hide_krunner() noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return;
    QDBusConnection bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) return;
    QDBusMessage msg = QDBusMessage::createMethodCall(
        QStringLiteral("org.kde.krunner"),
        QStringLiteral("/MainApplication"),
        QStringLiteral("org.qtproject.Qt.QApplication"),
        QStringLiteral("closeAllWindows")
    );
    bus.send(msg);
} catch (...) { return; }

extern "C" void qt_restart_daemon() noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return;
    QMetaObject::invokeMethod(qApp, [] { QCoreApplication::exit(43); }, Qt::QueuedConnection);
} catch (...) { return; }

void qt_trim_qml_gc() noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return;
    if (!g_qml_engine) return;
    if (QThread::currentThread() == g_qml_engine->thread()) {
        collectAndTrimQmlCache();
    } else {
        QMetaObject::invokeMethod(g_qml_engine, collectAndTrimQmlCache, Qt::QueuedConnection);
    }
} catch (...) { return; }

int qt_run_daemon_app(
    int argc,
    char **argv,
    const char *version_utf8,
    void *rust_ctx,
    dynais::InitialJson snapshot,
    bool use_layer_shell,
    int wake,
    void (*on_ready_cb)(void *)
) noexcept try {
    // Lock swap interval to 1 (VSync) so Qt Quick animations run smoothly at the
    // monitor's native refresh rate. Opt into software rendering only if requested.
    QSurfaceFormat fmt = QSurfaceFormat::defaultFormat();
    fmt.setSwapInterval(1);
    QSurfaceFormat::setDefaultFormat(fmt);

    if (qEnvironmentVariableIsSet("DYNAIS_SOFTWARE")) {
        QQuickWindow::setGraphicsApi(QSGRendererInterface::Software);
    }

    auto initial=snapshot.copy();
    if(!initial || initial->isEmpty() || argc<=0 || !argv || argv[argc]) return 1;
    dynais::installPortalDiagnostics();
    QGuiApplication::setDesktopFileName(QStringLiteral("dev.dynais.Overlay"));
    QGuiApplication app(argc, argv);
    dynais::observeShutdown(app,wake);
    // KWin can close the layer surface when its output becomes a mirror.
    app.setQuitOnLastWindowClosed(false);
    // At 1x the island uses small icons. A 512px atlas accommodates them
    // without reserving a 1024px texture for the full overlay surface.
    if (app.devicePixelRatio() <= 1.0 && !qEnvironmentVariableIsSet("QSG_ATLAS_WIDTH")
        && !qEnvironmentVariableIsSet("QSG_ATLAS_HEIGHT")) {
        qputenv("QSG_ATLAS_WIDTH", "512");
        qputenv("QSG_ATLAS_HEIGHT", "512");
    }
    QPixmapCache::setCacheLimit(4096);
    app.setApplicationName(QStringLiteral("dynais"));
    app.setApplicationVersion(QString::fromUtf8(version_utf8 ? version_utf8 : ""));

    DynaisQtBridge bridge(rust_ctx, use_layer_shell);
    g_bridge = &bridge;
    bridge.applyPatch(0, 0, *initial);
    initial.reset();

    LiveDesktop live(bridge);
    LyricStrip lyrics;
    auto syncLyrics = [&bridge, &lyrics] {
        const bool enabled = bridge.syncedLyrics();
        lyrics.update(enabled, enabled && bridge.hasMedia() ? bridge.playback() : QVariantMap{});
    };
    QObject::connect(&bridge, &DynaisQtBridge::mediaProgressChanged, &lyrics, syncLyrics);
    QObject::connect(&bridge, &DynaisQtBridge::mediaChanged, &lyrics, syncLyrics);
    QObject::connect(&bridge, &DynaisQtBridge::configChanged, &lyrics, syncLyrics);
    syncLyrics();
    FileShelf shelf(live);
    QObject::connect(&shelf, &FileShelf::copyRequested, &bridge, &DynaisQtBridge::copyShelfFile);
    ClipboardHistory clips(bridge, live);
    Connections links(live, bridge);
    Studio studio;
    QObject::connect(&live,&LiveDesktop::exposureChanged,&studio,[&]{
        if(live.isLocked()) studio.lock();
    });
    QQmlApplicationEngine engine;
    engine.addImageProvider(QStringLiteral("dynais-icon"), new dynais::IconProvider);
    engine.rootContext()->setContextProperty(QStringLiteral("Studio"), &studio);
    engine.addImageProvider(QStringLiteral("media-cover"), new MediaCoverProvider);
    g_qml_engine = &engine;
    struct Reset { ~Reset(){g_qml_engine=nullptr; g_bridge=nullptr;} } reset;
    dynais::Lifetime lifetime;
    engine.rootContext()->setContextProperty(QStringLiteral("Bridge"), &bridge);
    engine.rootContext()->setContextProperty(QStringLiteral("Live"), &live);
    engine.rootContext()->setContextProperty(QStringLiteral("Lyrics"), &lyrics);
    engine.rootContext()->setContextProperty(QStringLiteral("Shelf"), &shelf);
    engine.rootContext()->setContextProperty(QStringLiteral("Clips"), &clips);
    engine.rootContext()->setContextProperty(QStringLiteral("Links"), &links);

    const QUrl qmlUrl(use_layer_shell ? QStringLiteral("qrc:/dynais/main.qml")
                                    : QStringLiteral("qrc:/dynais/fallback.qml"));
    // A layer surface takes its output at creation. Let the initial output-order
    // events arrive before the first show, just as on a hotplug recovery.
    if (use_layer_shell) engine.setInitialProperties({{QStringLiteral("visible"), false}});
    engine.load(qmlUrl);

    if (engine.rootObjects().isEmpty() && use_layer_shell) {
        // Signal Rust main() to re-exec cleanly on XCB/XWayland if compositor lacks zwlr_layer_shell_v1!
        return 42;
    }

    if (engine.rootObjects().isEmpty()) {
        return 1;
    }

    if (auto *win = qobject_cast<QQuickWindow *>(engine.rootObjects().first())) {
        if (!qEnvironmentVariableIsSet("DYNAIS_SOFTWARE")) {
            QObject::connect(win, &QQuickWindow::sceneGraphError, &app, [](QQuickWindow::SceneGraphError, const QString &) {
                QCoreApplication::exit(44);
            }, Qt::QueuedConnection);
        }
        bridge.attachWindow(win);
        live.setWindow(win);
        // Startup bindings and image decoding keep temporary objects alive until the first frame.
        QObject::connect(win, &QQuickWindow::frameSwapped, &engine, [&engine] {
            engine.collectGarbage();
            engine.trimComponentCache();
            dynais::releaseStartupPages();
        }, Qt::ConnectionType(Qt::QueuedConnection | Qt::SingleShotConnection));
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
    QDBusConnection::sessionBus().connect(
        QStringLiteral("org.gnome.SettingsDaemon.Power"),
        QStringLiteral("/org/gnome/SettingsDaemon/Power"),
        QStringLiteral("org.freedesktop.DBus.Properties"),
        QStringLiteral("PropertiesChanged"),
        &bridge,
        SLOT(onGnomePowerPropsChanged(QString,QVariantMap,QStringList))
    );

    auto bus=QDBusConnection::sessionBus();
    if(bus.isConnected() && bus.registerService(QStringLiteral("org.dynais.Daemon"))){
        auto *adapter=new KWinDBusAdapter(&bridge);
        if(!bus.registerObject(QStringLiteral("/Dynais"),adapter,QDBusConnection::ExportAllSlots)) delete adapter;
    }
    bridge.startMediaWatch();
    struct SessionCleanup {
        ~SessionCleanup() noexcept {
            rust_shutdown();
            try { QDBusConnection::disconnectFromBus(QStringLiteral("dynais_notif_suppress_bus")); }
            catch (...) {}
        }
    } cleanup;
    if (on_ready_cb) on_ready_cb(rust_ctx);
    dynais::releaseStartupPages();
    return app.exec();
} catch (...) { return 1; }

} // extern "C"

#include "moc_bridge_shim.cpp"
#include "qrc_dynais.cpp"

#include "dynais_bytecode.h"
