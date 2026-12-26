#pragma once

#include <QDBusAbstractAdaptor>
#include <QObject>
#include <QQuickWindow>
#include <QRect>
#include <QString>
#include <QUrl>
#include <QTimer>
#include <QProcess>
#include <QVariantList>
#include <QVariantMap>
#include <cstdint>

extern "C" {
void rust_dynais_on_slot(void *rust_ctx, const char *method_utf8, const char *args_json_utf8);
void rust_dynais_on_timer(void *rust_ctx, int timer_id);
}

// Signal bitmask flags
enum DynaisSignalBits : uint32_t {
    SIG_STATE         = 1u << 0,
    SIG_CONFIG        = 1u << 1,
    SIG_MEDIA         = 1u << 2,
    SIG_SYSTEM        = 1u << 3,
    SIG_SHORTCUTS     = 1u << 4,
    SIG_WIFI_LIST     = 1u << 5,
    SIG_BT_LIST       = 1u << 6,
    SIG_SEARCH        = 1u << 7,
    SIG_FS_CURSOR     = 1u << 8,
    SIG_TASK_LIST     = 1u << 9,
    SIG_NOTIF_HISTORY = 1u << 10,
    SIG_CALENDAR      = 1u << 11,
    SIG_CC_LAYOUT     = 1u << 12,
    SIG_TASK_SWITCHED = 1u << 13,
    SIG_DND_GLOW      = 1u << 14,
    SIG_AUDIO_DEVICES = 1u << 15,
    SIG_OPEN_TAB      = 1u << 16,
    SIG_DISPLAY_LIST  = 1u << 17,
};

class DynaisQtBridge : public QObject {
    Q_OBJECT

    // State & Submenu & Fullscreen
    Q_PROPERTY(QString mode READ mode NOTIFY stateChanged)
    Q_PROPERTY(QString ccSubMenu READ ccSubMenu NOTIFY stateChanged)
    Q_PROPERTY(QString wifiError READ wifiError NOTIFY wifiListChanged)
    Q_PROPERTY(bool wifiConnecting READ wifiConnecting NOTIFY wifiListChanged)
    Q_PROPERTY(bool wifiPresent READ wifiPresent NOTIFY systemChanged)
    Q_PROPERTY(bool wiredAvailable READ wiredAvailable NOTIFY systemChanged)
    Q_PROPERTY(bool wiredBusy READ wiredBusy NOTIFY systemChanged)
    Q_PROPERTY(bool hasWidgets READ hasWidgets NOTIFY ccLayoutChanged)
    Q_PROPERTY(bool wiredConnected READ wiredConnected NOTIFY systemChanged)
    Q_PROPERTY(bool btPresent READ btPresent NOTIFY systemChanged)
    Q_PROPERTY(QVariantList ccHiddenTiles READ ccHiddenTiles NOTIFY ccLayoutChanged)
    Q_PROPERTY(QString wifiPasswordSsid READ wifiPasswordSsid NOTIFY wifiListChanged)
    Q_PROPERTY(QVariantList wifiNetworks READ wifiNetworks NOTIFY wifiListChanged)
    Q_PROPERTY(QVariantList btDevices READ btDevices NOTIFY btListChanged)
    Q_PROPERTY(bool btHideUnnamed READ btHideUnnamed NOTIFY configChanged)
    Q_PROPERTY(bool wifiScanning READ wifiScanning NOTIFY wifiListChanged)
    Q_PROPERTY(bool btScanning READ btScanning NOTIFY btListChanged)

    Q_PROPERTY(bool fullscreenActive READ fullscreenActive NOTIFY stateChanged)
    Q_PROPERTY(bool fullscreenHidden READ fullscreenHidden NOTIFY stateChanged)
    Q_PROPERTY(bool cursorPeek READ cursorPeek NOTIFY stateChanged)
    Q_PROPERTY(bool gameCursorBlocked READ gameCursorBlocked NOTIFY stateChanged)
    Q_PROPERTY(bool gamePointerGrabbed READ gamePointerGrabbed NOTIFY stateChanged)
    Q_PROPERTY(QUrl gamescopeCursorImage READ gamescopeCursorImage NOTIFY gamescopeCursorChanged)
    Q_PROPERTY(QPointF gamescopeCursorPosition READ gamescopeCursorPosition NOTIFY gamescopeCursorChanged)
    Q_PROPERTY(bool gamescopeCursorVisible READ gamescopeCursorVisible NOTIFY gamescopeCursorChanged)
    Q_PROPERTY(bool desktopFocused READ desktopFocused NOTIFY stateChanged)
    Q_PROPERTY(bool desktopTypeSearch READ desktopTypeSearch NOTIFY configChanged)
    Q_PROPERTY(bool searchForced READ searchForced NOTIFY stateChanged)
    Q_PROPERTY(bool searchFocusAllowed READ searchFocusAllowed NOTIFY stateChanged)
    Q_PROPERTY(double fsCursorX READ fsCursorX NOTIFY fsCursorChanged)
    Q_PROPERTY(double fsCursorY READ fsCursorY NOTIFY fsCursorChanged)
    Q_PROPERTY(bool fsCursorVisible READ fsCursorVisible NOTIFY fsCursorChanged)

    // Search, OSD Slider & Notification Popup
    Q_PROPERTY(QString searchQuery READ searchQuery NOTIFY searchChanged)
    Q_PROPERTY(QVariantList searchResults READ searchResults NOTIFY searchChanged)
    Q_PROPERTY(int searchWidth READ searchWidth NOTIFY configChanged)
    Q_PROPERTY(QString sliderIcon READ sliderIcon NOTIFY stateChanged)
    Q_PROPERTY(int sliderPct READ sliderPct NOTIFY stateChanged)
    Q_PROPERTY(QString sliderText READ sliderText NOTIFY stateChanged)
    Q_PROPERTY(bool osdPopupActive READ osdPopupActive NOTIFY stateChanged)
    Q_PROPERTY(QString dndGlowEffect READ dndGlowEffect NOTIFY configChanged)
    Q_PROPERTY(QString osdStyle READ osdStyle NOTIFY configChanged)
    Q_PROPERTY(int dndGlowThickness READ dndGlowThickness NOTIFY configChanged)
    Q_PROPERTY(int dndGlowSpeedMs READ dndGlowSpeedMs NOTIFY configChanged)
    Q_PROPERTY(QString dndGlowColor1 READ dndGlowColor1 NOTIFY stateChanged)
    Q_PROPERTY(QString dndGlowColor2 READ dndGlowColor2 NOTIFY stateChanged)
    Q_PROPERTY(QVariantList audioOutputs READ audioOutputs NOTIFY audioDevicesChanged)
    Q_PROPERTY(QVariantList audioInputs READ audioInputs NOTIFY audioDevicesChanged)
    Q_PROPERTY(int micPct READ micPct NOTIFY audioDevicesChanged)
    Q_PROPERTY(bool micMuted READ micMuted NOTIFY audioDevicesChanged)
    Q_PROPERTY(bool audioScanning READ audioScanning NOTIFY audioDevicesChanged)
    Q_PROPERTY(QString notifTitle READ notifTitle NOTIFY stateChanged)
    Q_PROPERTY(QString notifBody READ notifBody NOTIFY stateChanged)
    Q_PROPERTY(QString notifIconUrl READ notifIconUrl NOTIFY stateChanged)
    Q_PROPERTY(int notifDbusId READ notifDbusId NOTIFY stateChanged)
    Q_PROPERTY(QVariantList notifActions READ notifActions NOTIFY stateChanged)
    Q_PROPERTY(QString sudoPromptTitle READ sudoPromptTitle NOTIFY stateChanged)
    Q_PROPERTY(QString sudoPromptSubtitle READ sudoPromptSubtitle NOTIFY stateChanged)
    Q_PROPERTY(QString sudoPromptError READ sudoPromptError NOTIFY stateChanged)
    Q_PROPERTY(bool sudoPromptBusy READ sudoPromptBusy NOTIFY stateChanged)
    Q_PROPERTY(bool notifClickActivate READ notifClickActivate NOTIFY configChanged)

