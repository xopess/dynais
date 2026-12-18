#include "settings_shim.h"

#include <mutex>
#include <QApplication>
#include <QColor>
#include <QColorDialog>
#include <QDir>
#include <QFileDialog>
#include <QMetaProperty>
#include <QSet>
#include "qrc_settings.cpp"
#include <QIcon>
#include <QInputDialog>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QMetaObject>
#include <QPixmap>
#include <QPointer>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickWindow>
#include <QThread>
#include <QTimer>
#include <QUrl>

static SettingsQtBridge *g_settings_bridge = nullptr;
static std::mutex g_bridge_mutex;

// Workers may finish while the settings window is closing. Posting under the
// same lock as detachment keeps the receiver alive until Qt owns the event.
static void setSettingsBridge(SettingsQtBridge *bridge) {
    std::lock_guard lock(g_bridge_mutex);
    g_settings_bridge = bridge;
}

static QPointer<QQuickWindow> g_settings_window;

SettingsQtBridge::SettingsQtBridge(void *rustCtx, QObject *parent)
    : QObject(parent), m_rust(rustCtx) {
    m_saveTimer.setSingleShot(true);
    m_saveTimer.setInterval(90);
    connect(&m_saveTimer, &QTimer::timeout, this, [this] { callRust("flushConfig"); });
    connect(qApp, &QCoreApplication::aboutToQuit, this, [this] {
        if (m_saveTimer.isActive()) {
            m_saveTimer.stop();
            callRust("flushConfig");
        }
    });
}

void SettingsQtBridge::applyPatch(const QByteArray &jsonBytes) {
    QSet<int> notifications;
    if (!jsonBytes.isEmpty()) {
        QJsonParseError err;
        QJsonDocument doc = QJsonDocument::fromJson(jsonBytes, &err);
        if (err.error == QJsonParseError::NoError && doc.isObject()) {
            const QVariantMap patch = doc.object().toVariantMap();
            for (auto it = patch.constBegin(); it != patch.constEnd(); ++it) {
                if (m_props.value(it.key()) == it.value()) continue;
                m_props.insert(it.key(), it.value());
                const int index = staticMetaObject.indexOfProperty(it.key().toLatin1().constData());
                if (index >= 0) notifications.insert(staticMetaObject.property(index).notifySignalIndex());
            }
        }
    }
    for (const int signal : notifications) staticMetaObject.method(signal).invoke(this, Qt::DirectConnection);
}

void SettingsQtBridge::callRust(const char *method, const QVariantList &args) {
    if (!m_rust) return;
    QByteArray json = QJsonDocument(QJsonArray::fromVariantList(args)).toJson(QJsonDocument::Compact);
    rust_settings_on_slot(m_rust, method, json.constData());
}

void SettingsQtBridge::loadInstalledApps() { callRust("loadInstalledApps"); }
void SettingsQtBridge::setIntKey(const QString &key, int val) { callRust("setIntKey", {key, val}); }
void SettingsQtBridge::setBoolKey(const QString &key, bool val) { callRust("setBoolKey", {key, val}); }
void SettingsQtBridge::setStrKey(const QString &key, const QString &val) { callRust("setStrKey", {key, val}); }
void SettingsQtBridge::setOpacityPct(int pct) { callRust("setOpacityPct", {pct}); }
void SettingsQtBridge::selectClockFont(const QString &fontId) { callRust("selectClockFont", {fontId}); }
void SettingsQtBridge::selectLanguage(const QString &langCode) { callRust("selectLanguage", {langCode}); }
void SettingsQtBridge::selectTheme(int idx) { callRust("selectTheme", {idx}); }

void SettingsQtBridge::pickColor(const QString &key, const QString &dialogTitle) {
    QVariantMap c = cfg();
    QColor initial(c.value(key, QStringLiteral("#89b4fa")).toString());
    QColor chosen = QColorDialog::getColor(initial, nullptr, dialogTitle);
    if (chosen.isValid()) {
        callRust("setStrKey", {key, chosen.name()});
    }
}

