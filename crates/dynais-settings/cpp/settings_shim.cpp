#include "../../bridge_lifetime.h"
#include "../../icon_provider.h"
#include <QStyleHints>
#include <QPalette>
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
#include <QMessageBox>
#include <QCheckBox>
#include <QVBoxLayout>
#include <QScrollArea>
#include <QDialogButtonBox>
#include <QLabel>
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

bool SettingsQtBridge::systemLight() const {
#if QT_VERSION >= QT_VERSION_CHECK(6,5,0)
    const auto scheme=QGuiApplication::styleHints()->colorScheme();
    if(scheme!=Qt::ColorScheme::Unknown) return scheme==Qt::ColorScheme::Light;
#endif
    return QGuiApplication::palette().color(QPalette::Window).lightness()>127;
}

SettingsQtBridge::SettingsQtBridge(void *rustCtx, QObject *parent)
    : QObject(parent), m_rust(rustCtx) {
    connect(qApp, &QGuiApplication::applicationStateChanged, this, [this](Qt::ApplicationState state) {
        if (state == Qt::ApplicationActive) callRust("refreshLayout");
    });
#if QT_VERSION >= QT_VERSION_CHECK(6,5,0)
    connect(qApp->styleHints(), &QStyleHints::colorSchemeChanged, this, &SettingsQtBridge::systemLightChanged);
#else
    connect(qApp, &QGuiApplication::paletteChanged, this, &SettingsQtBridge::systemLightChanged);
#endif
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
                if (it.key() == QStringLiteral("restorePreview")) {
                    const auto preview=it.value().toMap();
                    const auto items=preview.value("shortcuts").toList();
                    auto *dlg=new QDialog;
                    dlg->setAttribute(Qt::WA_DeleteOnClose);
                    dlg->setWindowModality(Qt::ApplicationModal);
                    dlg->setWindowTitle("DynaIS — Restore / Geri yükle");
                    auto *layout=new QVBoxLayout(dlg);
                    const bool tr=cfg().value("language").toString()=="tr";
                    layout->addWidget(new QLabel(tr ?
                        "Ayarlar geri yüklensin mi? Güncelleme tercihleri korunacak.\nYalnız güvendiğiniz komutları seçin. Seçilenler mevcut listeyi değiştirir." :
                        "Restore preferences? Update policy is preserved.\nOnly select trusted commands. Selected entries replace your current list."));
                    if (preview.value("themes").toBool())
                        layout->addWidget(new QLabel(tr?"Özel temalar değiştirilecek.":"Custom themes will be replaced."));
                    if (preview.value("layout").toBool())
                        layout->addWidget(new QLabel(tr?"Kontrol Merkezi düzeni değiştirilecek.":"Control Center layout will be replaced."));
                    auto *area=new QScrollArea;
                    auto *content=new QWidget;
                    auto *rows=new QVBoxLayout(content);
                    QList<QCheckBox*> boxes;
                    for (const auto &v:items) {
                        auto *box=new QCheckBox(tr?"Bu komutu içe aktar":"Import this command");
                        auto *label=new QLabel(v.toMap().value("cmd").toString());
                        label->setTextFormat(Qt::PlainText);
                        label->setTextInteractionFlags(Qt::TextSelectableByMouse);
                        rows->addWidget(label);rows->addWidget(box);boxes.append(box);
                    }
                    const auto commands = preview.value("commands").toList();
                    QList<QCheckBox*> slashBoxes;
                    const auto labels = this->tr();
                    if (!commands.isEmpty()) {
                        rows->addWidget(new QLabel(labels.value("slash_title").toString()));
                        for (const auto &value : commands) {
                            const auto item = value.toMap();
                            auto *label = new QLabel("/" + item.value("name").toString() + "\n"
                                                     + item.value("command").toString());
                            label->setTextFormat(Qt::PlainText);
                            label->setTextInteractionFlags(Qt::TextSelectableByMouse);
                            auto *box = new QCheckBox(labels.value("slash_import").toString());
                            rows->addWidget(label);
                            rows->addWidget(box);
                            slashBoxes.append(box);
                        }
                    }
                    auto *clearCommands = new QCheckBox(labels.value("slash_title").toString()
                                                        + " — " + labels.value("desk_clear").toString());
                    clearCommands->setVisible(!preview.value("commands").isNull() && commands.isEmpty());
                    rows->addWidget(clearCommands);
                    area->setWidget(content);area->setWidgetResizable(true);layout->addWidget(area);
                    auto *clear=new QCheckBox(tr?"Mevcut kısayolların tümünü sil":"Clear all existing shortcuts");
                    clear->setVisible(!preview.value("shortcuts").isNull() && items.isEmpty());
                    layout->addWidget(clear);
                    auto *buttons=new QDialogButtonBox(QDialogButtonBox::Ok|QDialogButtonBox::Cancel);
                    layout->addWidget(buttons);
                    connect(buttons,&QDialogButtonBox::accepted,dlg,&QDialog::accept);
                    connect(buttons,&QDialogButtonBox::rejected,dlg,&QDialog::reject);
                    connect(dlg,&QDialog::finished,this,[this,boxes,clear,slashBoxes,clearCommands,id=preview.value("id")](int result){
                        QVariantList selected;
                        for(int i=0;i<boxes.size();++i) if(boxes[i]->isChecked()) selected.append(i);
                        for (int i=0; i<slashBoxes.size(); ++i) {
                            if (slashBoxes[i]->isChecked()) selected.append(QStringLiteral("slash:%1").arg(i));
                        }
                        if (clearCommands->isChecked()) selected.append(QStringLiteral("slash:clear"));
                        callRust("confirmRestore",{id,result==QDialog::Accepted,selected,clear->isChecked()});
                    });
                    dlg->resize(580,370);dlg->open();
                    continue;
                }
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
    // Rust queues the current snapshot and the preview as one ordered operation.
    m_saveTimer.stop();
    callRust("sendPreviewCmd", {cmd, a1, a2});
}