    // Media & Multi-Task Dynamic Island
    Q_PROPERTY(bool hasMedia READ hasMedia NOTIFY mediaChanged)
    Q_PROPERTY(bool isPlaying READ isPlaying NOTIFY mediaChanged)
    Q_PROPERTY(QString trackTitle READ trackTitle NOTIFY mediaChanged)
    Q_PROPERTY(QString trackArtist READ trackArtist NOTIFY mediaChanged)
    Q_PROPERTY(QString trackArt READ trackArt NOTIFY mediaChanged)
    Q_PROPERTY(QString playerIconUrl READ playerIconUrl NOTIFY mediaChanged)
    Q_PROPERTY(QString coverColor1 READ coverColor1 NOTIFY mediaChanged)
    Q_PROPERTY(QString coverColor2 READ coverColor2 NOTIFY mediaChanged)
    Q_PROPERTY(int trackPosSec READ trackPosSec NOTIFY mediaProgressChanged)
    Q_PROPERTY(int trackLenSec READ trackLenSec NOTIFY mediaProgressChanged)
    Q_PROPERTY(QString trackPosText READ trackPosText NOTIFY mediaProgressChanged)
    Q_PROPERTY(QString trackLenText READ trackLenText NOTIFY mediaProgressChanged)
    Q_PROPERTY(double trackProgressRatio READ trackProgressRatio NOTIFY mediaProgressChanged)

    Q_PROPERTY(QVariantMap pulseCapture READ pulseCapture NOTIFY pulseCaptureChanged)
    Q_PROPERTY(QVariantMap quickNotes READ quickNotes NOTIFY toolsChanged)
    Q_PROPERTY(QVariantMap desktopTools READ desktopTools NOTIFY toolsChanged)
    Q_PROPERTY(QVariantList playerChoices READ playerChoices NOTIFY mediaChanged)
    Q_PROPERTY(QVariantMap timing READ timing NOTIFY timingChanged)
    Q_PROPERTY(bool timerCs READ timerCs NOTIFY configChanged)
    Q_PROPERTY(bool timerSound READ timerSound NOTIFY configChanged)
    Q_PROPERTY(bool syncedLyrics READ syncedLyrics NOTIFY configChanged)
    Q_PROPERTY(QVariantMap playback READ playback NOTIFY mediaProgressChanged)
    Q_PROPERTY(bool clipboardHistory READ clipboardHistory NOTIFY configChanged)
    Q_PROPERTY(bool clipboardPersist READ clipboardPersist NOTIFY configChanged)
    Q_PROPERTY(QVariantMap progressTask READ progressTask NOTIFY progressChanged)
    Q_PROPERTY(QString progressEdgeEffect READ progressEdgeEffect NOTIFY configChanged)
    Q_PROPERTY(QString progressEffect READ progressEffect NOTIFY configChanged)
    Q_PROPERTY(QString progressColor READ progressColor NOTIFY configChanged)
    Q_PROPERTY(QString primaryTaskKind READ primaryTaskKind NOTIFY mediaChanged)
    Q_PROPERTY(QVariantList secondaryTasks READ secondaryTasks NOTIFY mediaChanged)
    Q_PROPERTY(bool expandedShowClock READ expandedShowClock NOTIFY mediaChanged)
    Q_PROPERTY(QVariantList expandedBackTasks READ expandedBackTasks NOTIFY mediaChanged)
    Q_PROPERTY(QString todayDateStr READ todayDateStr NOTIFY systemChanged)
    Q_PROPERTY(QString secondaryIconUrl READ secondaryIconUrl NOTIFY mediaChanged)
    Q_PROPERTY(bool secondaryIsClock READ secondaryIsClock NOTIFY mediaChanged)

    // System Hardware Controls & Stats
    Q_PROPERTY(int volPct READ volPct NOTIFY systemChanged)
    Q_PROPERTY(bool volMuted READ volMuted NOTIFY systemChanged)
    Q_PROPERTY(int briPct READ briPct NOTIFY systemChanged)
    Q_PROPERTY(bool wifiOn READ wifiOn NOTIFY systemChanged)
    Q_PROPERTY(QString wifiSsid READ wifiSsid NOTIFY systemChanged)
    Q_PROPERTY(int wifiSignalPct READ wifiSignalPct NOTIFY systemChanged)
    Q_PROPERTY(bool btOn READ btOn NOTIFY systemChanged)
    Q_PROPERTY(int btConnectedCount READ btConnectedCount NOTIFY systemChanged)
    Q_PROPERTY(QString btConnectedName READ btConnectedName NOTIFY systemChanged)
    Q_PROPERTY(int btBatteryPct READ btBatteryPct NOTIFY systemChanged)
    Q_PROPERTY(bool darkTheme READ darkTheme NOTIFY systemChanged)
    Q_PROPERTY(bool hotspotOn READ hotspotOn NOTIFY systemChanged)
    Q_PROPERTY(QString hotspotSsid READ hotspotSsid NOTIFY systemChanged)
    Q_PROPERTY(QString hotspotError READ hotspotError NOTIFY systemChanged)
    Q_PROPERTY(bool hotspotBusy READ hotspotBusy NOTIFY systemChanged)
    Q_PROPERTY(bool nightLightOn READ nightLightOn NOTIFY systemChanged)
    Q_PROPERTY(bool caffeineOn READ caffeineOn NOTIFY systemChanged)
    Q_PROPERTY(int caffeineRemainingMin READ caffeineRemainingMin NOTIFY systemChanged)
    Q_PROPERTY(QString powerProfile READ powerProfile NOTIFY systemChanged)
    Q_PROPERTY(bool airplaneOn READ airplaneOn NOTIFY systemChanged)
    Q_PROPERTY(bool dndOn READ dndOn NOTIFY systemChanged)
    Q_PROPERTY(int dndRemainingMin READ dndRemainingMin NOTIFY systemChanged)
    Q_PROPERTY(int batPct READ batPct NOTIFY systemChanged)
    Q_PROPERTY(bool batCharging READ batCharging NOTIFY systemChanged)
    Q_PROPERTY(int cpuPct READ cpuPct NOTIFY systemChanged)
    Q_PROPERTY(int ramPct READ ramPct NOTIFY systemChanged)
    Q_PROPERTY(bool canAdjustBrightness READ canAdjustBrightness NOTIFY ccLayoutChanged)
    Q_PROPERTY(bool showBattery READ showBattery NOTIFY configChanged)
    Q_PROPERTY(bool hasSystemStats READ hasSystemStats NOTIFY configChanged)
    Q_PROPERTY(QString headerStatusText READ headerStatusText NOTIFY systemChanged)
    Q_PROPERTY(QString compactStatusText READ compactStatusText NOTIFY systemChanged)