void SettingsQtBridge::createCustomTheme() {
    QVariantMap c = cfg();
    QVariantMap t = tr();
    QColor bg(c.value(QStringLiteral("bg_color"), QStringLiteral("#0d0e13")).toString());
    QColor acc(c.value(QStringLiteral("accent_color"), QStringLiteral("#89b4fa")).toString());
    QColor txt(c.value(QStringLiteral("text_color"), QStringLiteral("#f8fafc")).toString());

    QColor cBg = QColorDialog::getColor(bg, nullptr, t.value(QStringLiteral("btn_pick_bg"), QStringLiteral("Arka Plan Rengi")).toString());
    if (cBg.isValid()) bg = cBg;
    QColor cAcc = QColorDialog::getColor(acc, nullptr, t.value(QStringLiteral("btn_pick_accent"), QStringLiteral("Vurgu Rengi")).toString());
    if (cAcc.isValid()) acc = cAcc;
    QColor cTxt = QColorDialog::getColor(txt, nullptr, t.value(QStringLiteral("btn_pick_text"), QStringLiteral("Yazı Rengi")).toString());
    if (cTxt.isValid()) txt = cTxt;

    bool ok = false;
    QString name = QInputDialog::getText(
        nullptr,
        t.value(QStringLiteral("btn_custom_theme"), QStringLiteral("Özel Tema")).toString(),
        t.value(QStringLiteral("lbl_theme_name"), QStringLiteral("Tema Adı:")).toString(),
        QLineEdit::Normal,
        QStringLiteral("Özel Tema"),
        &ok
    );
    if (ok && !name.trimmed().isEmpty()) {
        callRust("saveCustomTheme", {name.trimmed(), bg.name(), acc.name(), txt.name()});
    } else {
        callRust("applyCustomColors", {bg.name(), acc.name(), txt.name()});
    }
}

void SettingsQtBridge::addShortcut(const QString &name, const QString &icon, const QString &cmd) {
    callRust("addShortcut", {name, icon, cmd});
}
void SettingsQtBridge::updateShortcut(int row, const QString &name, const QString &icon, const QString &cmd) {
    callRust("updateShortcut", {row, name, icon, cmd});
}
void SettingsQtBridge::deleteShortcut(int row) { callRust("deleteShortcut", {row}); }
void SettingsQtBridge::moveShortcut(int row, int delta) { callRust("moveShortcut", {row, delta}); }
void SettingsQtBridge::resetShortcuts() { callRust("resetShortcuts"); }

void SettingsQtBridge::exportBackupDialog() {
    QVariantMap t = tr();
    QString defPath = QDir::homePath() + QStringLiteral("/dynais_yedek.json");
    QString dest = QFileDialog::getSaveFileName(
        nullptr,
        t.value(QStringLiteral("btn_export_backup"), QStringLiteral("Yedeği Dosyaya Kaydet")).toString(),
        defPath,
        QStringLiteral("JSON (*.json)")
    );
    if (!dest.isEmpty()) {
        callRust("exportBackup", {dest});
    }
}

void SettingsQtBridge::importBackupDialog() {
    QVariantMap t = tr();
    QString src = QFileDialog::getOpenFileName(
        nullptr,
        t.value(QStringLiteral("btn_import_backup"), QStringLiteral("Dosyadan Yedek Yükle")).toString(),
        QDir::homePath(),
        QStringLiteral("JSON (*.json)")
    );
    if (!src.isEmpty()) {
        callRust("importBackup", {src});
    }
}

void SettingsQtBridge::createQuickSnapshot() { callRust("createQuickSnapshot"); }
void SettingsQtBridge::restoreLatestSnapshot() { callRust("restoreLatestSnapshot"); }
void SettingsQtBridge::restartService() {
    if (m_saveTimer.isActive()) {
        m_saveTimer.stop();
        callRust("flushConfig");
    }
    callRust("restartService");
}
void SettingsQtBridge::checkUpdate() { callRust("checkUpdate"); }
void SettingsQtBridge::installUpdate() { callRust("installUpdate"); }
void SettingsQtBridge::sendPreviewCmd(const QString &cmd, const QString &a1, const QString &a2) {
    callRust("sendPreviewCmd", {cmd, a1, a2});
}