extern "C" {

void qt_settings_push_patch(const char *json_ptr, size_t json_len) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return;
    auto copy=dynais::copyBytes(json_ptr,json_len);
    if(!copy) return;
    const auto &bytes=*copy;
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
} catch (...) { return; }

void qt_settings_apps_ready() noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return;
    std::lock_guard lock(g_bridge_mutex);
    if (auto *bridge = g_settings_bridge) {
        QMetaObject::invokeMethod(bridge, &SettingsQtBridge::publishInstalledApps, Qt::QueuedConnection);
    }
} catch (...) { return; }

void qt_settings_defer_save() noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return;
    std::unique_lock lock(g_bridge_mutex);
    if (auto *b=g_settings_bridge) {
        if (b->thread()==QThread::currentThread()) { lock.unlock(); b->deferSave(); }
        else QMetaObject::invokeMethod(b,&SettingsQtBridge::deferSave,Qt::QueuedConnection);
    }
} catch (...) { return; }

void qt_settings_raise_window(const char *token_ptr, size_t token_len) noexcept try {
    dynais::Lease lease;
    if (!lease.valid) return;
    auto copy=dynais::copyBytes(token_ptr,token_len,512);
    std::lock_guard lock(g_bridge_mutex);
    if(!copy || !g_settings_bridge) return;
    auto token=std::move(*copy);
    QMetaObject::invokeMethod(g_settings_bridge,
        [token]() {
            if (!g_settings_window) return;
            if (!token.isEmpty()) {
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
} catch (...) { return; }

int qt_run_settings_app(
    int argc,
    char **argv,
    const char *version_utf8,
    void *rust_ctx,
    dynais::InitialJson snapshot,
    const unsigned char *icon_png_ptr,
    size_t icon_png_len, int wake
) noexcept try {
    auto initial=snapshot.copy();
    if(!initial || initial->isEmpty() || argc<=0 || !argv || argv[argc] || (!icon_png_ptr && icon_png_len)
       || icon_png_len>std::numeric_limits<uint>::max()) return 1;
    dynais::installPortalDiagnostics();
    QGuiApplication::setDesktopFileName(QStringLiteral("dynais-settings"));
    QApplication app(argc, argv);
    dynais::observeShutdown(app,wake);
    app.setApplicationName(QStringLiteral("dynais-settings"));
    app.setApplicationVersion(QString::fromUtf8(version_utf8 ? version_utf8 : ""));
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
    bridge.applyPatch(*initial);
    initial.reset();

    QQmlApplicationEngine engine;
    engine.addImageProvider(QStringLiteral("dynais-icon"), new dynais::IconProvider);
    struct Reset { ~Reset(){g_settings_window=nullptr; setSettingsBridge(nullptr);} } reset;
    dynais::Lifetime lifetime;
    engine.rootContext()->setContextProperty(QStringLiteral("Settings"), &bridge);
    engine.load(QUrl(QStringLiteral("qrc:/dynais-settings/settings.qml")));

    if (engine.rootObjects().isEmpty()) {
        return 1;
    }

    if (auto *win = qobject_cast<QQuickWindow *>(engine.rootObjects().constFirst())) {
        g_settings_window = win;
        // Startup bindings and image decoding keep temporary objects alive until the first frame.
        QObject::connect(win, &QQuickWindow::frameSwapped, &engine, [&engine] {
            engine.collectGarbage();
            engine.trimComponentCache();
            dynais::releaseStartupPages();
        }, Qt::ConnectionType(Qt::QueuedConnection | Qt::SingleShotConnection));
        if (!appIcon.isNull()) {
            win->setIcon(appIcon);
        }
    }

    dynais::releaseStartupPages();
    int code = app.exec();
    return code;
} catch (...) { return 1; }

} // extern "C"

#include "moc_settings_shim.cpp"

#include "dynais_bytecode.h"