    // Lists, Calendar, Notifications, & Layout Customization
    Q_PROPERTY(QVariantList shortcuts READ shortcuts NOTIFY shortcutsChanged)
    Q_PROPERTY(QVariantList taskList READ taskList NOTIFY taskListChanged)
    Q_PROPERTY(QString taskSort READ taskSort NOTIFY taskListChanged)
    Q_PROPERTY(QString gpuText READ gpuText NOTIFY taskListChanged)
    Q_PROPERTY(QString netTotalText READ netTotalText NOTIFY taskListChanged)
    Q_PROPERTY(QVariantList powerButtons READ powerButtons NOTIFY configChanged)
    Q_PROPERTY(bool powerCompact READ powerCompact NOTIFY configChanged)
    Q_PROPERTY(QVariantList notifHistory READ notifHistory NOTIFY notifHistoryChanged)
    Q_PROPERTY(QVariantList mutedNotifApps READ mutedNotifApps NOTIFY notifHistoryChanged)
    Q_PROPERTY(QString calMonthTitle READ calMonthTitle NOTIFY calendarChanged)
    Q_PROPERTY(QVariantList calWeekdayHeaders READ calWeekdayHeaders NOTIFY configChanged)
    Q_PROPERTY(QVariantList calDays READ calDays NOTIFY calendarChanged)
    Q_PROPERTY(QString calSelectedDateText READ calSelectedDateText NOTIFY calendarChanged)
    Q_PROPERTY(QVariantMap calFile READ calFile NOTIFY calendarChanged)
    Q_PROPERTY(QString calQuery READ calQuery NOTIFY calendarChanged)
    Q_PROPERTY(QVariantList calSelectedEvents READ calSelectedEvents NOTIFY calendarChanged)

    Q_PROPERTY(QVariantList ccTabOrder READ ccTabOrder NOTIFY ccLayoutChanged)
    Q_PROPERTY(QVariantList ccControlsTiles READ ccControlsTiles NOTIFY ccLayoutChanged)
    Q_PROPERTY(QVariantList ccAppsTiles READ ccAppsTiles NOTIFY ccLayoutChanged)
    Q_PROPERTY(QString ccControlsTileStyle READ ccControlsTileStyle NOTIFY ccLayoutChanged)
    Q_PROPERTY(QString ccAppsTileStyle READ ccAppsTileStyle NOTIFY ccLayoutChanged)
    Q_PROPERTY(QVariantList ccControlsSections READ ccControlsSections NOTIFY ccLayoutChanged)
    Q_PROPERTY(QVariantList ccAppsSections READ ccAppsSections NOTIFY ccLayoutChanged)
    Q_PROPERTY(QString ccShortcutSize READ ccShortcutSize NOTIFY ccLayoutChanged)
    Q_PROPERTY(QString defaultCcTab READ defaultCcTab NOTIFY configChanged)
    Q_PROPERTY(bool showShortcutLabels READ showShortcutLabels NOTIFY configChanged)
    Q_PROPERTY(bool showCcTileLabels READ showCcTileLabels NOTIFY configChanged)
    Q_PROPERTY(bool ccIconNavigation READ ccIconNavigation NOTIFY configChanged)
    Q_PROPERTY(QString ccBtnAnim READ ccBtnAnim NOTIFY configChanged)
    Q_PROPERTY(int ccBtnAnimSpeedMs READ ccBtnAnimSpeedMs NOTIFY configChanged)
    Q_PROPERTY(QVariantList monitorProfiles READ monitorProfiles NOTIFY displayListChanged)
    Q_PROPERTY(QVariantList displayOutputs READ displayOutputs NOTIFY displayListChanged)
    Q_PROPERTY(bool displayScanning READ displayScanning NOTIFY displayListChanged)
    Q_PROPERTY(bool displayChangeFailed READ displayChangeFailed NOTIFY displayListChanged)
    Q_PROPERTY(int displayConfirmSec READ displayConfirmSec NOTIFY displayListChanged)
    Q_PROPERTY(bool clock24h READ clock24h NOTIFY configChanged)
    Q_PROPERTY(QString clockFontUrl READ clockFontUrl NOTIFY configChanged)
    Q_PROPERTY(QString clockFontFamily READ clockFontFamily NOTIFY configChanged)
    Q_PROPERTY(QVariantMap tr READ tr NOTIFY configChanged)

    // Appearance & Sizing
    Q_PROPERTY(int marginTop READ marginTop NOTIFY configChanged)
    Q_PROPERTY(int idleWidth READ idleWidth NOTIFY configChanged)
    Q_PROPERTY(int idleHeight READ idleHeight NOTIFY configChanged)
    Q_PROPERTY(double scaleFactor READ scaleFactor NOTIFY configChanged)
    Q_PROPERTY(int animDuration READ animDuration NOTIFY configChanged)
    Q_PROPERTY(QString mediaEffect READ mediaEffect NOTIFY configChanged)
    Q_PROPERTY(bool hoverExpand READ hoverExpand NOTIFY configChanged)
    Q_PROPERTY(QString mediaCcClickMode READ mediaCcClickMode NOTIFY configChanged)
    Q_PROPERTY(QString bgColor READ bgColor NOTIFY configChanged)
    Q_PROPERTY(double bgOpacity READ bgOpacity NOTIFY configChanged)
    Q_PROPERTY(QString accentColor READ accentColor NOTIFY configChanged)
    Q_PROPERTY(QString textColor READ textColor NOTIFY configChanged)
    Q_PROPERTY(bool rtl READ rtl NOTIFY configChanged)
    Q_PROPERTY(int visualizerBars READ visualizerBars NOTIFY configChanged)
    Q_PROPERTY(bool hoverTypeSearch READ hoverTypeSearch NOTIFY configChanged)
    Q_PROPERTY(QString localeCode READ localeCode NOTIFY configChanged)
    Q_PROPERTY(QString islandStyle READ islandStyle NOTIFY configChanged)
    Q_PROPERTY(QVariantMap spectrumOptions READ spectrumOptions NOTIFY configChanged)
    Q_PROPERTY(QString monitorFollow READ monitorFollow NOTIFY configChanged)
    Q_PROPERTY(int fontSize READ fontSize NOTIFY configChanged)
    Q_PROPERTY(bool liquidGlass READ liquidGlass NOTIFY configChanged)
    Q_PROPERTY(bool autoTheme READ autoTheme NOTIFY configChanged)
    Q_PROPERTY(bool autoLight READ autoLight NOTIFY configChanged)
    Q_PROPERTY(bool gameMode READ gameMode NOTIFY configChanged)
    Q_PROPERTY(bool reduceMotion READ reduceMotion NOTIFY configChanged)
    Q_PROPERTY(double screenRefreshRate READ screenRefreshRate NOTIFY screenRefreshRateChanged)
    Q_PROPERTY(int frameIntervalMs READ frameIntervalMs NOTIFY screenRefreshRateChanged)
    Q_PROPERTY(int screenGeomX READ screenGeomX NOTIFY screenRefreshRateChanged)
    Q_PROPERTY(int screenGeomY READ screenGeomY NOTIFY screenRefreshRateChanged)
    Q_PROPERTY(int screenGeomW READ screenGeomW NOTIFY screenRefreshRateChanged)
    Q_PROPERTY(int screenTopInset READ screenTopInset NOTIFY screenRefreshRateChanged)

public:
    explicit DynaisQtBridge(void *rustCtx, bool useLayerShell = true, QObject *parent = nullptr);
    void startMediaWatch();
    void attachWindow(QQuickWindow *win);
    QQuickWindow *window() const { return m_window; }
    void applyPatch(uint32_t sigMask, int taskSwitchDir, const QByteArray &jsonBytes);
    void armTimer(int timerId, int intervalMs, bool singleShot);
    void stopTimer(int timerId);