extern "C" {

void qt_settings_push_patch(const char *json_ptr, size_t json_len) {
    QByteArray bytes(json_ptr ? json_ptr : "", static_cast<qsizetype>(json_len));
    std::unique_lock lock(g_bridge_mutex);
    auto *bridge = g_settings_bridge;
    if (!bridge) return;
    if (QThread::currentThread() == bridge->thread()) {
        lock.unlock();
        bridge->applyPatch(bytes);
    } else {
        QMetaObject::invokeMethod(bridge, [bridge, bytes]() { bridge->applyPatch(bytes); },
                                  Qt::QueuedConnection);
    }
}

void qt_settings_apps_ready() {
    std::lock_guard lock(g_bridge_mutex);
    if (auto *bridge = g_settings_bridge) {
        QMetaObject::invokeMethod(bridge, &SettingsQtBridge::publishInstalledApps, Qt::QueuedConnection);
    }
}

void qt_settings_defer_save() {
    if (g_settings_bridge) g_settings_bridge->deferSave();
}

void qt_settings_raise_window(const char *token_ptr, size_t token_len) {
    if (!g_settings_window) return;
    QByteArray token = (token_ptr && token_len > 0)
        ? QByteArray(token_ptr, static_cast<qsizetype>(token_len))
        : QByteArray();
    QMetaObject::invokeMethod(
        g_settings_window,
        [token]() {
            if (!g_settings_window) return;
            if (!token.isEmpty()) {
                qputenv("XDG_ACTIVATION_TOKEN", token);
                g_settings_window->showNormal();
                g_settings_window->raise();
                g_settings_window->requestActivate();
            } else {
                // Without a Wayland activation token, requestActivate() triggers GNOME's
                // "Window is ready" notification instead of raising; remapping places it on top.
                g_settings_window->hide();
                QTimer::singleShot(30, g_settings_window, []() {
                    if (!g_settings_window) return;
                    g_settings_window->showNormal();
                    g_settings_window->raise();
                    g_settings_window->requestActivate();
                });
            }
        },
        Qt::QueuedConnection
    );
}

int qt_run_settings_app(
    int argc,
    char **argv,
    const char *version_utf8,
    void *rust_ctx,
    const char *initial_json_ptr,
    size_t initial_json_len,
    const unsigned char *icon_png_ptr,
    size_t icon_png_len
) {
    QApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("dynais-settings"));
    app.setApplicationVersion(QString::fromUtf8(version_utf8 ? version_utf8 : "4.0.0"));
    app.setDesktopFileName(QStringLiteral("dynais-settings"));
    app.setStyle(QStringLiteral("Fusion"));

    QIcon appIcon;
    if (icon_png_ptr && icon_png_len > 0) {
        QPixmap pm;
        if (pm.loadFromData(icon_png_ptr, static_cast<uint>(icon_png_len), "PNG")) {
            appIcon.addPixmap(pm);
        }
    }
    if (appIcon.isNull()) {
        appIcon = QIcon::fromTheme(QStringLiteral("dynais-settings"));
    }
    if (!appIcon.isNull()) {
        app.setWindowIcon(appIcon);
    }

    SettingsQtBridge bridge(rust_ctx);
    setSettingsBridge(&bridge);
    bridge.applyPatch(QByteArray(initial_json_ptr, static_cast<qsizetype>(initial_json_len)));

    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty(QStringLiteral("Settings"), &bridge);
    engine.load(QUrl(QStringLiteral("qrc:/dynais-settings/settings.qml")));

    if (engine.rootObjects().isEmpty()) {
        setSettingsBridge(nullptr);
        return 1;
    }

    if (auto *win = qobject_cast<QQuickWindow *>(engine.rootObjects().constFirst())) {
        g_settings_window = win;
        if (!appIcon.isNull()) {
            win->setIcon(appIcon);
        }
    }

    int code = app.exec();
    g_settings_window = nullptr;
    setSettingsBridge(nullptr);
    return code;
}

} // extern "C"

#include "moc_settings_shim.cpp"
