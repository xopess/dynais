import QtQuick
import QtQuick.Window

Window {
    id: root
    readonly property alias islandPill: pill
    readonly property alias progressBackgroundActive: progressBackdrop.active
    readonly property alias tilePopAnimation: iconPopAnim
    width: Math.max(520, Math.ceil(420 * root.s))
    // Keep space for the editor and leave a fixed header and footer on short screens.
    height: Math.max(540, Math.ceil((root.ccEditMode ? 648 : 480) * root.s))
    visible: true
    color: "transparent"
    LayoutMirroring.enabled: Bridge.rtl
    LayoutMirroring.childrenInherit: true

    // Mouse coordinates and Canvas drawing stay physical under LayoutMirroring.
    function prefixed(symbol, label) {
        return (Bridge.rtl ? "\u2067" : "\u2066") + "\u2066" + symbol + "\u2069  \u2068" + label + "\u2069\u2069"
    }
    function percent(value) { return look.percent(value, Bridge.localeCode) }
    Shortcut {
        sequence: "Escape"
        enabled: root.visible && root.effectsVisible && root.mode === "control_center"
        onActivated: {
            if (root.subMenu !== "") Bridge.closeSubMenu()
            else if (root.ccEditMode) { Bridge.cancelCcEdit(); root.ccEditMode = false }
            else if (root.powerMenuOpen) root.powerMenuOpen = false
            else if (root.isSearching) Bridge.clearSearch()
            else Bridge.closeControlCenter()
        }
    }
    function sliderPercent(ratio) {
        return Math.round(100 * Math.max(0, Math.min(1, Bridge.rtl ? 1 - ratio : ratio)));
    }
    flags: Qt.FramelessWindowHint

    readonly property IslandLook look: IslandLook {
        key: Bridge.islandStyle
        light: Bridge.autoLight
        bgColor: Bridge.bgColor
        accentColor: Bridge.accentColor
        bgOpacity: Bridge.bgOpacity
        glass: Bridge.liquidGlass
        onKeyChanged: {
            // The engine has abandoned the draft on a profile change.
            if (root.ccEditMode) root.ccEditMode = false
            if (root.mode === "control_center") root.ccPage = root.tabIndexOf(Bridge.defaultCcTab)
        }
    }
    readonly property bool iconNav: Bridge.ccIconNavigation
    readonly property color accentCol: Bridge.accentColor
    readonly property color editInk: look.classic ? accentCol : look.legibleAccent(accentCol, Qt.tint(Bridge.bgColor, Qt.rgba(accentCol.r,accentCol.g,accentCol.b,0.2)))
    readonly property bool effectsVisible: !root.fsMasked && !root.gameCursorBlocked && root.mode !== "hidden"
    readonly property bool motionAllowed: visible && effectsVisible && Live.exposed && !Bridge.reduceMotion
    readonly property bool glassActive: Bridge.liquidGlass && visible && effectsVisible && Live.exposed
    readonly property bool showLyrics: Bridge.syncedLyrics && Live.exposed && effectsVisible &&
        mode === "media_expanded" && !Bridge.expandedShowClock && !isSearching &&
        !timerInFront && !progressInFront
    readonly property bool lyricRow: showLyrics && Lyrics.line.length > 0
    onShowLyricsChanged: Lyrics.showStrip(showLyrics)
    Component.onCompleted: { Lyrics.showStrip(showLyrics); Live.showActivities(allowLocalCards) }
    Component.onDestruction: { Lyrics.showStrip(false); Live.showActivities(false) }
    property real s: Bridge.scaleFactor
    Loader {
        active: Studio.preview.toString() !== "" && !Live.locked
        source: active ? "CaptureArea.qml" : ""
    }
    Connections {
        target: Studio
        function onCompleted() {
            if (Live.locked || root.mode === "sudo_prompt") return
            if (Bridge.mode !== "control_center") Bridge.onPillClicked()
            Bridge.openSubMenu(Studio.operation === "picker" ? "picker" : "shot")
        }
    }
    readonly property bool recordingBadge: Studio.recording && !Live.locked && !root.isSearching && ["hidden","idle","media_compact","media_expanded"].includes(Bridge.mode)
    property string mode: Bridge.mode === "hidden" && (root.recordingBadge || root.isSearching || (Live.exposed && (Live.streams.length > 0 || !!Live.device.id || Live.commands.length > 0 || root.hasLocalCards || Links.showing || !!Links.notice || root.shelfRequested || Shelf.names.length > 0))) ? "idle" : Bridge.mode
    readonly property bool allowLocalCards: Live.lockKnown && Live.exposed && !Bridge.dndOn && !root.isSearching
        && !root.fsMasked && Bridge.mode !== "sudo_prompt" && Bridge.mode !== "control_center"
    onAllowLocalCardsChanged: Live.showActivities(allowLocalCards)
    readonly property bool hasLocalCards: Live.activities.length > 0 && !Bridge.dndOn
    property string subMenu: Bridge.ccSubMenu
    readonly property bool hasWidgets: Bridge.hasWidgets
    onHasWidgetsChanged: if (!hasWidgets && subMenu === "widgets") Bridge.closeSubMenu()
    property bool fsHidden: Bridge.fullscreenHidden
    property bool cursorPeek: Bridge.cursorPeek
    readonly property bool gameCursorBlocked: Bridge.gameCursorBlocked
    readonly property bool gamePointerGrabbed: Bridge.gamePointerGrabbed
    onGamePointerGrabbedChanged: updateMask()
    onGameCursorBlockedChanged: {
        if (gameCursorBlocked) {
            fsPeek = false;
            peekHideTimer.stop();
        }
        updateMask();
    }
    property bool fsPeek: false
    onCursorPeekChanged: {
        if (!cursorPeek && fsHidden && mode !== "control_center") {
            fsPeek = false;
        }
        updateMask();
    }
    property bool powerMenuOpen: false
    property bool btSettingsOpen: false
    readonly property var visibleControlsTiles: root.ccEditMode ? Bridge.ccControlsTiles : Bridge.ccControlsTiles.filter(id => Bridge.ccHiddenTiles.indexOf(id) < 0)
    readonly property var visibleAppsTiles: root.ccEditMode ? Bridge.ccAppsTiles : Bridge.ccAppsTiles.filter(id => Bridge.ccHiddenTiles.indexOf(id) < 0)
    readonly property var visibleShortcuts: root.ccEditMode ? Bridge.shortcuts : Bridge.shortcuts.filter(item => !item.hidden)
    property bool ccEditMode: false
    property bool wheelPagingActive: false
    property string calendarTimeDraft: ""
    property string calendarTitleDraft: ""
    property bool animateTabSwitch: false
    function enableTabSwitchAnimation() {
        animateTabSwitch = mode === "control_center";
    }
    property int ccPage: tabIndexOf(Bridge.defaultCcTab)
    property int ctxTaskIdx: -1
    property var ctxTaskData: ({})
    property double lastWheelMs: 0
    property int ctxAppIdx: -1
    property var ctxAppActions: []
    property string ctxAppName: ""
    property string ctxAppIconUrl: ""
    property int ctxSearchIdx: -1
    property var ctxSearchActions: []
    property string ctxSearchName: ""
    property string ctxSearchIconUrl: ""
    property int ctxNotifId: -1
    property string ctxNotifAppKey: ""
    property string ctxNotifAppName: ""
    property string ctxNotifIconUrl: ""
    property bool notifMutedOpen: false
    property string selectedDisplayName: ""
    property real wheelAccum: 0
    property real ccWheelAccum: 0
    property double lastTaskWheelMs: 0
    property int taskSwitchDir: 1
    property real taskSwitchOffset: 0
    property real taskSwitchOpacity: 1.0
    property real taskSwitchScale: 1.0
    property real backStackCascade: 0.0
    property real pillSwitchBounce: 1.0
    property bool isHovered: hoverHandler.hovered || secHoverHandler.hovered || backStackHoverHandler.hovered
    property bool isSearching: Bridge.searchQuery !== "" || Bridge.searchForced
    property int searchSelIdx: 0
    readonly property bool slashSearch: Bridge.searchResults.length > 0 && Bridge.searchResults[0].slash === true
    property bool shelfRequested: false
    function paletteKey(event) {
        if (!slashSearch) return false
        const item = Bridge.searchResults[searchSelIdx] || Bridge.searchResults[0]
        if (event.key === Qt.Key_Tab && item.complete && !item.invalid && !item.ready && item.cmd) {
            Bridge.setSearchQuery(item.complete)
        } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            if (!event.isAutoRepeat && item.cmd) Bridge.executeSearchResult(item.cmd)
        } else return false
        event.accepted = true
        return true
    }
    property bool isActivePopup: mode === "slider" || mode === "notification" || mode === "sudo_prompt" || mode === "media_expanded" || mode === "control_center" || isSearching
    readonly property bool fsMasked: root.gameCursorBlocked || (!root.recordingBadge && root.fsHidden && !root.fsPeek && !root.cursorPeek && !root.isActivePopup)
    onFsMaskedChanged: updateMask()
    readonly property real compactBubbleSz: Math.max(26, Bridge.idleHeight + 2) * root.s
    readonly property bool compactUpdate: mode === "media_compact" && Bridge.primaryTaskKind === "update"
    readonly property int timerIndex: ["live_timer","live_pomo","live_watch"].indexOf(Bridge.primaryTaskKind)
    readonly property bool timerInFront: timerIndex >= 0
    readonly property bool progressInFront: Bridge.primaryTaskKind === "transfer" || Bridge.primaryTaskKind === "update"
    function progressPercentage(task) {
        if (typeof task.percent === "number" && isFinite(task.percent) && task.percent >= 0)
            return Math.min(100, task.percent)
        if (typeof task.done_bytes === "number" && task.done_bytes >= 0 && task.total_bytes > 0)
            return Math.min(100, 100 * task.done_bytes / task.total_bytes)
        return -1
    }
    function taskIcon(task) {
        const kind = task.kind || String(task.key || "").split(":")[0];
        if (kind === "timer") return "clock";
        if (kind === "transfer" || kind === "update") return kind;
        return task.isClock ? "clock" : "music";
    }
    property bool hasSecondTask: !root.recordingBadge && (root.mode === "media_compact" || root.mode === "notification")
        && !hoverHandler.hovered
        && Bridge.secondaryTasks.length > 0
        && !root.isSearching
        && !root.ccEditMode
    property bool showBehindStack: !root.recordingBadge && (root.mode === "media_expanded" || (root.mode === "media_compact" && hoverHandler.hovered))
        && Bridge.expandedBackTasks.length > 0
        && !root.isSearching
    readonly property string defaultFontFamily: Qt.application.font.family

    // The compositor draws the grabbed cursor beneath the host overlay.
    Image {
        z: 1000
        visible: root.gamePointerGrabbed && !root.fsMasked && Bridge.gamescopeCursorVisible
        source: Bridge.gamescopeCursorImage
        x: Bridge.gamescopeCursorPosition.x
        y: Bridge.gamescopeCursorPosition.y
        width: implicitWidth / Screen.devicePixelRatio
        height: implicitHeight / Screen.devicePixelRatio
        smooth: false
        cache: false
    }

    Loader {
        id: customClockFontLoader
        active: Bridge.clockFontUrl !== ""
        sourceComponent: FontLoader {
            source: Bridge.clockFontUrl
        }
    }

    property string activeClockFont: (Bridge.clockFontUrl !== "" && customClockFontLoader.item && customClockFontLoader.item.status === FontLoader.Ready)
        ? customClockFontLoader.item.name
        : Bridge.clockFontFamily

    // Use the same thumbnail cache entry in the expanded player and control center.
    readonly property size coverThumbnailSize: Qt.size(96, 96)

    function tabIndexOf(tabId) {
        var arr = Bridge.ccTabOrder || ["calendar", "tasks", "controls", "apps", "notifications"];
        var idx = arr.indexOf(tabId);
        return idx >= 0 ? idx : 2;
    }

    function getTabId(pageIdx) {
        var arr = Bridge.ccTabOrder || ["calendar", "tasks", "controls", "apps", "notifications"];
        return (pageIdx >= 0 && pageIdx < arr.length) ? String(arr[pageIdx]) : "controls";
    }

    function tabShortLabel(tabId) {
        if (tabId === "calendar") return Bridge.tr.tab_short_cal || "Takvim";
        if (tabId === "tasks") return Bridge.tr.tab_short_tasks || "Görevler";
        if (tabId === "controls") return Bridge.tr.tab_short_ctrl || "Kontrol";
        if (tabId === "apps") return Bridge.tr.tab_short_apps || "Uygulama";
        if (tabId === "notifications") return Bridge.tr.tab_short_notif || "Bildirim";
        return tabId;
    }

    readonly property int idxCalendar: tabIndexOf("calendar")
    readonly property int idxTasks: tabIndexOf("tasks")
    readonly property int idxControls: tabIndexOf("controls")
    readonly property int idxApps: tabIndexOf("apps")
    readonly property int idxNotifications: tabIndexOf("notifications")
    readonly property string activeTabId: getTabId(root.ccPage)

    onActiveTabIdChanged: {
        Bridge.setTaskManagerActive(root.mode === "control_center" && root.subMenu === "" && root.activeTabId === "tasks");
    }

    onCcEditModeChanged: {
        Bridge.setCcEditActive(root.ccEditMode);
        updateMask();
    }

    Timer {
        id: wheelPageTimer
        interval: 850
        repeat: false
        onTriggered: root.wheelPagingActive = false
    }

    ParallelAnimation {
        id: taskSwitchAnim
        NumberAnimation {
            target: root
            property: "taskSwitchOffset"
            from: (root.taskSwitchDir > 0 ? 14 : -14) * root.s
            to: 0
            duration: Math.max(220, Math.round(Bridge.animDuration * 1.15))
            easing.type: Easing.OutBack
            easing.overshoot: 0.95
        }
        NumberAnimation {
            target: root
            property: "taskSwitchScale"
            from: 0.90
            to: 1.0
            duration: Math.max(220, Math.round(Bridge.animDuration * 1.15))
            easing.type: Easing.OutBack
            easing.overshoot: 0.85
        }
        NumberAnimation {
            target: root
            property: "taskSwitchOpacity"
            from: 0.08
            to: 1.0
            duration: Math.max(180, Math.round(Bridge.animDuration * 0.95))
            easing.type: Easing.OutCubic
        }
        NumberAnimation {
            target: root
            property: "backStackCascade"
            from: root.taskSwitchDir > 0 ? 1.0 : -1.0
            to: 0.0
            duration: Math.max(240, Math.round(Bridge.animDuration * 1.25))
            easing.type: Easing.OutBack
            easing.overshoot: 0.85
        }
        SequentialAnimation {
            NumberAnimation {
                target: root
                property: "pillSwitchBounce"
                from: 1.0
                to: 0.966
                duration: 65
                easing.type: Easing.OutQuad
            }
            NumberAnimation {
                target: root
                property: "pillSwitchBounce"
                from: 0.966
                to: 1.0
                duration: 195
                easing.type: Easing.OutBack
                easing.overshoot: 1.35
            }
        }
    }

    NumberAnimation {
        id: backStackFanOutAnim
        target: root
        property: "backStackCascade"
        from: -0.85
        to: 0.0
        duration: Math.max(220, Math.round(Bridge.animDuration * 1.15))
        easing.type: Easing.OutBack
        easing.overshoot: 0.8
    }

    property real dndGlowAlpha: 0.0
    property real dndGlowProg: 0.0
    property int dndGlowTotalMs: Math.max(500, Math.min(6000, Bridge.dndGlowSpeedMs || 2100))
    readonly property string effectiveGlowFx: {
        var fx = Bridge.dndGlowEffect;
        if (root.mode === "control_center") {
            if (fx === "breathe_inner") return "breathe_edge";
            if (fx === "wave_inner") return "orbit";
            if (fx === "shimmer_inner") return "shimmer_edge";
        }
        return fx;
    }

    ParallelAnimation {
        id: dndGlowAnim
        NumberAnimation {
            target: root
            property: "dndGlowProg"
            from: 0.0
            to: 1.0
            duration: root.dndGlowTotalMs
            easing.type: Easing.Linear
        }
        SequentialAnimation {
            NumberAnimation { target: root; property: "dndGlowAlpha"; from: 0.0; to: 1.0; duration: Math.round(root.dndGlowTotalMs * 0.14); easing.type: Easing.OutCubic }
            NumberAnimation { target: root; property: "dndGlowAlpha"; from: 1.0; to: 0.92; duration: Math.round(root.dndGlowTotalMs * 0.58); easing.type: Easing.InOutSine }
            NumberAnimation { target: root; property: "dndGlowAlpha"; from: 0.92; to: 0.0; duration: Math.round(root.dndGlowTotalMs * 0.28); easing.type: Easing.InOutCubic }
        }
        onFinished: {
            root.dndGlowAlpha = 0.0;
            root.dndGlowProg = 0.0;
        }
    }

    Connections {
        target: Bridge
        function onTaskSwitched(dir) {
            if (Bridge.reduceMotion) return;
            root.taskSwitchDir = dir >= 0 ? 1 : -1;
            taskSwitchAnim.restart();
        }
        function onDndGlowTriggered() {
            if (!root.glowAllowed || Bridge.dndGlowEffect === "none") return;
            dndGlowAnim.restart();
        }
        function onConfigChanged() {
            if (Bridge.reduceMotion) {
                taskSwitchAnim.stop();
                backStackFanOutAnim.stop();
                dndGlowAnim.stop();
                root.taskSwitchOffset = 0;
                root.taskSwitchScale = 1.0;
                root.taskSwitchOpacity = 1.0;
                root.backStackCascade = 0.0;
                root.pillSwitchBounce = 1.0;
                root.dndGlowAlpha = 0.0;
                root.dndGlowProg = 0.0;
                pill.triggerGeoAnim();
            }
        }
        function onOpenTabRequested(tabId) {
            if (tabId === "shelf") {
                root.shelfRequested = Live.exposed && !Shelf.names.length
                return
            }
            if (tabId && tabId !== "") {
                root.ccPage = root.tabIndexOf(tabId);
            }
        }
        function onSearchChanged() {
            root.searchSelIdx = 0
            root.ctxSearchIdx = -1
            if (islandSearchInput.text !== Bridge.searchQuery) {
                islandSearchInput.text = Bridge.searchQuery;
                islandSearchInput.cursorPosition = islandSearchInput.text.length;
            }
        }
    }

    // Only the island surface may ask for hover typing. Secondary cards, a
    // desktop search supplied by the shell and a fullscreen client keep focus.
    property bool hoverDismissed: false
    readonly property bool hoverSearchFocus: Bridge.hoverTypeSearch && hoverHandler.hovered &&
        !hoverDismissed && root.effectsVisible && Live.lockKnown && Live.exposed &&
        !Bridge.searchForced && (mode === "idle" || mode === "media_compact" || mode === "media_expanded")
    readonly property bool explicitSearchFocus: (Bridge.searchFocusAllowed || hoverSearchFocus) &&
        !Bridge.fullscreenActive && !root.gamePointerGrabbed && !root.gameCursorBlocked &&
        root.mode !== "control_center" && root.mode !== "sudo_prompt"
    onExplicitSearchFocusChanged: {
        if (explicitSearchFocus) {
            Bridge.requestWindowActivate();
            islandSearchInput.forceActiveFocus();
            islandSearchInput.cursorPosition = islandSearchInput.text.length;
        } else if (islandSearchInput.focus) {
            islandSearchInput.focus = false;
        }
    }

    property bool pendingCcFocus: false
    function focusCcSearch() {
        if (root.mode !== "control_center" || Bridge.fullscreenActive || root.gameCursorBlocked) return;
        pendingCcFocus = !ccMainCol.item;
        if (ccMainCol.item) ccMainCol.item.searchInput.forceActiveFocus();
    }

    function extractWheelDelta(event) {
        var ph = (event.phase !== undefined) ? event.phase : 0;
        // Ignore Wayland/libinput touchpad post-lift inertia (Qt.ScrollMomentum === 4)
        if (ph === 4) {
            return 0;
        }
        if (ph === 1 || ph === 3) {
            root.ccWheelAccum = 0;
            root.wheelAccum = 0;
            if (ph === 3) return 0;
        }
        var dx = event.angleDelta ? event.angleDelta.x : 0;
        var dy = event.angleDelta ? event.angleDelta.y : 0;
        var pdx = event.pixelDelta ? event.pixelDelta.x : 0;
        var pdy = event.pixelDelta ? event.pixelDelta.y : 0;
        var d = Math.abs(dx) > Math.abs(dy) ? dx : dy;
        if (d === 0) {
            d = (Math.abs(pdx) > Math.abs(pdy) ? pdx : pdy) * 2;
        }
        return d;
    }

    function switchPageByWheelDelta(delta) {
        if (root.ccEditMode) return;
        var now = Date.now();
        if ((delta > 0 && root.ccWheelAccum < 0) || (delta < 0 && root.ccWheelAccum > 0)) {
            root.ccWheelAccum = 0;
        }
        root.ccWheelAccum += delta;
        if (Math.abs(root.ccWheelAccum) < 24) return;
        if (now - root.lastWheelMs < 170) {
            root.ccWheelAccum = 0;
            return;
        }
        if (root.ccWheelAccum < 0) {
            if (root.ccPage < 4) {
                root.ccPage = Math.min(4, root.ccPage + 1);
                root.lastWheelMs = now;
                root.wheelPagingActive = true;
                wheelPageTimer.restart();
            }
        } else if (root.ccWheelAccum > 0) {
            if (root.ccPage > 0) {
                root.ccPage = Math.max(0, root.ccPage - 1);
                root.lastWheelMs = now;
                root.wheelPagingActive = true;
                wheelPageTimer.restart();
            }
        }
        root.ccWheelAccum = 0;
    }

    function switchPageByWheel(event) {
        var d = root.extractWheelDelta(event);
        if (d !== 0) {
            root.switchPageByWheelDelta(d);
        }
    }

    function handleListWheel(listView, event) {
        var ph = (event.phase !== undefined) ? event.phase : 0;
        var adx = event.angleDelta ? event.angleDelta.x : 0;
        var ady = event.angleDelta ? event.angleDelta.y : 0;
        var pdx = event.pixelDelta ? event.pixelDelta.x : 0;
        var pdy = event.pixelDelta ? event.pixelDelta.y : 0;
        var dx = adx !== 0 ? adx : (pdx * 2);
        var dy = ady !== 0 ? ady : (pdy * 2);
        if (dx === 0 && dy === 0) {
            event.accepted = true;
            return;
        }
        var horiz = Math.abs(dx) > Math.abs(dy) || Boolean(event.modifiers & Qt.ShiftModifier);
        var maxScroll = Math.max(0, listView.contentHeight - listView.height);
        if (horiz) {
            if (ph !== 4) {
                root.switchPageByWheel(event);
            }
            event.accepted = true;
        } else {
            var stepPx = pdy !== 0 ? -pdy : (-ady * 0.48);
            if (stepPx !== 0 && maxScroll > 1) {
                listView.contentY = Math.max(0, Math.min(maxScroll, listView.contentY + stepPx));
            }
            event.accepted = true;
        }
    }

    function handleIslandWheel(event) {
        if (root.mode === "control_center" && (root.subMenu !== "" || root.notifMutedOpen)) {
            event.accepted = false;
            return;
        }
        if (root.mode === "control_center" && (root.activeTabId === "tasks" || root.activeTabId === "notifications")) {
            var adx = Math.abs(event.angleDelta ? event.angleDelta.x : 0);
            var ady = Math.abs(event.angleDelta ? event.angleDelta.y : 0);
            if (ady >= adx) {
                event.accepted = false;
                return;
            }
        }
        var d = root.extractWheelDelta(event);
        if (d === 0) {
            event.accepted = true;
            return;
        }
        if (root.mode === "control_center") {
            root.switchPageByWheelDelta(d);
            event.accepted = true;
            return;
        }
        if (Bridge.secondaryTasks.length > 0 || Bridge.expandedBackTasks.length > 0) {
            var now = Date.now();
            if ((d > 0 && root.wheelAccum < 0) || (d < 0 && root.wheelAccum > 0)) {
                root.wheelAccum = 0;
            }
            root.wheelAccum += d;
            if (Math.abs(root.wheelAccum) >= 24 && (now - root.lastTaskWheelMs >= 160)) {
                Bridge.cycleTask(root.wheelAccum > 0 ? 1 : -1);
                root.wheelAccum = 0;
                root.lastTaskWheelMs = now;
            }
        } else {
            Bridge.scrollVolume(d);
        }
        event.accepted = true;
    }

    readonly property string currentWeather: {
        const weather = Bridge.desktopTools.weather
        return weather && weather.showInIsland !== false ? weather.label || "" : ""
    }
    onCurrentWeatherChanged: clockTxt.text = formatClockStr()
    function formatClockStr() {
        return new Date().toLocaleTimeString(Qt.locale(Bridge.localeCode), Bridge.clock24h ? "HH:mm" : "h:mm AP") + (currentWeather ? "  " + currentWeather : "");
    }

    // Both player surfaces and their controls follow the same animated palette.
    onEffectsVisibleChanged: {
        if (!effectsVisible) {
            if (paletteTween1.running) paletteTween1.complete();
            if (paletteTween2.running) paletteTween2.complete();
        }
    }
    property color mediaColor1: Bridge.coverColor1
    property color mediaColor2: Bridge.coverColor2
    Behavior on mediaColor1 {
        enabled: root.effectsVisible && !Bridge.reduceMotion
        ColorAnimation { id: paletteTween1; duration: 700; easing.type: Easing.InOutCubic }
    }
    Behavior on mediaColor2 {
        enabled: root.effectsVisible && !Bridge.reduceMotion
        ColorAnimation { id: paletteTween2; duration: 700; easing.type: Easing.InOutCubic }
    }

    // Crisp Vector System Icon Component (Pure cached SVG Image — zero Canvas/Context2D RAM!)

    // Mini In-Island Animated Switch (used inside Bluetooth Settings menu)

    // Reusable Interactive Media Seek / Progress Bar Component

    // Reusable Control Center search box (placed in the header when system stats are hidden, below it otherwise)

    // Unified Customizable Quick Tile Component (supports all system toggles, smart Wi-Fi/BT, animated icons & 6 click animations!)
    Component {
        id: iconPopAnim
        ParallelAnimation {
            id: motion
            required property Item tile
            onFinished: { if (tile) tile.releaseMotion(motion); destroy(); }
            SequentialAnimation {
                NumberAnimation { target: motion.tile; property: "iconScale"; from: 1.0; to: 1.28; duration: Math.round(motion.tile.animMs * 0.42); easing.type: Easing.OutQuad }
                NumberAnimation { target: motion.tile; property: "iconScale"; to: 1.0; duration: Math.round(motion.tile.animMs * 0.58); easing.type: Easing.OutBack; easing.overshoot: 1.8 }
            }
            SequentialAnimation {
                NumberAnimation { target: motion.tile; property: "iconRot"; from: 0; to: motion.tile.tileId === "airplane" ? -20 : -14; duration: Math.round(motion.tile.animMs * 0.34); easing.type: Easing.OutQuad }
                NumberAnimation { target: motion.tile; property: "iconRot"; to: motion.tile.tileId === "airplane" ? 6 : 11; duration: Math.round(motion.tile.animMs * 0.34); easing.type: Easing.InOutSine }
                NumberAnimation { target: motion.tile; property: "iconRot"; to: 0; duration: Math.round(motion.tile.animMs * 0.32); easing.type: Easing.OutCubic }
            }
            SequentialAnimation {
                NumberAnimation { target: motion.tile; property: "iconOffsetY"; from: 0; to: -2.0 * root.s; duration: Math.round(motion.tile.animMs * 0.38); easing.type: Easing.OutQuad }
                NumberAnimation { target: motion.tile; property: "iconOffsetY"; to: 0; duration: Math.round(motion.tile.animMs * 0.62); easing.type: Easing.OutBounce }
            }
        }
    }

    Component {
        id: btnBounceAnim
        SequentialAnimation {
            id: motion
            required property Item tile
            onFinished: { if (tile) tile.releaseMotion(motion); destroy(); }
            NumberAnimation { target: motion.tile; property: "animScale"; from: 1.0; to: 0.86; duration: Math.round(motion.tile.animMs * 0.28); easing.type: Easing.OutQuad }
            NumberAnimation { target: motion.tile; property: "animScale"; to: 1.0; duration: Math.round(motion.tile.animMs * 0.72); easing.type: Easing.OutBack; easing.overshoot: 2.2 }
        }
    }

    Component {
        id: btnPulseAnim
        ParallelAnimation {
            id: motion
            required property Item tile
            onFinished: { if (tile) tile.releaseMotion(motion); destroy(); }
            SequentialAnimation {
                NumberAnimation { target: motion.tile; property: "animScale"; from: 1.0; to: 1.05; duration: Math.round(motion.tile.animMs * 0.35); easing.type: Easing.OutQuad }
                NumberAnimation { target: motion.tile; property: "animScale"; to: 1.0; duration: Math.round(motion.tile.animMs * 0.65); easing.type: Easing.OutCubic }
            }
            NumberAnimation { target: motion.tile; property: "animPulseProg"; from: 0.01; to: 1.0; duration: motion.tile.animMs; easing.type: Easing.OutCubic }
        }
    }

    Component {
        id: btnFlipAnim
        SequentialAnimation {
            id: motion
            required property Item tile
            onFinished: { if (tile) tile.releaseMotion(motion); destroy(); }
            NumberAnimation { target: motion.tile; property: "animFlipX"; from: 1.0; to: 0.08; duration: Math.round(motion.tile.animMs * 0.45); easing.type: Easing.InQuad }
            NumberAnimation { target: motion.tile; property: "animFlipX"; to: 1.0; duration: Math.round(motion.tile.animMs * 0.55); easing.type: Easing.OutBack; easing.overshoot: 1.3 }
        }
    }

    Component {
        id: btnGlowAnim
        SequentialAnimation {
            id: motion
            required property Item tile
            onFinished: { if (tile) tile.releaseMotion(motion); destroy(); }
            NumberAnimation { target: motion.tile; property: "animGlowAlpha"; from: 0.0; to: 0.68; duration: Math.round(motion.tile.animMs * 0.28); easing.type: Easing.OutQuad }
            NumberAnimation { target: motion.tile; property: "animGlowAlpha"; to: 0.0; duration: Math.round(motion.tile.animMs * 0.72); easing.type: Easing.OutCubic }
        }
    }

    Component {
        id: btnShakeAnim
        SequentialAnimation {
            id: motion
            required property Item tile
            onFinished: { if (tile) tile.releaseMotion(motion); destroy(); }
            NumberAnimation { target: motion.tile; property: "animOffsetX"; from: 0; to: -4.5 * root.s; duration: Math.round(motion.tile.animMs * 0.20); easing.type: Easing.OutQuad }
            NumberAnimation { target: motion.tile; property: "animOffsetX"; to: 4.5 * root.s; duration: Math.round(motion.tile.animMs * 0.24); easing.type: Easing.InOutSine }
            NumberAnimation { target: motion.tile; property: "animOffsetX"; to: -2.6 * root.s; duration: Math.round(motion.tile.animMs * 0.22); easing.type: Easing.InOutSine }
            NumberAnimation { target: motion.tile; property: "animOffsetX"; to: 1.4 * root.s; duration: Math.round(motion.tile.animMs * 0.18); easing.type: Easing.InOutSine }
            NumberAnimation { target: motion.tile; property: "animOffsetX"; to: 0; duration: Math.round(motion.tile.animMs * 0.16); easing.type: Easing.OutCubic }
        }
    }

    Component {
        id: btnPressAnim
        SequentialAnimation {
            id: motion
            required property Item tile
            onFinished: { if (tile) tile.releaseMotion(motion); destroy(); }
            NumberAnimation { target: motion.tile; property: "animScale"; from: 1.0; to: 0.91; duration: Math.round(motion.tile.animMs * 0.38); easing.type: Easing.OutQuad }
            NumberAnimation { target: motion.tile; property: "animScale"; to: 1.0; duration: Math.round(motion.tile.animMs * 0.62); easing.type: Easing.OutCubic }
        }
    }

    readonly property var tileAnimations: ({
        bounce: btnBounceAnim, pulse: btnPulseAnim, flip: btnFlipAnim,
        glow: btnGlowAnim, shake: btnShakeAnim, press: btnPressAnim
    })

    // Section Reorder & Visibility Header Strip (Shown in Android Edit Mode)

    // Page loaders discard their delegates after a transition. Keep only each
    // list's scroll offset so returning to it resumes at the same row.
    readonly property var pageScrollOffsets: ({})

    // Live search results and the selected result’s context actions.

    Timer {
        id: peekHideTimer
        interval: 400
        repeat: false
        onTriggered: {
            if (!hoverHandler.hovered && !secHoverHandler.hovered && !Bridge.cursorPeek && root.mode !== "control_center") {
                root.fsPeek = false;
            }
        }
    }

    Timer {
        id: searchLeaveTimer
        interval: 1200
        repeat: false
        onTriggered: {
            if (!root.isHovered && !Bridge.searchForced && !(Bridge.desktopFocused && Bridge.desktopTypeSearch) && root.mode !== "control_center") {
                root.ctxSearchIdx = -1;
                Bridge.clearSearch();
            }
        }
    }

    onIsHoveredChanged: {
        if (root.isHovered) {
            searchLeaveTimer.stop();
        } else {
            if (root.isSearching && root.mode !== "control_center") {
                searchLeaveTimer.restart();
            }
        }
    }

    readonly property real panelWidth: Math.max((root.activeTabId === "calendar" || root.activeTabId === "tasks" || root.ccEditMode) ? 396 : look.panelWidth, Bridge.searchWidth + 24) * s
    readonly property real ccContentW: panelWidth - 24 * s

    readonly property bool compactClock: mode === "media_compact" && Bridge.primaryTaskKind === "clock"
        && !timerInFront && !progressInFront && !compactUpdate
    readonly property bool expandedClock: mode === "media_expanded" && Bridge.expandedShowClock
        && !timerInFront && !progressInFront
    readonly property bool showingClock: !isSearching && (mode === "idle" || compactClock || expandedClock)
    readonly property bool expandedCard: !isSearching && mode === "media_expanded"
    readonly property real mediaCardWidth: 296 * s
    readonly property real expandedPadding: 10 * s
    readonly property real expandedRadius: look.win10 ? 0 : look.classic || look.hyper
        ? expandedCardHeight / 2 : Math.min(look.pillRadius * s, expandedCardHeight / 2)
    readonly property real mediaCardHeight: 78 * s
    readonly property real expandedCardHeight: mediaCardHeight + (lyricRow ? 18 * s : 0)
    readonly property real mediaTitlePixelSize: Math.min(15, Bridge.fontSize + 1) * s
    readonly property real clockPadding: expandedPadding + (dots.visible ? dots.width : 0)
    readonly property real clockWidth: Math.ceil(smallClockMetrics.advanceWidth) + 2 * clockPadding
    TextMetrics {
        id: smallClockMetrics
        text: clockTxt.text
        font.family: clockTxt.font.family
        font.weight: clockTxt.font.weight
        font.pixelSize: Bridge.fontSize * root.s
    }

    property real targetW: {
        if (recordingBadge) return 152 * s
        if (mode === "hidden") return 28 * s;
        if (root.isSearching && mode !== "control_center") return (root.slashSearch ? Math.max(260, Bridge.searchWidth) : Bridge.searchWidth) * s;
        if (expandedCard) return mediaCardWidth;
        if (mode === "idle") return Math.max(Bridge.idleWidth * s, clockWidth);
        if (compactClock) return Math.max(Math.max(106, Bridge.idleWidth + 16) * s, clockWidth);
        if (mode === "media_compact" && timerInFront) return Math.max(144,Bridge.idleWidth) * s;
        if (root.compactUpdate) return Math.max(214, Bridge.idleWidth + 52) * s;
        if (mode === "media_compact") {
            if (Bridge.primaryTaskKind === "media" || root.progressInFront) {
                return Math.max(142, Bridge.idleWidth + 52) * s;
            }
            return Math.max(106, Bridge.idleWidth + 16) * s;
        }
        if (mode === "slider") return 188 * s;
        if (mode === "notification") return (Bridge.notifActions.length > 0 ? 300 : 276) * s;
        if (mode === "sudo_prompt") return 312 * s;
        if (mode === "control_center") {
            if (root.subMenu === "display" || root.subMenu === "weather") return Math.max(380, Bridge.searchWidth + 24) * s;
            return panelWidth;
        }
        return Bridge.idleWidth * s;
    }

    property real targetH: {
        if (recordingBadge) return 32 * s
        if (mode === "hidden") return 6 * s;
        if (root.isSearching && mode !== "control_center") {
            var resCnt = Math.min(5, Bridge.searchResults.length);
            var sh = resCnt > 0 ? (44 + resCnt * (root.slashSearch ? 42 : 36)) : 34;
            if (root.ctxSearchIdx >= 0 && root.ctxSearchActions.length > 0) {
                sh += (root.ctxSearchActions.length * 28 + 32);
            }
            return sh * s;
        }
        if (expandedCard) return expandedCardHeight;
        if (mode === "idle") return Bridge.idleHeight * s;
        if (root.compactUpdate) return Math.max(42, Bridge.idleHeight + 2) * s;
        if (mode === "media_compact") return Math.max(26, Bridge.idleHeight + 2) * s;
        if (mode === "slider") return 30 * s;
        if (mode === "notification") return (Bridge.notifActions.length > 0 ? 74 : 48) * s;
        if (mode === "sudo_prompt") return (Bridge.sudoPromptError !== "" ? 124 : 106) * s;
        if (mode === "control_center") {
            if (weatherLoader.active) return weatherLoader.item ? weatherLoader.item.implicitHeight : 280*s
            if (toolsLoader.active) return toolsLoader.item ? toolsLoader.item.implicitHeight + 24*s : 300*s
            if (root.subMenu === "widgets") return widgetLoader.item ? widgetLoader.item.implicitHeight + 24*s : 160*s
            if (root.subMenu === "clipboard") return clipboardLoader.item ? clipboardLoader.item.implicitHeight + 24*s : 212*s
            if (root.subMenu === "vpn") return vpnLoader.item ? vpnLoader.item.implicitHeight + 24*s : 212*s
            if (root.subMenu === "kdeconnect") return kdeconnectLoader.item ? kdeconnectLoader.item.implicitHeight + 24*s : 212*s
            if (root.subMenu === "timer") return timerMenuLoader.item ? timerMenuLoader.item.implicitHeight + 24*s : 298*s;
            if (root.subMenu === "wifi") {
                return wifiMenuLoader.item ? wifiMenuLoader.item.implicitHeight + 2 * wifiMenuLoader.anchors.margins : 94 * s;
            }
            if (root.subMenu === "bluetooth") {
                return (root.btSettingsOpen ? 266 : 230) * s;
            }
            if (root.subMenu === "audio") {
                return 310 * s;
            }
            if (root.subMenu === "display") {
                return (Bridge.displayConfirmSec > 0 ? 372 : 316) * s;
            }
            if (root.subMenu === "dnd") {
                return dndMenuLoader.item ? (dndMenuLoader.item.implicitHeight + 24 * s) : 238 * s;
            }
            if (root.subMenu === "powerprofile") {
                return powerProfileMenuLoader.item ? (powerProfileMenuLoader.item.implicitHeight + 24 * s) : 244 * s;
            }
            if (root.subMenu === "hotspot") {
                return hotspotMenuLoader.item ? (hotspotMenuLoader.item.implicitHeight + 24 * s) : 206 * s;
            }
            if (root.subMenu === "caffeine") {
                return caffeineMenuLoader.item ? (caffeineMenuLoader.item.implicitHeight + 24 * s) : 196 * s;
            }
            if (root.subMenu === "airplane") {
                return airplaneMenuLoader.item ? (airplaneMenuLoader.item.implicitHeight + 24 * s) : 232 * s;
            }
            return (ccMainCol.item && ccMainCol.implicitHeight > 0) ? (ccMainCol.implicitHeight + 24 * s) : (240 * s);
        }
        return Bridge.idleHeight * s;
    }

    property real targetR: {
        if (mode === "hidden") return 3 * s;
        if (expandedCard) return expandedRadius;
        if (look.hyper && mode !== "control_center" && targetH <= 80*s) return targetH/2;
        if (!look.classic) return (mode === "control_center" || targetH > 80*s
            ? look.panelRadius : look.pillRadius) * s;
        if (mode === "control_center" || mode === "sudo_prompt" || (mode === "notification" && Bridge.notifActions.length > 0) || (root.isSearching && Bridge.searchResults.length > 0)) {
            return 22 * s;
        }
        return targetH / 2;
    }

    onModeChanged: {
        if (mode !== "control_center") {
            if (root.ccEditMode) {
                Bridge.cancelCcEdit();
                root.ccEditMode = false;
            }
            root.powerMenuOpen = false;
            root.btSettingsOpen = false;
            root.notifMutedOpen = false;
            root.animateTabSwitch = false;
            root.pendingCcFocus = false;
            root.ctxTaskIdx = -1;
            root.ctxAppIdx = -1;
            root.ctxSearchIdx = -1;
            root.ctxNotifId = -1;
            Bridge.setTaskManagerActive(false);
            Bridge.setCalInputActive(false);
            Bridge.setHotspotInputActive(false);
            if (!hoverHandler.hovered && !secHoverHandler.hovered && !backStackHoverHandler.hovered) {
                peekHideTimer.restart();
            }
            if (root.mode === "sudo_prompt") {
                if (!Bridge.fullscreenActive && !root.gamePointerGrabbed) Bridge.requestWindowActivate();
            } else if (root.explicitSearchFocus) {
                islandSearchInput.forceActiveFocus();
            }
        } else if (root.subMenu === "") {
            if (!Bridge.fullscreenActive && !root.gamePointerGrabbed) Bridge.requestWindowActivate();
            var initTab = root.activeTabId;
            Qt.callLater(root.enableTabSwitchAnimation);
            Bridge.setTaskManagerActive(initTab === "tasks");
            if (initTab !== "calendar") {
                root.focusCcSearch();
            }
        }
        updateMask();
    }
    onCcPageChanged: {
        var curTab = root.getTabId(root.ccPage);
        root.ctxAppIdx = -1;
        root.ctxTaskIdx = -1;
        root.ctxNotifId = -1;
        root.notifMutedOpen = false;
        if (curTab !== "controls" && curTab !== "apps") {
            if (root.ccEditMode) {
                Bridge.cancelCcEdit();
                root.ccEditMode = false;
            }
        }
        if (curTab !== "calendar") {
            Bridge.setCalInputActive(false);
        }
        Bridge.setHotspotInputActive(false);
        Bridge.setTaskManagerActive(root.mode === "control_center" && root.subMenu === "" && curTab === "tasks");
        updateMask();
    }
    onSubMenuChanged: {
        Bridge.setTaskManagerActive(root.mode === "control_center" && root.subMenu === "" && root.getTabId(root.ccPage) === "tasks");
        updateMask();
    }
    onHasSecondTaskChanged: updateMask()
    onShowBehindStackChanged: {
        if (root.showBehindStack && !Bridge.reduceMotion) {
            backStackFanOutAnim.restart();
        }
        updateMask();
    }
    onIsSearchingChanged: {
        if (!root.isSearching) {
            root.ctxSearchIdx = -1;
        }
        updateMask();
    }
    onFsHiddenChanged: {
        fsPeek = false;
        peekHideTimer.stop();
        updateMask();
    }
    onFsPeekChanged: updateMask()
    Timer {
        id: maskSettledTimer
        interval: Math.max(260, Bridge.animDuration + 60)
        repeat: false
        onTriggered: root.updateMask()
    }

    onTargetWChanged: {
        Qt.callLater(pill.triggerGeoAnim);
        updateMask();
        maskSettledTimer.restart();
    }
    onTargetHChanged: {
        Qt.callLater(pill.triggerGeoAnim);
        updateMask();
        maskSettledTimer.restart();
    }
    onTargetRChanged: {
        Qt.callLater(pill.triggerGeoAnim);
    }

    property bool showFloatingOsd: Bridge.osdPopupActive && (root.mode === "notification" || root.mode === "media_expanded")
    onShowFloatingOsdChanged: updateMask()
    readonly property bool glowAllowed: effectsVisible && visible && !Bridge.fullscreenActive && !Bridge.reduceMotion
    onGlowAllowedChanged: if (!glowAllowed) {
        dndGlowAnim.stop()
        dndGlowAlpha = 0
        dndGlowProg = 0
    }
    property bool edgeGlowActive: (dndGlowAnim.running || root.dndGlowAlpha > 0.005) && (root.effectiveGlowFx === "breathe_edge" || root.effectiveGlowFx === "orbit" || root.effectiveGlowFx === "shimmer_edge") && root.mode !== "hidden" && !root.fsMasked
    onEdgeGlowActiveChanged: updateMask()

    function updateMask() {
        if (mode === "hidden" || root.fsMasked) {
            Bridge.setInputRegion(0, 0, 0, 0);
            return;
        }
        Qt.callLater(root.applyVisibleMask);
    }

    function applyVisibleMask() {
        if (mode === "hidden" || root.fsMasked) return;
        // OutBack(0.4) peaks below 0.5% of travel. Include it on both sides before the first frame.
        const pad = !Bridge.reduceMotion && (pillGeoAnim.running || pill.width !== root.targetW || pill.height !== root.targetH)
            ? Math.ceil(Math.max(root.targetW, root.targetH) * 0.006 + root.s) : 0
        var effW = Math.max(pill.width, root.targetW) + 2 * pad;
        var effH = Math.max(pill.height, root.targetH) + pad;
        var left = Math.round((root.width - effW) / 2 + root.centerOffset);
        var px = Math.round(pill.x);
        var x0 = Math.min(left, px);
        var extraW = root.secCount > 0 ? Math.round(secHoverHandler.hovered ? root.secExpandedW : root.secTotalW) : 0;
        var extraH = root.expBackCount > 0 ? Math.round(root.expBackCount * 12 * root.s + 6) : 0;
        var osdH = root.showFloatingOsd ? Math.round(40 * root.s) : 0;
        var glowPad = root.edgeGlowActive ? Math.ceil((6 + Math.max(1, Math.min(10, Bridge.dndGlowThickness || 3)) * 1.4) * root.s) : 0;
        var rx = Math.max(0, x0 - glowPad - (Bridge.rtl ? extraW : 0));
        var leftAdded = Math.min(glowPad, x0 - rx);
        var rw = Math.min(root.width - rx, Math.round(effW + extraW + Math.abs(left - px) + 8 + leftAdded + glowPad));
        var rh = Math.min(root.height, Math.round(pill.y + effH + extraH + osdH + 8 + glowPad));
        if (cards.active && cards.height > 0) {
            const right = Math.max(rx + rw, Math.ceil(cards.x + cards.width))
            rx = Math.max(0,Math.min(rx,Math.floor(cards.x)))
            rw = Math.min(root.width,right)-rx
            rh = Math.min(root.height,Math.ceil(cards.y + cards.height + 2))
        }
        if (shelfLoader.active && shelfLoader.height > 0) {
            const right = Math.max(rx + rw, Math.ceil(shelfLoader.x + shelfLoader.width))
            rx = Math.max(0, Math.min(rx, Math.floor(shelfLoader.x)))
            rw = Math.min(root.width, right) - rx
            rh = Math.min(root.height, Math.ceil(shelfLoader.y + shelfLoader.height + 2))
        }
        Bridge.setInputRegion(rx, 0, rw, rh);
    }

    // Apple Dynamic Island Stacked Secondary Task Bubbles (queued one behind another with depth; fans out smoothly on hover!)
    property int secCount: root.hasSecondTask ? Math.min(5, Bridge.secondaryTasks.length) : 0
    property int expBackCount: root.showBehindStack ? Math.min(4, Bridge.expandedBackTasks.length) : 0
    property real secPeekStep: 9 * s
    property real secGap: 4 * s
    property real secTotalW: secCount > 0 ? (7 * s + root.compactBubbleSz + (secCount - 1) * secPeekStep) : 0
    property real secExpandedW: secCount > 0 ? (7 * s + secCount * root.compactBubbleSz + (secCount - 1) * secGap) : 0
    property real centerOffset: (Bridge.rtl ? 1 : -1) * Math.round(secTotalW / 2)
    Behavior on centerOffset {
        enabled: !Bridge.reduceMotion
        NumberAnimation { duration: Math.max(130, Math.round(Bridge.animDuration * 0.85)); easing.type: Easing.OutQuart }
    }
    onCenterOffsetChanged: updateMask()
    onSecCountChanged: updateMask()
    onExpBackCountChanged: updateMask()

    // 3D Stacked Task Cards Directly BEHIND the Dynamic Island when Hovering the Island!
    Item {
        id: expandedBackStack
        z: 10
        anchors.horizontalCenter: pill.horizontalCenter
        y: pill.y
        width: pill.width
        height: pill.height + root.expBackCount * 11 * root.s
        opacity: pill.opacity
        visible: root.expBackCount > 0 && !root.fsMasked

        HoverHandler {
            id: backStackHoverHandler
            enabled: !root.fsMasked
            onHoveredChanged: {
                if (hovered) {
                    peekHideTimer.stop();
                    root.fsPeek = true;
                } else {
                    peekHideTimer.restart();
                }
                Bridge.setHovered(hovered || hoverHandler.hovered);
                root.updateMask();
            }
        }

        WheelHandler {
            target: null
            acceptedDevices: PointerDevice.AllDevices
            orientation: Qt.Vertical
            enabled: root.mode !== "slider" && !(root.mode === "control_center" &&
                (root.subMenu !== "" || root.notifMutedOpen || root.activeTabId === "tasks" ||
                 root.activeTabId === "notifications" || (ccMainCol.item && ccMainCol.item.scrollableTiles)))
            onWheel: function(event) {
                root.handleIslandWheel(event);
            }
        }
        WheelHandler {
            target: null
            acceptedDevices: PointerDevice.AllDevices
            orientation: Qt.Horizontal
            onWheel: function(event) {
                root.handleIslandWheel(event);
            }
        }

        Repeater {
            model: root.showBehindStack ? Bridge.expandedBackTasks.slice(0, 4) : []
            Rectangle {
                readonly property real stepY: (index + 1) * 10 * root.s
                readonly property real shrinkW: (index + 1) * 18 * root.s
                z: 15 - index
                width: Math.max(76 * root.s, pill.width - shrinkW - (18 * root.s * root.backStackCascade))
                height: pill.height
                anchors.horizontalCenter: parent.horizontalCenter
                y: Math.max(0, stepY + (10 * root.s * root.backStackCascade))
                radius: pill.radius
                color: root.glassActive ? "transparent" : Qt.darker(Bridge.bgColor, 1.18 + index * 0.14)
                Loader {
                    anchors.fill: parent
                    readonly property var shell: root
                    readonly property var observer: null
                    readonly property real rounding: parent.radius
                    active: root.glassActive && visible && expandedBackStack.opacity > 0
                    source: active ? "LiquidGlass.qml" : ""
                }
                border.width: 1
                border.color: index === 0
                    ? Qt.rgba(root.mediaColor1.r, root.mediaColor1.g, root.mediaColor1.b, 0.52)
                    : Qt.rgba(1, 1, 1, 0.24)
                clip: true

                // Peeking bottom lip showing queued task icon & name right behind the Dynamic Island
                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: 1.5 * root.s
                    height: 8 * root.s
                    spacing: 4 * root.s
                    opacity: Math.max(0.22, 1.0 - Math.abs(root.backStackCascade) * 0.78)
                    visible: index === 0 && pill.height >= 40 * root.s

                    Image {
                        width: 7.5 * root.s
                        height: 7.5 * root.s
                        anchors.verticalCenter: parent.verticalCenter
                        source: modelData.iconUrl || ""
                        asynchronous: true
                        sourceSize: Qt.size(Math.max(1, Math.ceil(width * Screen.devicePixelRatio)),
                                            Math.max(1, Math.ceil(height * Screen.devicePixelRatio)))
                        fillMode: Image.PreserveAspectFit
                        smooth: true
                        visible: !modelData.isClock && status === Image.Ready
                    }
                    SysIcon {
                        hostWindow: root
                        width: 7.5 * root.s
                        height: 7.5 * root.s
                        anchors.verticalCenter: parent.verticalCenter
                        kind: root.taskIcon(modelData)
                        iconColor: root.accentCol
                        visible: modelData.isClock || String(modelData.iconUrl || "") === ""
                    }
                    Text {
                        textFormat: Text.PlainText
                        anchors.verticalCenter: parent.verticalCenter
                        text: modelData.label || ""
                        color: (Bridge.autoLight ? "#43546a" : "#94a3b8")
                        font.pixelSize: 6.8 * root.s
                        font.bold: true
                        elide: Text.ElideRight
                        width: Math.min(implicitWidth, 120 * root.s)
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    onClicked: Bridge.selectTask(modelData.key)
                }
            }
        }
    }

    Item {
        id: secRow
        z: 15
        anchors.left: pill.right
        anchors.leftMargin: 7 * root.s
        y: pill.y + Math.max(0, (pill.height - height) * 0.5)
        height: root.compactBubbleSz
        width: root.secCount > 0
            ? (secHoverHandler.hovered && root.secCount > 1
                ? (root.secCount * root.compactBubbleSz + (root.secCount - 1) * root.secGap)
                : (root.compactBubbleSz + (root.secCount - 1) * root.secPeekStep))
            : 0
        opacity: (root.secCount <= 0 || root.fsMasked || (pill.height > root.compactBubbleSz * 2.4 && root.mode !== "notification")) ? 0.0 : pill.opacity
        visible: root.secCount > 0 && !root.fsMasked && opacity > 0.01

        Behavior on opacity {
            enabled: !Bridge.reduceMotion
            NumberAnimation { duration: 110; easing.type: Easing.OutQuad }
        }

        HoverHandler {
            id: secHoverHandler
            enabled: !root.fsMasked
            onHoveredChanged: {
                if (hovered) {
                    peekHideTimer.stop();
                    root.fsPeek = true;
                } else {
                    peekHideTimer.restart();
                }
                root.updateMask();
            }
        }

        WheelHandler {
            target: null
            acceptedDevices: PointerDevice.AllDevices
            orientation: Qt.Vertical
            enabled: root.mode !== "slider" && !(root.mode === "control_center" &&
                (root.subMenu !== "" || root.notifMutedOpen || root.activeTabId === "tasks" ||
                 root.activeTabId === "notifications" || (ccMainCol.item && ccMainCol.item.scrollableTiles)))
            onWheel: function(event) {
                root.handleIslandWheel(event);
            }
        }
        WheelHandler {
            target: null
            acceptedDevices: PointerDevice.AllDevices
            orientation: Qt.Horizontal
            onWheel: function(event) {
                root.handleIslandWheel(event);
            }
        }

        Repeater {
            model: root.hasSecondTask ? Bridge.secondaryTasks.slice(0, 5) : []
            Rectangle {
                id: secBubble
                readonly property bool fanned: secHoverHandler.hovered && root.secCount > 1
                width: secRow.height
                height: secRow.height
                radius: root.look.win10 ? 0 : height / 2
                readonly property real start: index * (fanned ? secRow.height + root.secGap : root.secPeekStep)
                x: Bridge.rtl ? secRow.width - width - start : start
                anchors.verticalCenter: parent.verticalCenter
                z: 50 - index
                scale: fanned ? 1.0 : Math.max(0.72, 1.0 - index * 0.09)
                opacity: fanned ? 1.0 : Math.max(0.76, 1.0 - index * 0.08)
                color: root.glassActive ? "transparent" : index === 0 ? Bridge.bgColor : Qt.darker(Bridge.bgColor, 1.12 + index * 0.08)
                Loader {
                    anchors.fill: parent
                    readonly property var shell: root
                    readonly property var observer: null
                    readonly property real rounding: secBubble.radius
                    active: root.glassActive && visible && secRow.opacity > 0
                    source: active ? "LiquidGlass.qml" : ""
                }
                border.width: index === 0 ? 1.2 : 1
                border.color: index === 0
                    ? Qt.rgba(root.mediaColor1.r, root.mediaColor1.g, root.mediaColor1.b, 0.58)
                    : Qt.rgba(1, 1, 1, 0.28)
                clip: true

                Behavior on x {
                    enabled: !Bridge.reduceMotion
                    NumberAnimation { duration: Math.max(140, Bridge.animDuration); easing.type: Easing.OutBack; easing.overshoot: 0.7 }
                }
                Behavior on scale {
                    enabled: !Bridge.reduceMotion
                    NumberAnimation { duration: Math.max(130, Bridge.animDuration); easing.type: Easing.OutCubic }
                }

                Item {
                    anchors.centerIn: parent
                    width: 15 * root.s
                    height: 15 * root.s

                    Image {
                        id: taskImg
                        anchors.fill: parent
                        source: modelData.iconUrl || ""
                        asynchronous: true
                        sourceSize: Qt.size(Math.max(1, Math.ceil(width * Screen.devicePixelRatio)),
                                            Math.max(1, Math.ceil(height * Screen.devicePixelRatio)))
                        fillMode: Image.PreserveAspectFit
                        smooth: true
                        visible: !modelData.isClock && status === Image.Ready
                    }

                    SysIcon {
                        hostWindow: root
                        anchors.fill: parent
                        kind: root.taskIcon(modelData)
                        iconColor: root.accentCol
                        visible: modelData.isClock || taskImg.status !== Image.Ready
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    onClicked: Bridge.selectTask(modelData.key)
                }
            }
        }
    }

    Rectangle {
        id: pill
        objectName: "islandPill"
        Loader {
            active: root.recordingBadge
            anchors.fill: parent
            z: 900
            sourceComponent: Rectangle {
                color: "#17191e"
                radius: pill.radius
                property int elapsed: Studio.seconds()
                Timer { interval: 1000; running: root.recordingBadge; repeat: true; onTriggered: parent.elapsed = Studio.seconds() }
                Row {
                    anchors.centerIn: parent
                    spacing: 9 * root.s
                    Rectangle { width: 10*root.s; height: width; radius: width/2; color: "#ff4f58"; anchors.verticalCenter: parent.verticalCenter }
                    Text {
                        textFormat: Text.PlainText
                        color: "white"
                        font.pixelSize: 12 * root.s
                        text: Math.floor(parent.parent.elapsed/60) + ":" + String(parent.parent.elapsed%60).padStart(2,"0")
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    LiveButton {
                        objectName: "recordStop"
                        hostWindow: root
                        width: 40*root.s
                        height: 24*root.s
                        label: "■"
                        Accessible.name: Bridge.tr.shot + " ■"
                        ink: "white"
                        onClicked: Studio.stop()
                    }
                }
            }
        }
        z: 20
        anchors.horizontalCenter: parent.horizontalCenter
        // Horizontal anchor offsets are mirrored by Qt. The native mask uses physical coordinates.
        anchors.horizontalCenterOffset: Bridge.rtl ? -root.centerOffset : root.centerOffset
        y: Bridge.screenTopInset > 0 ? Math.min(4, Bridge.marginTop) : Bridge.marginTop
        property real animW: root.targetW
        property real animH: root.targetH
        property real animR: root.targetR
        property bool _geoInit: false
        width: animW
        height: animH
        scale: (root.mode === "media_expanded" || root.mode === "media_compact") ? root.pillSwitchBounce : 1.0
        radius: root.look.win10 ? 0 : Math.max(2 * root.s, Math.min(height * 0.5, width * 0.5, animR))
        color: root.glassActive ? "transparent" : root.look.surface
        Loader {
            id: glassPlate
            readonly property var observer: hoverHandler
            readonly property var shell: root
            readonly property real rounding: pill.radius
            anchors.fill: parent
            active: root.glassActive
            source: active ? "LiquidGlass.qml" : ""
            readonly property rect bounds: active ? Qt.rect(pill.x, pill.y, pill.width, pill.height) : Qt.rect(0,0,0,0)
            // Coalesce the three geometry properties into one compositor hint per frame.
            property bool blurSet: false
            function syncBlur() {
                if (!active && !blurSet) return
                Bridge.setGlassBlur(bounds, rounding)
                blurSet = active
            }
            onBoundsChanged: if (active) Qt.callLater(syncBlur)
            onRoundingChanged: if (active) Qt.callLater(syncBlur)
            onActiveChanged: Qt.callLater(syncBlur)
        }
        opacity: (root.mode === "hidden" || root.fsMasked) ? 0.0 : 1.0
        border.width: root.glassActive ? 0 : root.look.classic ? 1 : root.s
        border.color: root.look.classic ? (root.mode === "idle" && !root.isSearching
            ? Qt.rgba(1,1,1,0.14) : Qt.rgba(1,1,1,0.22)) : root.look.hairline
        clip: true
        Rectangle {
            visible: root.look.win11
            height: root.s
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.margins: pill.radius
            color: Qt.rgba(1,1,1,0.09)
        }

        function triggerGeoAnim() {
            if (!_geoInit || Bridge.reduceMotion) {
                _geoInit = true;
                pillGeoAnim.stop();
                animW = root.targetW;
                animH = root.targetH;
                animR = root.targetR;
                return;
            }
            var growing = (root.targetW * root.targetH) > (animW * animH + 30);
            var dur = growing
                ? Math.max(90, Bridge.animDuration)
                : Math.max(80, Math.round(Bridge.animDuration * 0.82));
            pillGeoAnim.stop();
            wGeoAnim.to = root.targetW;
            hGeoAnim.to = root.targetH;
            rGeoAnim.to = root.targetR;
            wGeoAnim.duration = dur;
            hGeoAnim.duration = dur;
            rGeoAnim.duration = dur;
            if (growing) {
                wGeoAnim.easing.type = Easing.OutBack;
                wGeoAnim.easing.overshoot = 0.40;
                hGeoAnim.easing.type = Easing.OutBack;
                hGeoAnim.easing.overshoot = 0.40;
                rGeoAnim.easing.type = Easing.OutCubic;
            } else {
                wGeoAnim.easing.type = Easing.OutQuart;
                wGeoAnim.easing.overshoot = 0.0;
                hGeoAnim.easing.type = Easing.OutQuart;
                hGeoAnim.easing.overshoot = 0.0;
                rGeoAnim.easing.type = Easing.OutQuart;
            }
            pillGeoAnim.start();
        }

        Component.onCompleted: {
            _geoInit = true;
            animW = root.targetW;
            animH = root.targetH;
            animR = root.targetR;
            Qt.callLater(root.updateMask);
        }

        ParallelAnimation {
            id: pillGeoAnim
            NumberAnimation { id: wGeoAnim; target: pill; property: "animW" }
            NumberAnimation { id: hGeoAnim; target: pill; property: "animH" }
            NumberAnimation { id: rGeoAnim; target: pill; property: "animR" }
            onRunningChanged: {
                if (!running) {
                    root.updateMask();
                }
            }
        }

        onYChanged: root.updateMask()

        HoverHandler {
            id: hoverHandler
            enabled: !root.fsMasked && !root.recordingBadge
            onHoveredChanged: {
                if (!hovered) root.hoverDismissed = false;
                if (hovered) {
                    peekHideTimer.stop();
                    root.fsPeek = true;
                } else if (!backStackHoverHandler.hovered) {
                    peekHideTimer.restart();
                }
                Bridge.setHovered(hovered || backStackHoverHandler.hovered);
            }
        }

        Behavior on opacity {
            enabled: !root.gameCursorBlocked && !Bridge.reduceMotion
            NumberAnimation { duration: Math.max(90, Math.round(Bridge.animDuration * 0.75)); easing.type: Easing.OutCubic }
        }

        WheelHandler {
            target: null
            acceptedDevices: PointerDevice.AllDevices
            orientation: Qt.Vertical
            enabled: root.mode !== "slider" && !(root.mode === "control_center" &&
                (root.subMenu !== "" || root.notifMutedOpen || root.activeTabId === "tasks" ||
                 root.activeTabId === "notifications" || (ccMainCol.item && ccMainCol.item.scrollableTiles)))
            onWheel: function(event) {
                root.handleIslandWheel(event);
            }
        }
        WheelHandler {
            target: null
            acceptedDevices: PointerDevice.AllDevices
            orientation: Qt.Horizontal
            onWheel: function(event) {
                root.handleIslandWheel(event);
            }
        }

        PanelLoader {
            id: progressBackdrop
            anchors.fill: parent
            anchors.margins: 1
            active: root.effectsVisible && !!Bridge.progressTask.kind
                && ((root.mode !== "control_center" && Bridge.progressEffect !== "none")
                    || Bridge.progressEdgeEffect !== "none")
            hostWindow: root
            panel: "ProgressBackground.qml"
        }

        // NOTIFICATION LIGHT — INNER ISLAND EFFECTS (Lazy-loaded only while glowing -> 0 Canvas objects in idle!)
        Loader {
            anchors.fill: parent
            z: 0
            active: (dndGlowAnim.running || root.dndGlowAlpha > 0.005) && (root.effectiveGlowFx === "breathe_inner" || root.effectiveGlowFx === "wave_inner" || root.effectiveGlowFx === "shimmer_inner") && root.mode !== "hidden" && !root.fsMasked
            sourceComponent: Item {
            id: dndInnerGlowOverlay
            anchors.fill: parent
            enabled: false
            property string fx: root.effectiveGlowFx
            property bool isInnerFx: true
            visible: true
            property color c1: Bridge.dndGlowColor1
            property color c2: Bridge.dndGlowColor2
            property real thick: Math.max(1, Math.min(10, Bridge.dndGlowThickness || 3))

            // 1. BREATHE (INNER): Center-outward left/right gradient breathing glow inside the island
            Canvas {
                id: innerBreatheCanvas
                anchors.fill: parent
                antialiasing: true
                visible: dndInnerGlowOverlay.visible && dndInnerGlowOverlay.fx === "breathe_inner"
                property real prog: root.dndGlowProg
                property real alp: root.dndGlowAlpha
                property real rad: pill.radius
                onProgChanged: if (visible) requestPaint()
                onAlpChanged: if (visible) requestPaint()
                onRadChanged: if (visible) requestPaint()
                onWidthChanged: if (visible) requestPaint()
                onHeightChanged: if (visible) requestPaint()
                Component.onCompleted: if (visible) requestPaint()
                onPaint: {
                    var ctx = getContext("2d");
                    ctx.clearRect(0, 0, width, height);
                    if (alp <= 0.005 || width <= 2 || height <= 2) return;
                    var r = Math.min(rad, height / 2, width / 2);
                    var breath = 0.5 - 0.5 * Math.cos(prog * Math.PI * 2);
                    var spread = 0.22 + 0.78 * breath;
                    var halfSpan = Math.max(10, (width * 0.54) * spread);
                    var cx = width * 0.5;
                    var intensity = Math.min(0.95, (0.36 + dndInnerGlowOverlay.thick * 0.055) * (0.48 + 0.52 * breath)) * alp;
                    var c1 = dndInnerGlowOverlay.c1;
                    var c2 = dndInnerGlowOverlay.c2;

                    ctx.save();
                    ctx.beginPath();
                    ctx.moveTo(r, 0);
                    ctx.lineTo(width - r, 0);
                    ctx.arcTo(width, 0, width, r, r);
                    ctx.lineTo(width, height - r);
                    ctx.arcTo(width, height, width - r, height, r);
                    ctx.lineTo(r, height);
                    ctx.arcTo(0, height, 0, height - r, r);
                    ctx.lineTo(0, r);
                    ctx.arcTo(0, 0, r, 0, r);
                    ctx.closePath();
                    ctx.clip();

                    var grad = ctx.createLinearGradient(cx - halfSpan, 0, cx + halfSpan, 0);
                    grad.addColorStop(0.0, Qt.rgba(c2.r, c2.g, c2.b, 0.0));
                    grad.addColorStop(0.24, Qt.rgba(c2.r, c2.g, c2.b, intensity * 0.52));
                    grad.addColorStop(0.50, Qt.rgba(c1.r, c1.g, c1.b, intensity * 0.88));
                    grad.addColorStop(0.76, Qt.rgba(c2.r, c2.g, c2.b, intensity * 0.52));
                    grad.addColorStop(1.0, Qt.rgba(c2.r, c2.g, c2.b, 0.0));
                    ctx.fillStyle = grad;
                    ctx.fillRect(0, 0, width, height);
                    ctx.restore();
                }
            }

            // 2. WAVE (INNER): Flowing multi-layer sine wave inside the island
            Canvas {
                id: innerWaveCanvas
                anchors.fill: parent
                antialiasing: true
                visible: dndInnerGlowOverlay.visible && dndInnerGlowOverlay.fx === "wave_inner"
                property real prog: root.dndGlowProg
                property real alp: root.dndGlowAlpha
                property real rad: pill.radius
                onProgChanged: if (visible) requestPaint()
                onAlpChanged: if (visible) requestPaint()
                onRadChanged: if (visible) requestPaint()
                onWidthChanged: if (visible) requestPaint()
                onHeightChanged: if (visible) requestPaint()
                Component.onCompleted: if (visible) requestPaint()
                onPaint: {
                    var ctx = getContext("2d");
                    ctx.clearRect(0, 0, width, height);
                    if (alp <= 0.005 || width <= 2 || height <= 2) return;
                    var r = Math.min(rad, height / 2, width / 2);
                    var c1 = dndInnerGlowOverlay.c1;
                    var c2 = dndInnerGlowOverlay.c2;
                    var th = Math.max(1.2, dndInnerGlowOverlay.thick * 0.55) * root.s;
                    var phase = prog * Math.PI * 3.0;

                    ctx.save();
                    ctx.beginPath();
                    ctx.moveTo(r, 0);
                    ctx.lineTo(width - r, 0);
                    ctx.arcTo(width, 0, width, r, r);
                    ctx.lineTo(width, height - r);
                    ctx.arcTo(width, height, width - r, height, r);
                    ctx.lineTo(r, height);
                    ctx.arcTo(0, height, 0, height - r, r);
                    ctx.lineTo(0, r);
                    ctx.arcTo(0, 0, r, 0, r);
                    ctx.closePath();
                    ctx.clip();

                    ctx.fillStyle = Qt.rgba(c1.r, c1.g, c1.b, 0.12 * alp);
                    ctx.fillRect(0, 0, width, height);

                    for (var wIdx = 0; wIdx < 3; wIdx++) {
                        var col = wIdx === 1 ? c2 : c1;
                        var amp = height * (0.18 + wIdx * 0.05);
                        var freq = (0.042 + wIdx * 0.013) / Math.max(0.5, root.s);
                        var midY = height * (0.54 + (wIdx - 1) * 0.07);
                        var ph = phase * (1.0 + wIdx * 0.15) + wIdx * 1.9;

                        ctx.beginPath();
                        for (var x = 0; x < width; x += 3) {
                            var y = midY + Math.sin(x * freq + ph) * amp;
                            if (x === 0) ctx.moveTo(x, y);
                            else ctx.lineTo(x, y);
                        }
                        ctx.lineTo(width, midY + Math.sin(width * freq + ph) * amp);
                        ctx.strokeStyle = Qt.rgba(col.r, col.g, col.b, (0.72 - wIdx * 0.16) * alp);
                        ctx.lineWidth = Math.max(1.0, th * (1.0 - wIdx * 0.18));
                        ctx.stroke();

                        ctx.lineTo(width, height);
                        ctx.lineTo(0, height);
                        ctx.closePath();
                        ctx.fillStyle = Qt.rgba(col.r, col.g, col.b, (0.15 - wIdx * 0.03) * alp);
                        ctx.fill();
                    }
                    ctx.restore();
                }
            }

            // 3. SHIMMER (INNER): Dual-color gradient flow sweeping inside the island
            Canvas {
                id: innerShimmerCanvas
                anchors.fill: parent
                antialiasing: true
                visible: dndInnerGlowOverlay.visible && dndInnerGlowOverlay.fx === "shimmer_inner"
                property real prog: root.dndGlowProg
                property real alp: root.dndGlowAlpha
                property real rad: pill.radius
                onProgChanged: if (visible) requestPaint()
                onAlpChanged: if (visible) requestPaint()
                onRadChanged: if (visible) requestPaint()
                onWidthChanged: if (visible) requestPaint()
                onHeightChanged: if (visible) requestPaint()
                Component.onCompleted: if (visible) requestPaint()
                onPaint: {
                    var ctx = getContext("2d");
                    ctx.clearRect(0, 0, width, height);
                    if (alp <= 0.005 || width <= 2 || height <= 2) return;
                    var r = Math.min(rad, height / 2, width / 2);
                    var c1 = dndInnerGlowOverlay.c1;
                    var c2 = dndInnerGlowOverlay.c2;
                    var boost = Math.min(0.88, 0.40 + dndInnerGlowOverlay.thick * 0.048);
                    var shift = (prog * 2.2 - 0.6) * width;

                    ctx.save();
                    ctx.beginPath();
                    ctx.moveTo(r, 0);
                    ctx.lineTo(width - r, 0);
                    ctx.arcTo(width, 0, width, r, r);
                    ctx.lineTo(width, height - r);
                    ctx.arcTo(width, height, width - r, height, r);
                    ctx.lineTo(r, height);
                    ctx.arcTo(0, height, 0, height - r, r);
                    ctx.lineTo(0, r);
                    ctx.arcTo(0, 0, r, 0, r);
                    ctx.closePath();
                    ctx.clip();

                    var grad = ctx.createLinearGradient(shift - width * 0.55, 0, shift + width * 0.55, height * 0.45);
                    grad.addColorStop(0.0, Qt.rgba(c1.r, c1.g, c1.b, 0.0));
                    grad.addColorStop(0.28, Qt.rgba(c1.r, c1.g, c1.b, boost * 0.72 * alp));
                    grad.addColorStop(0.50, Qt.rgba(1.0, 1.0, 1.0, boost * 0.52 * alp));
                    grad.addColorStop(0.72, Qt.rgba(c2.r, c2.g, c2.b, boost * 0.72 * alp));
                    grad.addColorStop(1.0, Qt.rgba(c2.r, c2.g, c2.b, 0.0));
                    ctx.fillStyle = grad;
                    ctx.fillRect(0, 0, width, height);
                    ctx.restore();
                }
            }
            }
        }

        Timer {
            id: mediaClickTimer
            interval: 230
            repeat: false
            onTriggered: Bridge.openMediaExpanded()
        }

        MouseArea {
            anchors.fill: parent
            hoverEnabled: true
            acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
            onEntered: {
                peekHideTimer.stop();
                root.fsPeek = true;
            }
            onExited: {
                peekHideTimer.restart();
            }
            onDoubleClicked: function(mouse) {
                if (mouse.button === Qt.LeftButton && !Bridge.hoverExpand && Bridge.mediaCcClickMode === "double" && (root.mode === "media_compact" || root.mode === "media_expanded")) {
                    mediaClickTimer.stop();
                    Bridge.onPillClicked();
                }
            }
            onClicked: function(mouse) {
                if (root.isSearching && root.mode !== "control_center") {
                    islandSearchInput.forceActiveFocus();
                    return;
                }
                if (root.mode === "sudo_prompt") {
                    return;
                }
                if (root.mode === "control_center") {
                    if (root.btSettingsOpen) {
                        root.btSettingsOpen = false;
                    } else if (root.subMenu !== "") {
                        Bridge.closeSubMenu();
                    } else if (root.powerMenuOpen) {
                        root.powerMenuOpen = false;
                    } else if (root.notifMutedOpen) {
                        root.notifMutedOpen = false;
                    } else if (root.ctxTaskIdx >= 0) {
                        root.ctxTaskIdx = -1;
                    } else if (root.ctxAppIdx >= 0) {
                        root.ctxAppIdx = -1;
                    } else if (root.ctxNotifId >= 0) {
                        root.ctxNotifId = -1;
                    } else if (root.ccEditMode) {
                        Bridge.cancelCcEdit();
                        root.ccEditMode = false;
                    } else if (Qt.platform.pluginName !== "xcb") {
                        Bridge.closeControlCenter();
                    }
                } else if (mouse.button === Qt.RightButton) {
                    Bridge.openGuiSettings();
                } else if (mouse.button === Qt.MiddleButton) {
                    Bridge.mediaPlayPause();
                } else if (mouse.button === Qt.LeftButton && root.mode === "notification" && !Bridge.fullscreenActive) {
                    Bridge.activateCurrentNotification();
                } else if (mouse.button === Qt.LeftButton && root.mode === "media_compact" && !Bridge.hoverExpand && Bridge.mediaCcClickMode === "double") {
                    mediaClickTimer.restart();
                } else {
                    Bridge.onPillClicked();
                }
            }
        }

        PanelLoader {
            anchors.fill: parent
            z: 4
            active: root.timerInFront && root.effectsVisible && !root.isSearching
                    && (root.mode === "media_compact" || root.mode === "media_expanded")
            hostWindow: root
            panel: "TimerCard.qml"
        }

        // 0. IN-ISLAND TYPE-TO-SEARCH VIEW (Active whenever hovering, desktop-focused, or hotkey-triggered; zero hit-area until searching so clock clicks always open Control Center!)
        Column {
            x: root.isSearching ? 11 * root.s : 0
            y: root.isSearching ? 5 * root.s : 0
            width: root.isSearching ? Math.max(0, parent.width - 22 * root.s) : 0
            height: root.isSearching ? Math.max(0, parent.height - 10 * root.s) : 0
            clip: !root.isSearching
            spacing: 6 * root.s
            visible: root.mode !== "control_center" && root.mode !== "sudo_prompt" && (root.isHovered || root.isSearching)
            opacity: root.isSearching ? 1.0 : 0.0

            Item {
                width: parent.width
                height: root.isSearching ? 24 * root.s : 0

                SysIcon {
                    hostWindow: root
                    id: islSearchIcon
                    kind: "search"
                    iconColor: root.accentCol
                    width: 13 * root.s
                    height: 13 * root.s
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                }

                Rectangle {
                    id: islSearchClearBtn
                    width: 18 * root.s
                    height: 18 * root.s
                    radius: root.look.win10 ? 0 : 9 * root.s
                    color: Qt.rgba(1, 1, 1, 0.14)
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    visible: root.isSearching

                    SysIcon {
                        hostWindow: root
                        anchors.centerIn: parent
                        kind: "close"
                        iconColor: Bridge.textColor
                        width: 10 * root.s
                        height: 10 * root.s
                    }
                    MouseArea {
                        anchors.fill: parent
                        onClicked: Bridge.clearSearch()
                    }
                }

                TextInput {
                    id: islandSearchInput
                    objectName: "islandSearch"
                    anchors.left: islSearchIcon.right
                    anchors.right: islSearchClearBtn.left
                    anchors.leftMargin: 7 * root.s
                    anchors.rightMargin: 6 * root.s
                    anchors.verticalCenter: parent.verticalCenter
                    color: Bridge.textColor
                    font.pixelSize: Bridge.fontSize * root.s
                    font.bold: true
                    clip: true
                    selectByMouse: root.isSearching
                    Component.onCompleted: text = Bridge.searchQuery
                    onTextEdited: {
                        root.searchSelIdx = 0;
                        root.ctxSearchIdx = -1;
                        Bridge.setSearchQuery(text);
                    }
                    Keys.onPressed: function(event) {
                        if (root.paletteKey(event)) return
                        if (event.key === Qt.Key_Escape) {
                            root.hoverDismissed = true;
                            Bridge.clearSearch();
                            Bridge.setDesktopFocused(false);
                            event.accepted = true;
                        } else if (event.key === Qt.Key_Down) {
                            if (Bridge.searchResults.length > 0) {
                                root.searchSelIdx = (root.searchSelIdx + 1) % Bridge.searchResults.length;
                            }
                            event.accepted = true;
                        } else if (event.key === Qt.Key_Up) {
                            if (Bridge.searchResults.length > 0) {
                                root.searchSelIdx = (root.searchSelIdx - 1 + Bridge.searchResults.length) % Bridge.searchResults.length;
                            }
                            event.accepted = true;
                        } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                            if (Bridge.searchResults.length > 0) {
                                var idx = Math.min(root.searchSelIdx, Bridge.searchResults.length - 1);
                                root.hoverDismissed = true;
                                Bridge.executeSearchResult(Bridge.searchResults[idx].cmd);
                            }
                            event.accepted = true;
                        }
                    }
                }
            }

            PanelLoader {
                width: parent.width
                visible: active
                active: root.mode !== "control_center" && root.isSearching && Bridge.searchResults.length > 0
                hostWindow: root
                panel: "SearchResultsList.qml"
            }
        }

        // The same centered frame drives both content layouts and the enclosing pill.
        Item {
            id: expandedFrame
            anchors.centerIn: parent
            width: root.mediaCardWidth
            height: root.expandedCardHeight
        }

        // One centered clock for idle, compact and expanded task views.
        Column {
            id: clockStack
            anchors.centerIn: expandedFrame
            z: 4
            spacing: 2 * root.s
            visible: root.showingClock
            Text {
                textFormat: Text.PlainText
                id: clockTxt
                objectName: "islandClock"
                width: root.expandedClock ? expandedFrame.width - 2 * root.clockPadding : implicitWidth
                height: root.expandedClock ? Math.ceil(font.pixelSize * 1.25) : implicitHeight
                fontSizeMode: root.expandedClock ? Text.Fit : Text.FixedSize
                minimumPixelSize: Math.min(font.pixelSize, Math.round(12 * root.s))
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                anchors.horizontalCenter: parent.horizontalCenter
                text: root.formatClockStr()
                color: Bridge.textColor
                font.family: root.activeClockFont !== "" ? root.activeClockFont : root.defaultFontFamily
                font.pixelSize: Math.round(Bridge.fontSize * root.s)
                font.weight: Bridge.islandStyle === "win10" ? Font.Normal : Font.Bold
            }
            Text {
                textFormat: Text.PlainText
                objectName: "islandDate"
                width: expandedFrame.width - 2 * root.expandedPadding
                height: 17 * root.s
                fontSizeMode: Text.Fit
                minimumPixelSize: Math.max(4, 9 * root.s)
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                anchors.horizontalCenter: parent.horizontalCenter
                visible: root.expandedClock
                text: Bridge.todayDateStr
                color: Bridge.textColor
                opacity: 0.86
                font.pixelSize: 12 * root.s
                font.weight: Font.Medium
            }

            Timer {
                id: minuteClock
                readonly property bool needed: root.effectsVisible && !root.isSearching
                    && (root.mode === "idle"
                        || (root.mode === "media_compact" && Bridge.primaryTaskKind === "clock")
                        || (root.mode === "media_expanded" && Bridge.expandedShowClock))
                function refresh() {
                    stop();
                    if (!needed) return;
                    const now = new Date();
                    clockTxt.text = root.formatClockStr();
                    interval = (60 - now.getSeconds()) * 1000 - now.getMilliseconds() + 50;
                    start();
                }
                onNeededChanged: refresh()
                Component.onCompleted: refresh()
                onTriggered: refresh()
            }
        }

        Connections {
            target: Bridge
            function onConfigChanged() {
                clockTxt.text = root.formatClockStr();
            }
        }

        PanelLoader {
            anchors.fill: parent
            active: root.progressInFront && root.effectsVisible && !root.isSearching
                && (root.mode === "media_compact" || root.mode === "media_expanded")
            opacity: root.taskSwitchOpacity
            hostWindow: root
            panel: "ProgressCard.qml"
        }

        // 2. COMPACT MEDIA VIEW (Hidden when typing in search!)
        PanelLoader {
            anchors.centerIn: parent
            width: Math.max(106, Bridge.primaryTaskKind === "media" ? Math.max(142, Bridge.idleWidth + 52) : Math.max(106, Bridge.idleWidth + 16)) * root.s - 18 * root.s
            height: root.compactBubbleSz
            active: !root.timerInFront && !root.progressInFront && !root.showingClock
                    && root.mode === "media_compact" && !root.isSearching && root.effectsVisible
            visible: active
            hostWindow: root
            panel: "CompactMedia.qml"
            opacity: active ? 1 : 0
            Behavior on opacity {
                enabled: !Bridge.reduceMotion
                NumberAnimation { duration: 100; easing.type: Easing.OutQuad }
            }
        }

        // 3. EXPANDED MEDIA & CLOCK VIEW (seek bar + wheel task cycling + stacked cards behind island!)
        PanelLoader {
            anchors.fill: expandedFrame
            opacity: (root.mode === "media_expanded" && !root.isSearching) ? 1.0 : 0.0
            visible: !root.timerInFront && !root.progressInFront && root.mode === "media_expanded" && !root.isSearching
            enabled: root.mode === "media_expanded" && !root.isSearching
            Behavior on opacity {
                enabled: !Bridge.reduceMotion
                NumberAnimation { duration: 95; easing.type: Easing.OutQuad }
            }
            asynchronous: false
            active: visible && root.effectsVisible
            hostWindow: root
            panel: "ExpandedMedia.qml"
        }

        // 4. SLIDER VIEW (Classic bar OR Full-Island Fill + interactive mouse drag/click/wheel + charging fill animation)
        PanelLoader {
            anchors.fill: parent
            active: root.mode === "slider" && root.effectsVisible
            hostWindow: root
            panel: "SliderOsd.qml"
        }

        // 5. NOTIFICATION VIEW
        Loader {
            anchors.centerIn: parent
            width: ((Bridge.notifActions.length > 0 ? 300 : 276) - 22) * root.s
            height: (Bridge.notifActions.length > 0 ? 74 : 48) * root.s
            opacity: enabled ? 1.0 : 0.0
            visible: !root.isSearching && (enabled || opacity > 0.02)
            enabled: root.mode === "notification" && !root.isSearching
            Behavior on opacity {
                enabled: !Bridge.reduceMotion
                NumberAnimation { duration: 95; easing.type: Easing.OutQuad }
            }
            asynchronous: false
            active: enabled || opacity > 0.01
            sourceComponent: Item {

                Item {
                    id: notifTopRow
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    height: (Bridge.notifActions.length > 0 ? 44 : parent.height) * (Bridge.notifActions.length > 0 ? root.s : 1)

                    Rectangle {
                        id: notifBadgeBox
                        width: 26 * root.s
                        height: 26 * root.s
                        radius: root.look.win10 ? 0 : 13 * root.s
                        color: Qt.rgba(1, 1, 1, 0.1)
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        clip: true

                        Image {
                            id: notifAppImg
                            anchors.fill: parent
                            anchors.margins: 3 * root.s
                            source: Bridge.notifIconUrl
                            asynchronous: true
                            sourceSize: Qt.size(Math.max(1, Math.ceil(width * Screen.devicePixelRatio)),
                                                Math.max(1, Math.ceil(height * Screen.devicePixelRatio)))
                            cache: false
                            fillMode: Image.PreserveAspectFit
                            smooth: true
                            visible: Bridge.notifIconUrl !== "" && status === Image.Ready
                        }

                        SysIcon {
                            hostWindow: root
                            anchors.centerIn: parent
                            kind: "bell"
                            iconColor: root.accentCol
                            width: 14 * root.s
                            height: 14 * root.s
                            visible: Bridge.notifIconUrl === "" || notifAppImg.status !== Image.Ready
                        }
                    }

                    Column {
                        anchors.left: notifBadgeBox.right
                        anchors.right: notifCloseBtn.left
                        anchors.leftMargin: 10 * root.s
                        anchors.rightMargin: 6 * root.s
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 1

                        MarqueeText {
                            hostWindow: root
                            text: Bridge.notifTitle
                            color: Bridge.textColor
                            fontPixelSize: Bridge.fontSize * root.s
                            fontBold: true
                            width: parent.width
                        }

                        MarqueeText {
                            hostWindow: root
                            text: Bridge.notifBody
                            color: (Bridge.autoLight ? "#43546a" : "#cbd5e1")
                            fontPixelSize: Math.max(9, Bridge.fontSize - 1) * root.s
                            width: parent.width
                        }
                    }

                    Rectangle {
                        id: notifCloseBtn
                        width: 16 * root.s
                        height: 16 * root.s
                        radius: root.look.win10 ? 0 : 8 * root.s
                        anchors.top: parent.top
                        anchors.right: parent.right
                        anchors.topMargin: 5 * root.s
                        color: notifCloseMouse.containsMouse ? Qt.rgba(1, 1, 1, 0.24) : Qt.rgba(1, 1, 1, 0.12)

                        Text {
                            anchors.centerIn: parent
                            text: "✕"
                            color: Bridge.textColor
                            font.pixelSize: 9 * root.s
                            font.bold: true
                        }

                        MouseArea {
                            id: notifCloseMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: Bridge.dismissNotification()
                        }
                    }
                }

                Row {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: 6 * root.s
                    height: 22 * root.s
                    spacing: 6 * root.s
                    visible: Bridge.notifActions.length > 0

                    Repeater {
                        model: Bridge.notifActions
                        Rectangle {
                            property int acnt: Math.max(1, Bridge.notifActions.length)
                            width: (parent.width - (acnt - 1) * 6 * root.s) / acnt
                            height: 22 * root.s
                            radius: root.look.win10 ? 0 : 11 * root.s
                            color: nActMouse.containsMouse
                                ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.32)
                                : Qt.rgba(1, 1, 1, 0.12)
                            border.width: 1
                            border.color: Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.45)

                            MarqueeText {
                                hostWindow: root
                                anchors.centerIn: parent
                                width: parent.width - 10 * root.s
                                text: modelData.label || ""
                                color: Bridge.textColor
                                fontPixelSize: 9.5 * root.s
                                fontBold: true
                                horizontalAlignment: Text.AlignHCenter
                            }

                            MouseArea {
                                id: nActMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                onClicked: Bridge.invokeCurrentNotificationAction(modelData.key)
                            }
                        }
                    }
                }
            }
        }

        // 5b. IN-ISLAND SUDO PASSWORD PROMPT (Opt-in via Settings, lazy-loaded)
        Loader {
            id: sudoPromptLoader
            anchors.fill: parent
            anchors.margins: 11 * root.s
            opacity: root.mode === "sudo_prompt" ? 1.0 : 0.0
            visible: root.mode === "sudo_prompt" || opacity > 0.02
            enabled: root.mode === "sudo_prompt"
            Behavior on opacity {
                enabled: !Bridge.reduceMotion
                NumberAnimation { duration: 90; easing.type: Easing.OutQuad }
            }
            asynchronous: false
            active: enabled || opacity > 0.01
            sourceComponent: Column {
                id: sudoCard
                width: sudoPromptLoader.width
                spacing: 7 * root.s
                property bool revealed: false

                Component.onCompleted: sudoPassInput.forceActiveFocus()
                Component.onDestruction: sudoPassInput.text = ""

                Connections {
                    target: Bridge
                    function onStateChanged() {
                        if (root.mode === "sudo_prompt" && Bridge.sudoPromptError !== "" && !Bridge.sudoPromptBusy) {
                            sudoPassInput.selectAll();
                            sudoPassInput.forceActiveFocus();
                        }
                    }
                }

                Item {
                    width: parent.width
                    height: 18 * root.s

                    Row {
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 6 * root.s
                        SysIcon {
                            hostWindow: root
                            kind: "update"
                            iconColor: root.accentCol
                            width: 14 * root.s
                            height: 14 * root.s
                            anchors.verticalCenter: parent.verticalCenter
                        }
                        Text {
                            textFormat: Text.PlainText
                            text: Bridge.sudoPromptTitle || (Bridge.tr.sudo_prompt_title || "Sistem Güncellemesi")
                            color: Bridge.textColor
                            font.pixelSize: 11 * root.s
                            font.bold: true
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }

                    Rectangle {
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        height: 17 * root.s
                        width: Math.min(126 * root.s, distroBadgeTxt.implicitWidth + 10 * root.s)
                        radius: root.look.win10 ? 0 : 8.5 * root.s
                        color: Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.18)
                        visible: Bridge.sudoPromptSubtitle !== ""
                        Text {
                            textFormat: Text.PlainText
                            id: distroBadgeTxt
                            anchors.centerIn: parent
                            width: parent.width - 8 * root.s
                            text: Bridge.sudoPromptSubtitle
                            color: root.accentCol
                            font.pixelSize: 8.5 * root.s
                            font.bold: true
                            elide: Text.ElideRight
                            horizontalAlignment: Text.AlignHCenter
                        }
                    }
                }

                Rectangle {
                    width: parent.width
                    height: 28 * root.s
                    radius: root.look.win10 ? 0 : 8 * root.s
                    color: Qt.rgba(1, 1, 1, 0.09)
                    border.width: 1
                    border.color: Bridge.sudoPromptError !== ""
                        ? "#fca5a5"
                        : (sudoPassInput.activeFocus
                            ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.75)
                            : Qt.rgba(1, 1, 1, 0.14))

                    SysIcon {
                        hostWindow: root
                        id: sudoLockIco
                        kind: "lock"
                        iconColor: Bridge.textColor
                        opacity: 0.65
                        width: 12 * root.s
                        height: 12 * root.s
                        anchors.left: parent.left
                        anchors.leftMargin: 8 * root.s
                        anchors.verticalCenter: parent.verticalCenter
                    }

                    TextInput {
                        id: sudoPassInput
                        anchors.left: sudoLockIco.right
                        anchors.leftMargin: 6 * root.s
                        anchors.right: sudoEyeBtn.left
                        anchors.rightMargin: 4 * root.s
                        anchors.verticalCenter: parent.verticalCenter
                        color: Bridge.textColor
                        clip: true
                        enabled: !Bridge.sudoPromptBusy
                        selectByMouse: true
                        echoMode: sudoCard.revealed ? TextInput.Normal : TextInput.Password
                        font.pixelSize: 11 * root.s
                        onAccepted: {
                            if (text.length > 0 && !Bridge.sudoPromptBusy) {
                                Bridge.submitSudoPassword(text);
                                clear();
                                sudoCard.revealed = false;
                            }
                        }
                        Keys.onEscapePressed: Bridge.cancelSudoPrompt()

                        Text {
                            textFormat: Text.PlainText
                            anchors.fill: parent
                            verticalAlignment: Text.AlignVCenter
                            text: Bridge.tr.sudo_password_placeholder || "Sudo şifrenizi girin..."
                            color: Bridge.textColor
                            opacity: 0.42
                            font.pixelSize: 10.5 * root.s
                            visible: sudoPassInput.text.length === 0
                            elide: Text.ElideRight
                        }
                    }

                    Rectangle {
                        id: sudoEyeBtn
                        width: 24 * root.s
                        height: 22 * root.s
                        radius: root.look.win10 ? 0 : 6 * root.s
                        anchors.right: parent.right
                        anchors.rightMargin: 3 * root.s
                        anchors.verticalCenter: parent.verticalCenter
                        color: sudoEyeMouse.containsMouse ? Qt.rgba(1, 1, 1, 0.14) : "transparent"
                        SysIcon {
                            hostWindow: root
                            anchors.centerIn: parent
                            kind: sudoCard.revealed ? "eye-off" : "eye"
                            iconColor: sudoCard.revealed ? root.accentCol : Bridge.textColor
                            opacity: sudoCard.revealed ? 1.0 : 0.72
                            width: 13 * root.s
                            height: 13 * root.s
                        }
                        MouseArea {
                            id: sudoEyeMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                sudoCard.revealed = !sudoCard.revealed;
                                sudoPassInput.forceActiveFocus();
                            }
                        }
                    }
                }

                Text {
                    textFormat: Text.PlainText
                    width: parent.width
                    visible: Bridge.sudoPromptError !== ""
                    text: Bridge.sudoPromptError
                    color: "#fca5a5"
                    font.pixelSize: 9.5 * root.s
                    elide: Text.ElideRight
                }

                Row {
                    width: parent.width
                    height: 24 * root.s
                    spacing: 6 * root.s

                    Rectangle {
                        width: (parent.width - 6 * root.s) * 0.42
                        height: 24 * root.s
                        radius: root.look.win10 ? 0 : 12 * root.s
                        color: sudoCancelMouse.containsMouse ? Qt.rgba(1, 1, 1, 0.18) : Qt.rgba(1, 1, 1, 0.10)
                        opacity: Bridge.sudoPromptBusy ? 0.45 : 1.0
                        Text {
                            textFormat: Text.PlainText
                            anchors.centerIn: parent
                            text: Bridge.tr.btn_cancel || "İptal"
                            color: Bridge.textColor
                            font.pixelSize: 10 * root.s
                            font.bold: true
                        }
                        MouseArea {
                            id: sudoCancelMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            enabled: !Bridge.sudoPromptBusy
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Bridge.cancelSudoPrompt()
                        }
                    }

                    Rectangle {
                        width: (parent.width - 6 * root.s) * 0.58
                        height: 24 * root.s
                        radius: root.look.win10 ? 0 : 12 * root.s
                        color: (sudoPassInput.text.length > 0 && !Bridge.sudoPromptBusy)
                            ? (sudoOkMouse.containsMouse ? Qt.lighter(root.accentCol, 1.1) : root.accentCol)
                            : Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.35)
                        Text {
                            textFormat: Text.PlainText
                            anchors.centerIn: parent
                            text: Bridge.sudoPromptBusy
                                ? (Bridge.tr.sudo_verifying || "Doğrulanıyor...")
                                : (Bridge.tr.btn_update_now || "Güncelle")
                            color: (sudoPassInput.text.length > 0 && !Bridge.sudoPromptBusy) ? root.look.inkOn(parent.color) : Bridge.textColor
                            font.pixelSize: 10 * root.s
                            font.bold: true
                        }
                        MouseArea {
                            id: sudoOkMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            enabled: sudoPassInput.text.length > 0 && !Bridge.sudoPromptBusy
                            cursorShape: Qt.PointingHandCursor
                            onClicked: sudoPassInput.accepted()
                        }
                    }
                }
            }
        }

        // 6. CONTROL CENTER MAIN VIEW (page 1 = controls, page 2 = apps and extra toggles)
        PanelLoader {
            id: ccMainCol
            anchors.horizontalCenter: parent.horizontalCenter
            y: 12 * root.s
            width: root.ccContentW
            opacity: (root.mode === "control_center" && root.subMenu === "") ? 1.0 : 0.0
            visible: (root.mode === "control_center" && root.subMenu === "") || opacity > 0.02
            enabled: root.mode === "control_center" && root.subMenu === ""
            Behavior on opacity {
                enabled: !Bridge.reduceMotion
                NumberAnimation { duration: 90; easing.type: Easing.OutQuad }
            }
            asynchronous: false
            active: enabled || opacity > 0.01
            focus: true
            onLoaded: {
                if (root.pendingCcFocus && root.activeTabId !== "calendar") root.focusCcSearch();
                Qt.callLater(pill.triggerGeoAnim);
                root.updateMask();
            }
            onImplicitHeightChanged: if (active && implicitHeight > 0) {
                Qt.callLater(pill.triggerGeoAnim);
                root.updateMask();
            }
            onActiveChanged: if (!active && root.mode !== "control_center") Bridge.trimClosedCenter()
            hostWindow: root
            panel: "ControlCenter.qml"
        }

        // 7. IN-ISLAND WI-FI MENU (Lazy-loaded)
        PanelLoader {
            id: wifiMenuLoader
            anchors.fill: parent
            anchors.margins: 12 * root.s
            active: root.mode === "control_center" && root.subMenu === "wifi"
            visible: active
            hostWindow: root
            panel: "WifiMenu.qml"
        }

        // 8. IN-ISLAND BLUETOOTH MENU (Lazy-loaded)
        PanelLoader {
            id: btMenuLoader
            anchors.fill: parent
            anchors.margins: 12 * root.s
            active: root.mode === "control_center" && root.subMenu === "bluetooth"
            visible: active
            hostWindow: root
            panel: "BluetoothMenu.qml"
        }

        PanelLoader {
            id: weatherLoader
            anchors.fill: parent
            active: root.mode === "control_center" && root.subMenu === "weather"
            visible: active
            hostWindow: root
            panel: "WeatherWidget.qml"
        }

        PanelLoader {
            id: toolsLoader
            anchors.fill: parent
            anchors.margins: 12 * root.s
            active: root.mode === "control_center" && ["tools","mixer","note","shot","picker","qr","focus","sleep","battery","sounds"].includes(root.subMenu)
            visible: active
            hostWindow: root
            panel: "ToolsMenu.qml"
        }

        // 9. IN-ISLAND AUDIO INPUT & OUTPUT DEVICES MENU (Lazy-loaded)
        PanelLoader {
            id: audioMenuLoader
            anchors.fill: parent
            anchors.margins: 12 * root.s
            active: root.mode === "control_center" && root.subMenu === "audio"
            visible: active
            hostWindow: root
            panel: "AudioMenu.qml"
        }

        // 10. IN-ISLAND DISPLAY, BRIGHTNESS, NIGHT LIGHT & THEME MENU (Lazy-loaded)
        PanelLoader {
            id: displayMenuLoader
            anchors.fill: parent
            anchors.margins: 12 * root.s
            active: root.mode === "control_center" && root.subMenu === "display"
            visible: active
            hostWindow: root
            panel: "DisplayMenu.qml"
        }

        // 11. IN-ISLAND DO NOT DISTURB MENU (Lazy-loaded)
        PanelLoader {
            id: dndMenuLoader
            anchors.fill: parent
            anchors.margins: 12 * root.s
            active: root.mode === "control_center" && root.subMenu === "dnd"
            visible: active
            hostWindow: root
            panel: "DndMenu.qml"
        }

        // 12. IN-ISLAND POWER PROFILE MENU (Lazy-loaded)
        PanelLoader {
            id: powerProfileMenuLoader
            anchors.fill: parent
            anchors.margins: 12 * root.s
            active: root.mode === "control_center" && root.subMenu === "powerprofile"
            visible: active
            hostWindow: root
            panel: "PowerProfileMenu.qml"
        }

        // 13. IN-ISLAND HOTSPOT MENU (Lazy-loaded)
        PanelLoader {
            id: hotspotMenuLoader
            anchors.fill: parent
            anchors.margins: 12 * root.s
            active: root.mode === "control_center" && root.subMenu === "hotspot"
            visible: active
            hostWindow: root
            panel: "HotspotMenu.qml"
        }

        // 14. IN-ISLAND KEEP AWAKE (CAFFEINE) MENU (Lazy-loaded)
        PanelLoader {
            id: caffeineMenuLoader
            anchors.fill: parent
            anchors.margins: 12 * root.s
            active: root.mode === "control_center" && root.subMenu === "caffeine"
            visible: active
            hostWindow: root
            panel: "CaffeineMenu.qml"
        }

        PanelLoader {
            id: widgetLoader
            anchors.fill: parent
            anchors.margins: 12 * root.s
            active: root.mode === "control_center" && root.subMenu === "widgets" && root.effectsVisible
                && !root.isSearching && Live.exposed && Live.lockKnown
            visible: active
            hostWindow: root
            panel: "WidgetMenu.qml"
            readonly property bool showing: active && visible && status === Loader.Ready
            readonly property int firstRow: showing && item ? item.firstRow : 0
            readonly property int lastRow: showing && item ? item.lastRow : 0
            onFirstRowChanged: Live.showWidgets(firstRow, lastRow)
            onLastRowChanged: Live.showWidgets(firstRow, lastRow)
            Component.onDestruction: Live.showWidgets(0, 0)
        }

        PanelLoader {
            id: clipboardLoader
            anchors.fill: parent
            anchors.margins: 12 * root.s
            active: root.mode === "control_center" && root.subMenu === "clipboard" && root.effectsVisible && Live.exposed
            visible: active
            hostWindow: root
            panel: "ClipboardMenu.qml"
        }

        PanelLoader {
            id: vpnLoader
            anchors.fill: parent
            anchors.margins: 12 * root.s
            active: root.mode === "control_center" && root.subMenu === "vpn" && root.effectsVisible && Live.exposed
            visible: active
            hostWindow: root
            panel: "VpnMenu.qml"
        }

        PanelLoader {
            id: kdeconnectLoader
            anchors.fill: parent
            anchors.margins: 12 * root.s
            active: root.mode === "control_center" && root.subMenu === "kdeconnect" && root.effectsVisible && Live.exposed
            visible: active
            hostWindow: root
            panel: "KdeConnectMenu.qml"
        }

        PanelLoader {
            id: timerMenuLoader
            anchors.fill: parent
            anchors.margins: 12 * root.s
            active: root.mode === "control_center" && root.subMenu === "timer" && root.effectsVisible && Live.exposed
            visible: active
            hostWindow: root
            panel: "TimerMenu.qml"
        }

        // 15. IN-ISLAND AIRPLANE MODE MENU (Lazy-loaded)
        PanelLoader {
            id: airplaneMenuLoader
            anchors.fill: parent
            anchors.margins: 12 * root.s
            active: root.mode === "control_center" && root.subMenu === "airplane"
            visible: active
            hostWindow: root
            panel: "AirplaneMenu.qml"
        }
    }

    function dotColor(kind) {
        return kind === "mic" ? "#ff9e37" : kind === "camera" ? "#42df89" : "#ff4958"
    }
    Item {
        id: dots
        objectName: "privacyDots"
        parent: pill
        z: 45
        visible: Live.exposed && root.effectsVisible && Live.streams.length > 0 && root.mode !== "sudo_prompt"
        width: dotRow.width + 8 * root.s
        height: (root.showingClock ? 18 : 9) * root.s
        // Keep the clock optically centered by reserving equal space on both sides.
        readonly property real offset: root.showingClock
            ? Math.min((pill.width - width) / 2 - 2 * root.s, (clockTxt.paintedWidth + width) / 2 + 2 * root.s) : 0
        x: (pill.width - width) / 2 + (Bridge.rtl ? -offset : offset)
        y: root.showingClock ? clockStack.y + clockTxt.height / 2 - height / 2 : 0
        Row {
            id: dotRow
            anchors.centerIn: parent
            spacing: 3 * root.s
            Repeater {
                model: dots.visible ? ["mic","camera","screen"].filter(k => Live.streams.some(c => c.kind === k)) : []
                Rectangle {
                    required property string modelData
                    width: (root.showingClock ? 6 : 4) * root.s
                    height: width
                    radius: width/2
                    color: root.dotColor(modelData)
                    Accessible.name: Bridge.tr["live_" + modelData]
                }
            }
        }
        MouseArea {
            anchors.fill: parent
            hoverEnabled: true
            onContainsMouseChanged: if (cards.item) {
                cards.item.overDots = containsMouse
                if (containsMouse) cards.item.privacyOpen = true
            }
            onClicked: if (cards.item) cards.item.privacyOpen = true
        }
    }
    PanelLoader {
        id: cards
        z: 44
        active: Live.exposed && root.effectsVisible && !root.isSearching && root.mode !== "sudo_prompt"
            && (Live.streams.length > 0 || !!Live.device.id || Live.commands.length > 0 || root.hasLocalCards || Links.showing || !!Links.notice)
        hostWindow: root
        panel: "ActivityCards.qml"
        anchors.horizontalCenter: pill.horizontalCenter
        y: pill.y + pill.height + (root.expBackCount ? root.expBackCount * 12 * root.s + 6 : 0) +
            (root.showFloatingOsd ? 40 * root.s : 0) + 5 * root.s
        onActiveChanged: root.updateMask()
        onHeightChanged: root.updateMask()
        onYChanged: if (active) root.updateMask()
        onWidthChanged: root.updateMask()
    }

    DropArea {
        id: shelfDrop
        z: 48
        enabled: Live.exposed && root.effectsVisible && !root.isSearching && root.mode !== "sudo_prompt"
        anchors.horizontalCenter: pill.horizontalCenter
        y: pill.y
        width: Math.max(pill.width, shelfLoader.active ? shelfLoader.width : 0)
        height: shelfLoader.active ? shelfLoader.y + shelfLoader.height - y : pill.height
        function imageType(event) {
            if (event.formats.indexOf("image/png") >= 0) return "image/png"
            if (event.formats.indexOf("image/jpeg") >= 0) return "image/jpeg"
            return ""
        }
        function canDrop(event) {
            return !Shelf.busy && Live.lockKnown && (event.supportedActions & Qt.CopyAction) !== 0
                && (event.hasUrls || event.hasText || !!imageType(event))
        }
        onEntered: drag => {
            if (canDrop(drag)) drag.accept(Qt.CopyAction)
            else drag.accepted = false
        }
        onDropped: drop => {
            if (!canDrop(drop)) { drop.accepted = false; return }
            const format = imageType(drop)
            if (drop.hasUrls && drop.urls.some(url => String(url).startsWith("file:"))) Shelf.add(drop.urls)
            else if (format) Shelf.addImage(drop.getDataAsArrayBuffer(format))
            else if (drop.hasText) Shelf.addText(drop.text)
            else { drop.accepted = false; return }
            root.shelfRequested = false
            drop.accept(Qt.CopyAction)
        }
    }
    PanelLoader {
        id: shelfLoader
        z: 47
        anchors.horizontalCenter: pill.horizontalCenter
        y: cards.y + (cards.active && cards.height ? cards.height + 5 * root.s : 0)
        active: shelfDrop.enabled && (root.shelfRequested || shelfDrop.containsDrag || Shelf.names.length > 0)
        hostWindow: root
        panel: "ShelfPanel.qml"
        onActiveChanged: root.updateMask()
        onHeightChanged: root.updateMask()
        onWidthChanged: root.updateMask()
        onYChanged: if (active) root.updateMask()
    }

    // FLOATING SECONDARY OSD PILL (Shown below pill when Notification or Expanded Media Player is active -> zero overlap!)
    Loader {
        id: floatingOsdPill
        z: 30
        anchors.horizontalCenter: pill.horizontalCenter
        y: pill.y + pill.height + (root.expBackCount > 0 ? root.expBackCount * 12 * root.s + 6 : 0) + 6 * root.s
        width: 188 * root.s
        height: 30 * root.s
        opacity: root.showFloatingOsd ? 1.0 : 0.0
        visible: opacity > 0.01
        transform: Translate {
            y: root.showFloatingOsd ? 0 : -6 * root.s
            Behavior on y {
                enabled: !Bridge.reduceMotion
                NumberAnimation { duration: 150; easing.type: Easing.OutCubic }
            }
        }
        Behavior on opacity {
            enabled: !Bridge.reduceMotion
            NumberAnimation { duration: 150; easing.type: Easing.OutCubic }
        }
        asynchronous: false
        active: root.showFloatingOsd || opacity > 0.01
        sourceComponent: Rectangle {
            id: fltOsdBox
            radius: root.look.win10 ? 0 : height / 2
            color: root.glassActive ? "transparent" : Qt.rgba(Bridge.bgColor.r, Bridge.bgColor.g, Bridge.bgColor.b, Bridge.bgOpacity)
            Loader {
                anchors.fill: parent
                readonly property var shell: root
                readonly property var observer: null
                readonly property real rounding: fltOsdBox.radius
                active: root.glassActive && fltOsdBox.visible
                source: active ? "LiquidGlass.qml" : ""
            }
            border.width: root.glassActive ? 0 : 1
            border.color: Qt.rgba(1, 1, 1, 0.15)
            clip: true

            readonly property bool isFill: Bridge.osdStyle === "fill"
            readonly property bool isCharging: Bridge.sliderIcon === "charging"
            readonly property bool adjustable: Bridge.sliderIcon === "volume" || Bridge.sliderIcon === "volume-low" || Bridge.sliderIcon === "mute" || Bridge.sliderIcon === "brightness"
            readonly property color barCol: {
                if (Bridge.sliderIcon === "mute") return "#f43f5e";
                if (Bridge.sliderIcon === "charging") return "#22c55e";
                if (Bridge.sliderIcon === "battery") return Bridge.sliderPct <= 20 ? "#f59e0b" : root.accentCol;
                if (Bridge.sliderIcon === "brightness") return "#fbbf24";
                return root.accentCol;
            }
            property bool dragging: false
            property bool settled: false
            property real targetFrac: Math.max(0.0, Math.min(1.0, Bridge.sliderPct / 100.0))
            property real chargeSweepFrac: targetFrac
            property real chargeWaveProg: 0.0

            function startChargeEntrance() {
                fltChargeFillAnim.stop();
                if (isCharging && !Bridge.reduceMotion) {
                    fltChargeFillAnim.from = Math.max(0.0, targetFrac - 0.42);
                    fltChargeFillAnim.to = targetFrac;
                    fltChargeFillAnim.start();
                } else {
                    chargeSweepFrac = targetFrac;
                }
            }

            Component.onCompleted: {
                startChargeEntrance();
                Qt.callLater(function() { fltOsdBox.settled = true; });
            }
            onIsChargingChanged: startChargeEntrance()
            onTargetFracChanged: if (!fltChargeFillAnim.running) chargeSweepFrac = targetFrac

            NumberAnimation {
                id: fltChargeFillAnim
                target: fltOsdBox
                property: "chargeSweepFrac"
                duration: 540
                easing.type: Easing.OutCubic
            }

            NumberAnimation {
                target: fltOsdBox
                property: "chargeWaveProg"
                from: 0.0
                to: 1.0
                duration: 1150
                easing.type: Easing.InOutSine
                loops: Animation.Infinite
                running: fltOsdBox.visible && root.showFloatingOsd && fltOsdBox.isCharging && root.glowAllowed
            }

            property real animFrac: isCharging ? chargeSweepFrac : targetFrac
            Behavior on animFrac {
                enabled: !Bridge.reduceMotion && !fltOsdBox.dragging && fltOsdBox.settled && !fltOsdBox.isCharging
                NumberAnimation { duration: 100; easing.type: Easing.OutCubic }
            }

            // Full-Island Fill backdrop (exact capsule-clipped Canvas -> zero corner overflow at 0..15%!)
            Canvas {
                id: fltOsdFillCanvas
                transform: Scale { origin.x: fltOsdFillCanvas.width / 2; xScale: Bridge.rtl ? -1 : 1 }
                anchors.fill: parent
                anchors.margins: 1
                visible: fltOsdBox.isFill
                antialiasing: true
                property real frac: fltOsdBox.animFrac
                property color col: fltOsdBox.barCol
                property real rad: Math.max(1, fltOsdBox.radius - 1)
                property real wave: fltOsdBox.chargeWaveProg
                property bool charging: fltOsdBox.isCharging
                onFracChanged: if (visible) requestPaint()
                onColChanged: if (visible) requestPaint()
                onRadChanged: if (visible) requestPaint()
                onWaveChanged: if (visible && charging) requestPaint()
                onChargingChanged: if (visible) requestPaint()
                onWidthChanged: if (visible) requestPaint()
                onHeightChanged: if (visible) requestPaint()
                onVisibleChanged: if (visible) requestPaint()
                Component.onCompleted: if (visible) requestPaint()
                onPaint: {
                    var ctx = getContext("2d");
                    ctx.clearRect(0, 0, width, height);
                    if (frac <= 0.002 || width <= 2 || height <= 2) return;
                    var r = Math.min(rad, height * 0.5, width * 0.5);
                    var fillW = Math.max(0, Math.min(width, width * frac));

                    ctx.save();
                    ctx.beginPath();
                    ctx.moveTo(r, 0);
                    ctx.lineTo(width - r, 0);
                    ctx.arcTo(width, 0, width, r, r);
                    ctx.lineTo(width, height - r);
                    ctx.arcTo(width, height, width - r, height, r);
                    ctx.lineTo(r, height);
                    ctx.arcTo(0, height, 0, height - r, r);
                    ctx.lineTo(0, r);
                    ctx.arcTo(0, 0, r, 0, r);
                    ctx.closePath();
                    ctx.clip();

                    var grad = ctx.createLinearGradient(0, 0, width, 0);
                    grad.addColorStop(0.0, Qt.darker(col, 1.14));
                    grad.addColorStop(1.0, col);
                    ctx.fillStyle = grad;
                    ctx.fillRect(0, 0, fillW, height);

                    if (charging && fillW > 6) {
                        var wx = (wave * 1.4 - 0.2) * fillW;
                        var sw = Math.max(18 * root.s, fillW * 0.34);
                        var wGrad = ctx.createLinearGradient(wx - sw, 0, wx + sw, 0);
                        wGrad.addColorStop(0.0, Qt.rgba(1, 1, 1, 0.0));
                        wGrad.addColorStop(0.5, Qt.rgba(1, 1, 1, 0.40));
                        wGrad.addColorStop(1.0, Qt.rgba(1, 1, 1, 0.0));
                        ctx.fillStyle = wGrad;
                        ctx.fillRect(0, 0, fillW, height);
                    }

                    if (frac > 0.02 && frac < 0.99) {
                        var edgeGrad = ctx.createLinearGradient(Math.max(0, fillW - 6 * root.s), 0, fillW, 0);
                        edgeGrad.addColorStop(0.0, Qt.rgba(1, 1, 1, 0.0));
                        edgeGrad.addColorStop(1.0, Qt.rgba(1, 1, 1, 0.28));
                        ctx.fillStyle = edgeGrad;
                        ctx.fillRect(Math.max(0, fillW - 6 * root.s), 0, Math.min(fillW, 6 * root.s), height);
                    }
                    ctx.restore();
                }
            }

            Item {
                id: fltInner
                anchors.fill: parent
                anchors.leftMargin: 12 * root.s
                anchors.rightMargin: 12 * root.s

                SysIcon {
                    hostWindow: root
                    id: fltIcon
                    kind: Bridge.sliderIcon
                    iconColor: fltOsdBox.isFill
                        ? (Bridge.sliderIcon === "mute" ? "#ffffff" : (fltOsdBox.animFrac > 0.14 ? root.look.inkOn(fltOsdBox.barCol) : fltOsdBox.barCol))
                        : fltOsdBox.barCol
                    Behavior on iconColor { enabled: !Bridge.reduceMotion; ColorAnimation { duration: 90 } }
                    width: 14 * root.s
                    height: 14 * root.s
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                }

                Text {
                    textFormat: Text.PlainText
                    id: fltText
                    text: Bridge.sliderIcon === "mute" ? Bridge.sliderText : root.percent(Bridge.sliderPct)
                    color: fltOsdBox.isFill
                        ? (Bridge.sliderIcon === "mute" ? "#ffffff" : (fltOsdBox.animFrac > 0.78 ? root.look.inkOn(fltOsdBox.barCol) : Bridge.textColor))
                        : Bridge.textColor
                    Behavior on color { enabled: !Bridge.reduceMotion; ColorAnimation { duration: 90 } }
                    font.pixelSize: 10.5 * root.s
                    font.bold: true
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    horizontalAlignment: Text.AlignRight
                }

                Rectangle {
                    id: fltTrack
                    visible: !fltOsdBox.isFill
                    anchors.left: fltIcon.right
                    anchors.right: fltText.left
                    anchors.leftMargin: 8 * root.s
                    anchors.rightMargin: 8 * root.s
                    anchors.verticalCenter: parent.verticalCenter
                    height: (fltMouse.containsMouse || fltOsdBox.dragging) ? 6.5 * root.s : 5 * root.s
                    Behavior on height { enabled: !Bridge.reduceMotion; NumberAnimation { duration: 100; easing.type: Easing.OutCubic } }
                    radius: root.look.win10 ? 0 : height / 2
                    color: Qt.rgba(1, 1, 1, 0.18)
                    clip: true

                    Rectangle {
                        anchors.left: parent.left
                        width: parent.width * fltOsdBox.animFrac
                        height: parent.height
                        radius: parent.radius
                        color: fltOsdBox.barCol
                    }
                }
            }

            MouseArea {
                id: fltMouse
                anchors.fill: parent
                enabled: fltOsdBox.adjustable
                hoverEnabled: true
                preventStealing: true
                cursorShape: Qt.PointingHandCursor
                function applyX(mx) {
                    var ratio;
                    if (fltOsdBox.isFill) {
                        ratio = mx / Math.max(1, width);
                    } else {
                        var left = fltInner.x + fltTrack.x;
                        var span = Math.max(1, fltTrack.width);
                        ratio = (mx - left) / span;
                    }
                    var pct = root.sliderPercent(ratio);
                    Bridge.setOsdSliderValue(pct);
                }
                onPressed: function(mouse) {
                    fltOsdBox.dragging = true;
                    applyX(mouse.x);
                }
                onPositionChanged: function(mouse) {
                    if (pressed) applyX(mouse.x);
                }
                onReleased: fltOsdBox.dragging = false
                onCanceled: fltOsdBox.dragging = false
                onWheel: function(wheel) {
                    var step = wheel.angleDelta.y > 0 ? 4 : -4;
                    Bridge.setOsdSliderValue(Bridge.sliderPct + step);
                    wheel.accepted = true;
                }
            }
        }
    }

    // NOTIFICATION LIGHT — EDGE EFFECTS OVERLAY (Lazy-loaded only while glowing -> 0 Canvas objects in idle!)
    PanelLoader {
        z: 25
        active: root.edgeGlowActive
        hostWindow: root
        panel: "EdgeGlow.qml"
    }
}