    // Property getters
    QString strProp(const QString &k, const QString &def = QString()) const {
        auto it = m_props.constFind(k);
        return it != m_props.constEnd() ? it->toString() : def;
    }
    bool boolProp(const QString &k, bool def = false) const {
        auto it = m_props.constFind(k);
        return it != m_props.constEnd() ? it->toBool() : def;
    }
    int intProp(const QString &k, int def = 0) const {
        auto it = m_props.constFind(k);
        return it != m_props.constEnd() ? it->toInt() : def;
    }
    double dblProp(const QString &k, double def = 0.0) const {
        auto it = m_props.constFind(k);
        return it != m_props.constEnd() ? it->toDouble() : def;
    }
    QVariantList listProp(const QString &k) const {
        auto it = m_props.constFind(k);
        return it != m_props.constEnd() ? it->toList() : QVariantList();
    }
    QVariantMap mapProp(const QString &k) const {
        auto it = m_props.constFind(k);
        return it != m_props.constEnd() ? it->toMap() : QVariantMap();
    }

    QString mode() const { return strProp(QStringLiteral("mode"), QStringLiteral("idle")); }
    QString ccSubMenu() const { return strProp(QStringLiteral("ccSubMenu")); }
    QString wifiError() const { return strProp(QStringLiteral("wifiError")); }
    bool wifiConnecting() const { return boolProp(QStringLiteral("wifiConnecting")); }
    bool wifiPresent() const { return boolProp(QStringLiteral("wifiPresent")); }
    bool wiredAvailable() const { return boolProp(QStringLiteral("wiredAvailable")); }
    bool wiredBusy() const { return boolProp(QStringLiteral("wiredBusy")); }
    bool hasWidgets() const { return boolProp(QStringLiteral("hasWidgets")); }
    bool wiredConnected() const { return boolProp(QStringLiteral("wiredConnected")); }
    bool btPresent() const { return boolProp(QStringLiteral("btPresent")); }
    QVariantList ccHiddenTiles() const { return listProp(QStringLiteral("ccHiddenTiles")); }
    QString wifiPasswordSsid() const { return strProp(QStringLiteral("wifiPasswordSsid")); }
    QVariantList wifiNetworks() const { return listProp(QStringLiteral("wifiNetworks")); }
    QVariantList btDevices() const { return listProp(QStringLiteral("btDevices")); }
    bool btHideUnnamed() const { return boolProp(QStringLiteral("btHideUnnamed")); }
    bool wifiScanning() const { return boolProp(QStringLiteral("wifiScanning")); }
    bool btScanning() const { return boolProp(QStringLiteral("btScanning")); }

    bool fullscreenActive() const { return boolProp(QStringLiteral("fullscreenActive")); }
    bool fullscreenHidden() const { return boolProp(QStringLiteral("fullscreenHidden")); }
    bool cursorPeek() const { return boolProp(QStringLiteral("cursorPeek")); }
    bool gameCursorBlocked() const { return boolProp(QStringLiteral("gameCursorBlocked")); }
    bool gamePointerGrabbed() const { return boolProp(QStringLiteral("gamePointerGrabbed")); }
    QUrl gamescopeCursorImage() const { return m_gamescopeCursorImage; }
    QPointF gamescopeCursorPosition() const;
    bool gamescopeCursorVisible() const;
    bool desktopFocused() const { return boolProp(QStringLiteral("desktopFocused")); }
    bool desktopTypeSearch() const { return boolProp(QStringLiteral("desktopTypeSearch"), true); }
    bool searchFocusAllowed() const { return boolProp(QStringLiteral("searchFocusAllowed")); }
    bool searchForced() const { return boolProp(QStringLiteral("searchForced")); }
    double fsCursorX() const { return dblProp(QStringLiteral("fsCursorX")); }
    double fsCursorY() const { return dblProp(QStringLiteral("fsCursorY")); }
    bool fsCursorVisible() const { return boolProp(QStringLiteral("fsCursorVisible")); }

    QString searchQuery() const { return strProp(QStringLiteral("searchQuery")); }
    QVariantList searchResults() const { return listProp(QStringLiteral("searchResults")); }
    int searchWidth() const { return intProp(QStringLiteral("searchWidth"), 260); }
    QString sliderIcon() const { return strProp(QStringLiteral("sliderIcon"), QStringLiteral("volume")); }
    int sliderPct() const { return intProp(QStringLiteral("sliderPct"), 75); }
    QString sliderText() const { return strProp(QStringLiteral("sliderText"), QStringLiteral("75%")); }
    bool osdPopupActive() const { return boolProp(QStringLiteral("osdPopupActive")); }
    QString dndGlowEffect() const { return strProp(QStringLiteral("dndGlowEffect"), QStringLiteral("breathe_inner")); }
    QString osdStyle() const { return strProp(QStringLiteral("osdStyle"), QStringLiteral("classic")); }
    int dndGlowThickness() const { return intProp(QStringLiteral("dndGlowThickness"), 3); }
    int dndGlowSpeedMs() const { return intProp(QStringLiteral("dndGlowSpeedMs"), 2100); }
    QString dndGlowColor1() const { return strProp(QStringLiteral("dndGlowColor1"), QStringLiteral("#89b4fa")); }
    QString dndGlowColor2() const { return strProp(QStringLiteral("dndGlowColor2"), QStringLiteral("#cba6f7")); }
    QVariantList audioOutputs() const { return listProp(QStringLiteral("audioOutputs")); }
    QVariantList audioInputs() const { return listProp(QStringLiteral("audioInputs")); }
    int micPct() const { return intProp(QStringLiteral("micPct"), 75); }
    bool micMuted() const { return boolProp(QStringLiteral("micMuted")); }
    bool audioScanning() const { return boolProp(QStringLiteral("audioScanning")); }
    QString notifTitle() const { return strProp(QStringLiteral("notifTitle")); }
    QString notifBody() const { return strProp(QStringLiteral("notifBody")); }
    QString notifIconUrl() const { return strProp(QStringLiteral("notifIconUrl")); }
    int notifDbusId() const { return intProp(QStringLiteral("notifDbusId")); }
    QVariantList notifActions() const { return listProp(QStringLiteral("notifActions")); }
    QString sudoPromptTitle() const { return strProp(QStringLiteral("sudoPromptTitle")); }
    QString sudoPromptSubtitle() const { return strProp(QStringLiteral("sudoPromptSubtitle")); }
    QString sudoPromptError() const { return strProp(QStringLiteral("sudoPromptError")); }
    bool sudoPromptBusy() const { return boolProp(QStringLiteral("sudoPromptBusy")); }
    bool notifClickActivate() const { return boolProp(QStringLiteral("notifClickActivate"), true); }

