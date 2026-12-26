#pragma once
#include <QCoreApplication>

#include <QObject>
#include <QTimer>
#include <QString>
#include <QVariantList>
#include <QVariantMap>
#include <cstdint>

extern "C" {
void rust_settings_on_slot(void *rust_ctx, const char *method_utf8, const char *args_json_utf8);
}

class SettingsQtBridge : public QObject {
    Q_OBJECT

    Q_PROPERTY(QVariantMap widgetState READ widgetState NOTIFY widgetStateChanged)
    Q_PROPERTY(bool systemLight READ systemLight NOTIFY systemLightChanged)
    Q_PROPERTY(QVariantMap cfg READ cfg NOTIFY cfgChanged)
    Q_PROPERTY(QVariantMap tr READ tr NOTIFY trChanged)
    Q_PROPERTY(QVariantList shortcuts READ shortcuts NOTIFY shortcutsChanged)
    Q_PROPERTY(QVariantList installedApps READ installedApps NOTIFY installedAppsChanged)
    Q_PROPERTY(QVariantList clockFonts READ clockFonts NOTIFY clockFontsChanged)
    Q_PROPERTY(QVariantList languages READ languages NOTIFY languagesChanged)
    Q_PROPERTY(QVariantList themes READ themes NOTIFY themesChanged)
    Q_PROPERTY(int selectedThemeIdx READ selectedThemeIdx NOTIFY themesChanged)
    Q_PROPERTY(QString appVersion READ appVersion NOTIFY appVersionChanged)
    Q_PROPERTY(QString backupStatus READ backupStatus NOTIFY statusChanged)
    Q_PROPERTY(QString updateStatus READ updateStatus NOTIFY statusChanged)
    Q_PROPERTY(QString restartStatus READ restartStatus NOTIFY statusChanged)
    Q_PROPERTY(bool updateBusy READ updateBusy NOTIFY statusChanged)
    Q_PROPERTY(bool updateAvailable READ updateAvailable NOTIFY statusChanged)

public:
    explicit SettingsQtBridge(void *rustCtx, QObject *parent = nullptr);
    void publishInstalledApps() { callRust("publishInstalledApps"); }
    void deferSave() { m_saveTimer.start(); }
    Q_INVOKABLE void loadInstalledApps();
    void applyPatch(const QByteArray &jsonBytes);

    QVariantMap widgetState() const { return m_props.value(QStringLiteral("widgetState")).toMap(); }
    Q_INVOKABLE void widgetCommand(const QString &op, const QString &a, const QString &b, const QString &digest) {
        callRust("widgetCommand", {op, a, b, digest});
    }
    bool systemLight() const;
    QVariantMap cfg() const { return m_props.value(QStringLiteral("cfg")).toMap(); }
    QVariantMap tr() const { return m_props.value(QStringLiteral("tr")).toMap(); }
    QVariantList shortcuts() const { return m_props.value(QStringLiteral("shortcuts")).toList(); }
    QVariantList installedApps() const { return m_props.value(QStringLiteral("installedApps")).toList(); }
    QVariantList clockFonts() const { return m_props.value(QStringLiteral("clockFonts")).toList(); }
    QVariantList languages() const { return m_props.value(QStringLiteral("languages")).toList(); }
    QVariantList themes() const { return m_props.value(QStringLiteral("themes")).toList(); }
    int selectedThemeIdx() const { return m_props.value(QStringLiteral("selectedThemeIdx"), -1).toInt(); }
    QString appVersion() const { return m_props.value(QStringLiteral("appVersion"), QCoreApplication::applicationVersion()).toString(); }
    QString backupStatus() const { return m_props.value(QStringLiteral("backupStatus")).toString(); }
    QString updateStatus() const { return m_props.value(QStringLiteral("updateStatus")).toString(); }
    QString restartStatus() const { return m_props.value(QStringLiteral("restartStatus")).toString(); }
    bool updateBusy() const { return m_props.value(QStringLiteral("updateBusy")).toBool(); }
    bool updateAvailable() const { return m_props.value(QStringLiteral("updateAvailable")).toBool(); }

    Q_INVOKABLE void setIntKey(const QString &key, int val);
    Q_INVOKABLE void setBoolKey(const QString &key, bool val);
    Q_INVOKABLE void setStrKey(const QString &key, const QString &val);
    Q_INVOKABLE void setOpacityPct(int pct);
    Q_INVOKABLE void selectClockFont(const QString &fontId);
    Q_INVOKABLE void selectLanguage(const QString &langCode);
    Q_INVOKABLE void selectTheme(int idx);
    Q_INVOKABLE void pickColor(const QString &key, const QString &dialogTitle);
    Q_INVOKABLE void createCustomTheme();

    Q_INVOKABLE void editSlash(const QString &original, const QVariantMap &entry) {
        callRust("editSlash", {original, entry});
    }
    Q_INVOKABLE void addShortcut(const QString &name, const QString &icon, const QString &cmd);
    Q_INVOKABLE void updateShortcut(int row, const QString &name, const QString &icon, const QString &cmd);
    Q_INVOKABLE void deleteShortcut(int row);
    Q_INVOKABLE void moveShortcut(int row, int delta);
    Q_INVOKABLE void resetShortcuts();

    Q_INVOKABLE void exportBackupDialog();
    Q_INVOKABLE void importBackupDialog();
    Q_INVOKABLE void createQuickSnapshot();
    Q_INVOKABLE void restoreLatestSnapshot();

    Q_INVOKABLE void restartService();
    Q_INVOKABLE void checkUpdate();
    Q_INVOKABLE void systemUpdate() { callRust("systemUpdate"); }
    Q_INVOKABLE void installUpdate();
    Q_INVOKABLE void sendPreviewCmd(const QString &cmd, const QString &a1 = QString(), const QString &a2 = QString());

signals:
    void widgetStateChanged();
    void systemLightChanged();
    void cfgChanged();
    void trChanged();
    void shortcutsChanged();
    void installedAppsChanged();
    void clockFontsChanged();
    void languagesChanged();
    void themesChanged();
    void appVersionChanged();
    void statusChanged();

private:
    void callRust(const char *method, const QVariantList &args = QVariantList());

    QTimer m_saveTimer;
    void *m_rust = nullptr;
    QVariantMap m_props;
};
