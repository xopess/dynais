#include "settings_shim.h"

#include <QApplication>
#include <QColor>
#include <QColorDialog>
#include <QDir>
#include <QFileDialog>
#include <QFontDatabase>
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
static QPointer<QQuickWindow> g_settings_window;

SettingsQtBridge::SettingsQtBridge(void *rustCtx, QObject *parent)
    : QObject(parent), m_rust(rustCtx) {}

void SettingsQtBridge::applyPatch(const QByteArray &jsonBytes) {
    if (!jsonBytes.isEmpty()) {
        QJsonParseError err;
        QJsonDocument doc = QJsonDocument::fromJson(jsonBytes, &err);
        if (err.error == QJsonParseError::NoError && doc.isObject()) {
            const QVariantMap patch = doc.object().toVariantMap();
            for (auto it = patch.constBegin(); it != patch.constEnd(); ++it) {
                m_props.insert(it.key(), it.value());
            }
        }
    }
    emit stateChanged();
}

void SettingsQtBridge::callRust(const char *method, const QVariantList &args) {
    if (!m_rust) return;
    QByteArray json = QJsonDocument(QJsonArray::fromVariantList(args)).toJson(QJsonDocument::Compact);
    rust_settings_on_slot(m_rust, method, json.constData());
}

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
void SettingsQtBridge::checkUpdate() { callRust("checkUpdate"); }
void SettingsQtBridge::installUpdate() { callRust("installUpdate"); }
void SettingsQtBridge::sendPreviewCmd(const QString &cmd, const QString &a1, const QString &a2) {
    callRust("sendPreviewCmd", {cmd, a1, a2});
}

extern "C" {

void qt_settings_push_patch(const char *json_ptr, size_t json_len) {
    if (!g_settings_bridge) return;
    QByteArray bytes(json_ptr ? json_ptr : "", static_cast<qsizetype>(json_len));
    if (QThread::currentThread() == g_settings_bridge->thread()) {
        g_settings_bridge->applyPatch(bytes);
    } else {
        QMetaObject::invokeMethod(
            g_settings_bridge,
            [bytes]() {
                if (g_settings_bridge) g_settings_bridge->applyPatch(bytes);
            },
            Qt::QueuedConnection
        );
    }
}

void qt_settings_add_app_font(const char *ttf_path_utf8) {
    if (!g_settings_bridge || !ttf_path_utf8) return;
    QString p = QString::fromUtf8(ttf_path_utf8);
    QMetaObject::invokeMethod(
        g_settings_bridge,
        [p]() { QFontDatabase::addApplicationFont(p); },
        Qt::AutoConnection
    );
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
    const char *qml_ptr,
    size_t qml_len,
    const unsigned char *icon_png_ptr,
    size_t icon_png_len
) {
    QApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("dynais-settings"));
    app.setApplicationVersion(QString::fromUtf8(version_utf8 ? version_utf8 : "3.0.1"));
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
    g_settings_bridge = &bridge;
    bridge.applyPatch(QByteArray(initial_json_ptr, static_cast<qsizetype>(initial_json_len)));

    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty(QStringLiteral("Settings"), &bridge);
    engine.loadData(QByteArray(qml_ptr, static_cast<qsizetype>(qml_len)), QUrl(QStringLiteral("qrc:/settings.qml")));

    if (engine.rootObjects().isEmpty()) {
        g_settings_bridge = nullptr;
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
    g_settings_bridge = nullptr;
    return code;
}

} // extern "C"

#include "moc_settings_shim.cpp"