    bool hasMedia() const { return boolProp(QStringLiteral("hasMedia")); }
    bool isPlaying() const { return boolProp(QStringLiteral("isPlaying")); }
    QString trackTitle() const { return strProp(QStringLiteral("trackTitle")); }
    QString trackArtist() const { return strProp(QStringLiteral("trackArtist")); }
    QString trackArt() const { return strProp(QStringLiteral("trackArt")); }
    QString playerIconUrl() const { return strProp(QStringLiteral("playerIconUrl")); }
    QString coverColor1() const { return strProp(QStringLiteral("coverColor1"), QStringLiteral("#89b4fa")); }
    QString coverColor2() const { return strProp(QStringLiteral("coverColor2"), QStringLiteral("#cba6f7")); }
    int trackPosSec() const { return intProp(QStringLiteral("trackPosSec")); }
    int trackLenSec() const { return intProp(QStringLiteral("trackLenSec")); }
    QString trackPosText() const { return strProp(QStringLiteral("trackPosText"), QStringLiteral("00:00")); }
    QString trackLenText() const { return strProp(QStringLiteral("trackLenText"), QStringLiteral("00:00")); }
    double trackProgressRatio() const { return dblProp(QStringLiteral("trackProgressRatio")); }

    QVariantMap pulseCapture() const { return mapProp(QStringLiteral("pulseCapture")); }
    void captureAction(const QString &action, const QString &token) { callRust("captureAction", {action, token}); }
    QVariantMap quickNotes() const {return mapProp(QStringLiteral("quickNotes"));}
    QVariantMap desktopTools() const {return mapProp(QStringLiteral("desktopTools"));}
    QVariantList playerChoices() const {return listProp(QStringLiteral("playerChoices"));}
    Q_INVOKABLE void toolAction(const QString &op,const QString &value) {callRust("toolAction",{op,value});}
    QVariantMap timing() const { return mapProp(QStringLiteral("timing")); }
    bool timerCs() const { return boolProp(QStringLiteral("timerCs")); }
    bool timerSound() const { return boolProp(QStringLiteral("timerSound")); }
    bool syncedLyrics() const { return boolProp(QStringLiteral("syncedLyrics")); }
    QVariantMap playback() const { return mapProp(QStringLiteral("playback")); }
    bool clipboardHistory() const { return boolProp(QStringLiteral("clipboardHistory")); }
    bool clipboardPersist() const { return boolProp(QStringLiteral("clipboardPersist")); }
    Q_INVOKABLE void timerAudio(const QUrl &url) {
        if (url.isEmpty()) callRust("timerAudio", {QStringLiteral("")});
        else if (url.isLocalFile() && url.host().isEmpty() && !url.toLocalFile().isEmpty())
            callRust("timerAudio", {url.toLocalFile()});
    }
    Q_INVOKABLE void timerAction(const QString &action, int value) { callRust("timerAction", {action, value}); }
    QVariantMap progressTask() const { return mapProp(QStringLiteral("progressTask")); }
    QString progressEdgeEffect() const { return strProp(QStringLiteral("progressEdgeEffect"), QStringLiteral("none")); }
    QString progressEffect() const { return strProp(QStringLiteral("progressEffect"), QStringLiteral("gradient")); }
    QString progressColor() const { return strProp(QStringLiteral("progressColor")); }
    QString primaryTaskKind() const { return strProp(QStringLiteral("primaryTaskKind"), QStringLiteral("clock")); }
    QVariantList secondaryTasks() const { return listProp(QStringLiteral("secondaryTasks")); }
    bool expandedShowClock() const { return boolProp(QStringLiteral("expandedShowClock")); }
    QVariantList expandedBackTasks() const { return listProp(QStringLiteral("expandedBackTasks")); }
    QString todayDateStr() const { return strProp(QStringLiteral("todayDateStr")); }
    QString secondaryIconUrl() const { return strProp(QStringLiteral("secondaryIconUrl")); }
    bool secondaryIsClock() const { return boolProp(QStringLiteral("secondaryIsClock")); }

    int volPct() const { return intProp(QStringLiteral("volPct"), 75); }
    bool volMuted() const { return boolProp(QStringLiteral("volMuted")); }
    int briPct() const { return intProp(QStringLiteral("briPct"), 75); }
    bool wifiOn() const { return boolProp(QStringLiteral("wifiOn"), true); }
    QString wifiSsid() const { return strProp(QStringLiteral("wifiSsid")); }
    int wifiSignalPct() const { return intProp(QStringLiteral("wifiSignalPct")); }
    bool btOn() const { return boolProp(QStringLiteral("btOn"), true); }
    int btConnectedCount() const { return intProp(QStringLiteral("btConnectedCount")); }
    QString btConnectedName() const { return strProp(QStringLiteral("btConnectedName")); }
    int btBatteryPct() const { return intProp(QStringLiteral("btBatteryPct"), -1); }
    bool darkTheme() const { return boolProp(QStringLiteral("darkTheme"), true); }
    bool hotspotOn() const { return boolProp(QStringLiteral("hotspotOn")); }
    QString hotspotSsid() const { return strProp(QStringLiteral("hotspotSsid"), QStringLiteral("DynaIS-Hotspot")); }
    QString hotspotError() const { return strProp(QStringLiteral("hotspotError")); }
    bool hotspotBusy() const { return boolProp(QStringLiteral("hotspotBusy")); }
    bool nightLightOn() const { return boolProp(QStringLiteral("nightLightOn")); }
    bool caffeineOn() const { return boolProp(QStringLiteral("caffeineOn")); }
    int caffeineRemainingMin() const { return intProp(QStringLiteral("caffeineRemainingMin"), 0); }
    QString powerProfile() const { return strProp(QStringLiteral("powerProfile"), QStringLiteral("balanced")); }
    bool airplaneOn() const { return boolProp(QStringLiteral("airplaneOn")); }
    bool dndOn() const { return boolProp(QStringLiteral("dndOn")); }
    int dndRemainingMin() const { return intProp(QStringLiteral("dndRemainingMin"), 0); }
    int batPct() const { return intProp(QStringLiteral("batPct"), 100); }
    bool batCharging() const { return boolProp(QStringLiteral("batCharging")); }
    int cpuPct() const { return intProp(QStringLiteral("cpuPct")); }
    int ramPct() const { return intProp(QStringLiteral("ramPct")); }
    bool canAdjustBrightness() const { return boolProp(QStringLiteral("canAdjustBrightness"), false); }
    bool showBattery() const { return boolProp(QStringLiteral("showBattery"), true); }
    bool hasSystemStats() const { return boolProp(QStringLiteral("hasSystemStats"), true); }
    QString headerStatusText() const { return strProp(QStringLiteral("headerStatusText"), QStringLiteral("DynaIS")); }
    QString compactStatusText() const { return strProp(QStringLiteral("compactStatusText"), QStringLiteral("DynaIS")); }

    QVariantList shortcuts() const { return listProp(QStringLiteral("shortcuts")); }
    QVariantList taskList() const { return listProp(QStringLiteral("taskList")); }
    QString taskSort() const { return strProp(QStringLiteral("taskSort"), QStringLiteral("cpu")); }
    QString gpuText() const {return strProp(QStringLiteral("gpuText"));}
    QString netTotalText() const { return strProp(QStringLiteral("netTotalText"), QStringLiteral("—")); }
    QVariantList powerButtons() const { return listProp(QStringLiteral("powerButtons")); }
    bool powerCompact() const { return boolProp(QStringLiteral("powerCompact")); }
    QVariantList notifHistory() const { return listProp(QStringLiteral("notifHistory")); }
    QVariantList mutedNotifApps() const { return listProp(QStringLiteral("mutedNotifApps")); }
    QString calMonthTitle() const { return strProp(QStringLiteral("calMonthTitle")); }
    QVariantList calWeekdayHeaders() const { return listProp(QStringLiteral("calWeekdayHeaders")); }
    QVariantList calDays() const { return listProp(QStringLiteral("calDays")); }
    QString calSelectedDateText() const { return strProp(QStringLiteral("calSelectedDateText")); }
    QVariantMap calFile() const { return mapProp(QStringLiteral("calFile")); }
    QString calQuery() const { return strProp(QStringLiteral("calQuery")); }
    QVariantList calSelectedEvents() const { return listProp(QStringLiteral("calSelectedEvents")); }

    QVariantList ccTabOrder() const { return listProp(QStringLiteral("ccTabOrder")); }
    QVariantList ccControlsTiles() const { return listProp(QStringLiteral("ccControlsTiles")); }
    QVariantList ccAppsTiles() const { return listProp(QStringLiteral("ccAppsTiles")); }
    QString ccControlsTileStyle() const { return strProp(QStringLiteral("ccControlsTileStyle"), QStringLiteral("normal")); }
    QString ccAppsTileStyle() const { return strProp(QStringLiteral("ccAppsTileStyle"), QStringLiteral("normal")); }
    QVariantList ccControlsSections() const { return listProp(QStringLiteral("ccControlsSections")); }
    QVariantList ccAppsSections() const { return listProp(QStringLiteral("ccAppsSections")); }
    QString ccShortcutSize() const { return strProp(QStringLiteral("ccShortcutSize"), QStringLiteral("normal")); }
    QString defaultCcTab() const { return strProp(QStringLiteral("defaultCcTab"), QStringLiteral("controls")); }
    bool showShortcutLabels() const { return boolProp(QStringLiteral("showShortcutLabels"), true); }
    bool showCcTileLabels() const { return boolProp(QStringLiteral("showCcTileLabels"), true); }
    bool ccIconNavigation() const { return boolProp(QStringLiteral("ccIconNavigation"), false); }
    QString ccBtnAnim() const { return strProp(QStringLiteral("ccBtnAnim"), QStringLiteral("bounce")); }
    int ccBtnAnimSpeedMs() const { return intProp(QStringLiteral("ccBtnAnimSpeedMs"), 240); }
    QVariantList monitorProfiles() const {return listProp(QStringLiteral("monitorProfiles"));}
    QVariantList displayOutputs() const { return listProp(QStringLiteral("displayOutputs")); }
    bool displayScanning() const { return boolProp(QStringLiteral("displayScanning")); }
    bool displayChangeFailed() const { return boolProp(QStringLiteral("displayChangeFailed")); }
    int displayConfirmSec() const { return intProp(QStringLiteral("displayConfirmSec"), 0); }
    bool clock24h() const { return boolProp(QStringLiteral("clock24h"), true); }
    QString clockFontUrl() const { return strProp(QStringLiteral("clockFontUrl")); }
    QString clockFontFamily() const { return strProp(QStringLiteral("clockFontFamily")); }
    QVariantMap tr() const { return mapProp(QStringLiteral("tr")); }

    int marginTop() const { return intProp(QStringLiteral("marginTop"), 6); }
    int idleWidth() const { return intProp(QStringLiteral("idleWidth"), 92); }
    int idleHeight() const { return intProp(QStringLiteral("idleHeight"), 24); }
    double scaleFactor() const { return dblProp(QStringLiteral("scaleFactor"), 1.0); }
    int animDuration() const { return intProp(QStringLiteral("animDuration"), 220); }
    QString mediaEffect() const { return strProp(QStringLiteral("mediaEffect"), QStringLiteral("aurora")); }
    bool hoverExpand() const { return boolProp(QStringLiteral("hoverExpand"), true); }
    QString mediaCcClickMode() const { return strProp(QStringLiteral("mediaCcClickMode"), QStringLiteral("double")); }
    QString bgColor() const { if (autoTheme()) return autoLight()?QStringLiteral("#f1f5fc"):QStringLiteral("#10141e"); return strProp(QStringLiteral("bgColor"), QStringLiteral("#0d0e13")); }
    double bgOpacity() const { return dblProp(QStringLiteral("bgOpacity"), 0.95); }
    QString accentColor() const { if (autoTheme()) return autoLight()?QStringLiteral("#1155a9"):QStringLiteral("#88bfff"); return strProp(QStringLiteral("accentColor"), QStringLiteral("#89b4fa")); }
    QString textColor() const { if (autoTheme()) return autoLight()?QStringLiteral("#132036"):QStringLiteral("#f6f9ff"); return strProp(QStringLiteral("textColor"), QStringLiteral("#f8fafc")); }
    bool rtl() const { return boolProp(QStringLiteral("rtl")); }
    int visualizerBars() const { return intProp(QStringLiteral("visualizerBars"), 14); }
    bool hoverTypeSearch() const { return boolProp(QStringLiteral("hoverTypeSearch"), true); }
    QString localeCode() const { return strProp(QStringLiteral("localeCode"), QStringLiteral("en")); }
    QString islandStyle() const { return strProp(QStringLiteral("islandStyle"), QStringLiteral("classic")); }
    QVariantMap spectrumOptions() const { return mapProp(QStringLiteral("spectrumOptions")); }
    QString monitorFollow() const { return strProp(QStringLiteral("monitorFollow"),QStringLiteral("focused")); }
    int fontSize() const { return intProp(QStringLiteral("fontSize"), 11); }
    bool liquidGlass() const { return boolProp(QStringLiteral("liquidGlass")); }
    bool autoTheme() const {return boolProp(QStringLiteral("autoTheme"));}
    bool autoLight() const;
    bool gameMode() const {return boolProp(QStringLiteral("gameMode"));}
    bool reduceMotion() const { return boolProp(QStringLiteral("reduceMotion")); }
    double screenRefreshRate() const { return m_refreshRate; }
    int frameIntervalMs() const {
        double hz = m_refreshRate > 1.0 ? m_refreshRate : 60.0;
        int ms = static_cast<int>(1000.0 / hz + 0.5);
        return ms < 4 ? 4 : (ms > 33 ? 33 : ms);
    }
    int screenGeomX() const { return m_screenGeomX; }
    int screenGeomY() const { return m_screenGeomY; }
    int screenGeomW() const { return m_screenGeomW; }
    int screenTopInset() const { return m_screenTopInset; }

    // Invokable Slots (100% parity with QML Bridge.* calls)
    Q_INVOKABLE void trimClosedCenter();
    Q_INVOKABLE void setGlassBlur(const QRectF &bounds, qreal radius);
    Q_INVOKABLE void setInputRegion(int x, int y, int w, int h);
    Q_INVOKABLE void setFullscreen(bool isFs);
    Q_INVOKABLE void setFullscreenInfo(bool isFs, const QString &winClass);
    void setFocusedOutput(const QString &name, int x, int y, bool nativePixels = false);
    void setKWinFullscreenInfo(bool isFs, const QString &winClass, const QString &window, int pid, bool inZone);
    void setGnomeFullscreenInfo(bool isFs, const QString &winClass, const QString &window, int pid, bool inZone);
    void setGnomeBridgeDisabled();
    void onGnomeBrightnessChanged(int pct);
    Q_INVOKABLE void setCursorPeek(bool peek);
    Q_INVOKABLE void setDesktopFocused(bool focused);
    Q_INVOKABLE void requestWindowActivate();
    void onDesktopSearchTyped(const QString &term);
    Q_INVOKABLE void setSearchQuery(const QString &q);
    Q_INVOKABLE void clearSearch();
    Q_INVOKABLE void executeSearchResult(const QString &cmd);
    Q_INVOKABLE void swapActiveTask();
    Q_INVOKABLE void cycleTask(int delta);
    Q_INVOKABLE void selectTask(const QString &key);
    Q_INVOKABLE void progressAction(const QString &key, uint ticket, const QString &action);
    void copyShelfFile(const QString &source, const QString &target, const QString &sourceId, const QString &targetId);
    Q_INVOKABLE void setHovered(bool hovered);
    Q_INVOKABLE void openMediaExpanded();
    Q_INVOKABLE void onPillClicked();
    Q_INVOKABLE void closeControlCenter();
    Q_INVOKABLE void dismissNotification();
    Q_INVOKABLE void setAppNotifRule(const QString &appKey, const QString &appLabel, const QString &iconUrl, const QString &mode);
    Q_INVOKABLE void invokeCurrentNotificationAction(const QString &actionKey);
    Q_INVOKABLE void activateCurrentNotification();
    Q_INVOKABLE void replyHistory(int id,const QString &text);
    Q_INVOKABLE QString notificationLink(const QString &body) const;
    Q_INVOKABLE void openNotificationLink(const QString &body);
    Q_INVOKABLE void invokeHistoryNotificationAction(int histId, const QString &actionKey);
    Q_INVOKABLE void activateHistoryNotification(int histId);
    Q_INVOKABLE void removeNotification(int notifId);
    Q_INVOKABLE void clearNotifications();
    Q_INVOKABLE void submitSudoPassword(const QString &password);
    Q_INVOKABLE void cancelSudoPrompt();

    Q_INVOKABLE void calChangeMonth(int delta);
    Q_INVOKABLE void calSelectDate(const QString &dateStr);
    Q_INVOKABLE void calTransfer(const QUrl &url, bool write) {
        if (url.isLocalFile() && url.host().isEmpty() && !url.toLocalFile().isEmpty())
            callRust("calTransfer", {url.toLocalFile(),write});
    }
    Q_INVOKABLE void calFinish(bool accept) { callRust("calFinish",{accept}); }
    Q_INVOKABLE void calPlan(const QString &time, const QString &title, int lead, const QString &repeat) {
        callRust("calPlan", {time, title, lead, repeat});
    }
    Q_INVOKABLE void calSearch(const QString &query) { callRust("calSearch", {query}); }
    Q_INVOKABLE void calExclude(int id) { callRust("calExclude", {id}); }
    Q_INVOKABLE void calAddEvent(const QString &timeStr, const QString &title, int remindBeforeMin = -1);
    Q_INVOKABLE void calToggleEventDone(int eventId);
    Q_INVOKABLE void calRemoveEvent(int eventId);
    Q_INVOKABLE void setCalInputActive(bool active);

    Q_INVOKABLE void setCcEditActive(bool active);
    Q_INVOKABLE void beginCcEdit();
    Q_INVOKABLE void saveCcEdit();
    Q_INVOKABLE void cancelCcEdit();
    Q_INVOKABLE void moveCcTab(int idx, int delta);
    Q_INVOKABLE void setCcTileStyle(const QString &page, const QString &style);
    Q_INVOKABLE void setCcShortcutSize(const QString &size);
    Q_INVOKABLE void toggleShortcutLabels();
    Q_INVOKABLE void toggleCcTileLabels();
    Q_INVOKABLE void onOutsideWindowClicked();
    Q_INVOKABLE void moveCcTile(const QString &page, int idx, int delta);
    Q_INVOKABLE void moveCcSection(const QString &page, int idx, int delta);
    Q_INVOKABLE void toggleCcSection(const QString &page, const QString &secId);
    Q_INVOKABLE void moveAppShortcut(int idx, int delta);
    Q_INVOKABLE void resetCcLayout();

    Q_INVOKABLE void openSubMenu(const QString &menuName);
    Q_INVOKABLE void closeSubMenu();
    Q_INVOKABLE void toggleBtHideUnnamed();
    Q_INVOKABLE void setWifiPasswordSsid(const QString &ssid);
    Q_INVOKABLE void scanWifi(bool forceRescan = false);
    Q_INVOKABLE void clickWifiNetwork(const QString &ssid, bool connected, bool needsPassword);
    Q_INVOKABLE void connectWifi(const QString &ssid, const QVariantMap &form) { callRust("connectWifi", {ssid, form}); }
    Q_INVOKABLE void toggleShortcutVisibility(int index) { callRust("toggleShortcutVisibility", {index}); }
    Q_INVOKABLE void setWiredConnected(bool connected) { callRust("setWiredConnected", {connected}); }
    Q_INVOKABLE void toggleCcTileVisibility(const QString &id) { callRust("toggleCcTileVisibility", {id}); }
    Q_INVOKABLE void scanBluetooth(bool forceRescan = false);
    Q_INVOKABLE void toggleBtDevice(const QString &mac, bool connected);
    Q_INVOKABLE void refreshAudioDevices();
    Q_INVOKABLE void setDefaultAudioOutput(const QString &name);
    Q_INVOKABLE void setDefaultAudioInput(const QString &name);
    Q_INVOKABLE void setMicVolume(int pct);
    Q_INVOKABLE void toggleMicMute();
    Q_INVOKABLE void refreshDisplays();
    Q_INVOKABLE void setDisplayOption(const QString &output, const QString &option) { callRust("setDisplayOption", {output, option}); }
    Q_INVOKABLE void applyDisplayConfig(const QString &backend, const QString &outputName, const QString &resWh, double hz, const QString &modeId, const QString &rotation);
    Q_INVOKABLE void confirmDisplayChange();
    Q_INVOKABLE void revertDisplayChange();
    Q_INVOKABLE void toggleCaffeine();
    Q_INVOKABLE void setCaffeineTimer(int minutes);
    Q_INVOKABLE void cyclePowerProfile();
    Q_INVOKABLE void setPowerProfile(const QString &profile);
    Q_INVOKABLE void setDndTimer(int minutes);
    Q_INVOKABLE void setDndGlowEffect(const QString &effect);
    Q_INVOKABLE void previewDndGlow();
    Q_INVOKABLE void startHotspotWithConfig(const QString &ssid, const QString &password);
    Q_INVOKABLE void stopHotspot();
    Q_INVOKABLE void setHotspotInputActive(bool active);

    Q_INVOKABLE void openGuiSettings();
    Q_INVOKABLE void launchShortcut(const QString &cmd);
    Q_INVOKABLE void powerAction(const QString &action);
    Q_INVOKABLE void scrollVolume(int delta);
    Q_INVOKABLE void setSystemVolume(int pct);
    Q_INVOKABLE void toggleMute();
    Q_INVOKABLE void setSystemBrightness(int pct);
    Q_INVOKABLE void setOsdSliderValue(int pct);
    Q_INVOKABLE void toggleWifi();
    Q_INVOKABLE void toggleBluetooth();
    Q_INVOKABLE void toggleDarkTheme();
    Q_INVOKABLE void toggleHotspot();
    Q_INVOKABLE void toggleNightLight();
    Q_INVOKABLE void toggleAirplaneMode();
    Q_INVOKABLE void toggleDnd();

    Q_INVOKABLE void setTaskManagerActive(bool active);
    Q_INVOKABLE void taskSearch(const QString &query);
    Q_INVOKABLE void taskLocation(const QString &path);
    Q_INVOKABLE void setTaskSort(const QString &sortKey);
    Q_INVOKABLE void refreshTaskManager();
    Q_INVOKABLE void taskAction(const QString &pidsCsv, const QString &action);
    Q_INVOKABLE void copyText(const QString &txt);

    Q_INVOKABLE void mediaPlayPause();
    Q_INVOKABLE void mediaNext();
    Q_INVOKABLE void mediaPrev();
    Q_INVOKABLE void seekMediaRatio(double ratio);

signals:
    void stateChanged();
    void cardsChanged(bool widgets, const QVariantList &rows);
    void watchEvent(quint64 id, const QString &name, int kind, int code, quint64 elapsed);
    void phoneEvent(const QString &owner, const QString &device, bool call);
    void configChanged();
    void mediaChanged();
    void pulseCaptureChanged();
    void toolsChanged();
    void timingChanged();
    void progressChanged();
    void mediaProgressChanged();
    void systemChanged();
    void shortcutsChanged();
    void wifiListChanged();
    void btListChanged();
    void searchChanged();
    void fsCursorChanged();
    void gamescopeCursorChanged();
    void taskListChanged();
    void notifHistoryChanged();
    void calendarChanged();
    void ccLayoutChanged();
    void taskSwitched(int dir);
    void dndGlowTriggered();
    void audioDevicesChanged();
    void screenRefreshRateChanged();
    void openTabRequested(const QString &tabId);
    void displayListChanged();

private slots:
    void mediaOwnerChanged(const QString &name, const QString &oldOwner, const QString &newOwner);
    void mediaUpdated();
    void updateScreenRefreshRate();
    void refreshMutterRate();
    void scheduleLayerSurfaceRecovery();
    void onKGlobalAccelPressed(const QString &componentUnique, const QString &actionUnique, qlonglong timestamp);
    void onKdeBrightnessChanged(int value);
    void onGnomePowerPropsChanged(const QString &iface, const QVariantMap &changed, const QStringList &invalidated);

private:
    void restartAfterDisplayPreview(double previousHz);
    void callRust(const char *method, const QVariantList &args = QVariantList());
    QScreen *preferredScreen() const;
    QString m_primaryOutput;
    QString m_focusedOutput;
    void syncMediaTimer();
    bool m_mediaWatchStarted = false;
    void syncGamescopeInput();
    void stopGamescopeInput();
    void onGamescopeInputMessage(const QJsonArray &message);
    void releaseGamescopeMouse();

    void *m_rust = nullptr;
    QQuickWindow *m_window = nullptr;
    bool m_useLayerShell = true;
    bool m_hasInitialRefresh = false;
    bool m_reexposePending = false;
    bool m_sawScreenLoss = false;
    bool m_layerRecoverPending = false;
    double m_refreshRate = 60.0;
    double m_mutterPrimaryHz = 0.0;
    quint64 m_mutterRequest = 0;
    QString m_refreshOutput;
    int m_screenGeomX = 0;
    int m_screenGeomY = 0;
    int m_screenGeomW = 1920;
    int m_screenTopInset = 0;
    QRect m_maskedRect;
    QRect m_islandInputRect;
    QProcess *m_gamescopeInput = nullptr;
    QTimer m_gamescopeInputWatchdog;
    QStringList m_gamescopeInputTarget;
    QByteArray m_gamescopeInputRequest;
    Qt::MouseButtons m_gamescopeButtons = Qt::NoButton;
    bool m_gamescopeMouseCaptured = false;
    QUrl m_gamescopeCursorImage;
    QPointF m_gamescopeMousePosition;
    QPointF m_gamescopeCursorHotspot;
    QHash<QString, QVariant> m_props;
    QMap<int, QTimer *> m_timers;
};

class KWinDBusAdapter : public QObject {
    Q_OBJECT
public:
    explicit KWinDBusAdapter(DynaisQtBridge *bridge) : QObject(bridge), m_bridge(bridge) {}
public slots:
    void setFocusedOutput(const QString &name, int x, int y) { m_bridge->setFocusedOutput(name, x, y); }
    void setFullscreen(bool isFs) { m_bridge->setFullscreen(isFs); }
    void setFullscreenInfo(bool isFs, const QString &winClass) { m_bridge->setFullscreenInfo(isFs, winClass); }
    void setKWinFullscreenInfo(bool isFs, const QString &winClass, const QString &window, int pid, bool inZone) {
        m_bridge->setKWinFullscreenInfo(isFs, winClass, window, pid, inZone);
    }
    void setGnomeFullscreenInfo(bool isFs, const QString &winClass, const QString &window, int pid, bool inZone) {
        m_bridge->setGnomeFullscreenInfo(isFs, winClass, window, pid, inZone);
    }
    void setGnomeBridgeDisabled() { m_bridge->setGnomeBridgeDisabled(); }
    void onGnomeBrightnessChanged(int pct) { m_bridge->onGnomeBrightnessChanged(pct); }
    void setCursorPeek(bool peek) { m_bridge->setCursorPeek(peek); }
    void setDesktopFocused(bool focused) { m_bridge->setDesktopFocused(focused); }
    void onDesktopSearchTyped(const QString &term) { m_bridge->onDesktopSearchTyped(term); }
    void onOutsideWindowClicked() { m_bridge->onOutsideWindowClicked(); }
private:
    DynaisQtBridge *m_bridge;
};

class KRunnerFdoAdaptor : public QDBusAbstractAdaptor {
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.freedesktop.Application")
public:
    explicit KRunnerFdoAdaptor(QObject *obj, DynaisQtBridge *bridge)
        : QDBusAbstractAdaptor(obj), m_bridge(bridge) {}
public slots:
    void Activate(const QVariantMap &) {
        m_bridge->onDesktopSearchTyped(QString());
    }
    void ActivateAction(const QString &action_name, const QVariantList &parameter, const QVariantMap &);
    void Open(const QStringList &, const QVariantMap &) {}
private:
    DynaisQtBridge *m_bridge;
};

class KRunnerLegacyAdaptor : public QDBusAbstractAdaptor {
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.kde.krunner.App")
public:
    explicit KRunnerLegacyAdaptor(QObject *obj, DynaisQtBridge *bridge)
        : QDBusAbstractAdaptor(obj), m_bridge(bridge) {}
public slots:
    void display() { m_bridge->onDesktopSearchTyped(QString()); }
    void toggleDisplay() { m_bridge->onDesktopSearchTyped(QString()); }
    void displaySingleRunner(const QString &) { m_bridge->onDesktopSearchTyped(QString()); }
    void displayWithClipboardContents() { m_bridge->onDesktopSearchTyped(QString()); }
    void query(const QString &term) { m_bridge->onDesktopSearchTyped(term); }
    void querySingleRunner(const QString &, const QString &term) { m_bridge->onDesktopSearchTyped(term); }
private:
    DynaisQtBridge *m_bridge;
};
