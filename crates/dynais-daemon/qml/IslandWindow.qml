import QtQuick
import QtQuick.Window

Window {
    id: root
    readonly property alias islandPill: pill
    readonly property alias tilePopAnimation: iconPopAnim
    width: Math.max(520, Math.ceil(420 * root.s))
    height: Math.max(540, Math.ceil(480 * root.s))
    visible: true
    color: "transparent"
    LayoutMirroring.enabled: Bridge.rtl
    LayoutMirroring.childrenInherit: true

    // Mouse coordinates and Canvas drawing stay physical under LayoutMirroring.
    function sliderPercent(ratio) {
        return Math.round(100 * Math.max(0, Math.min(1, Bridge.rtl ? 1 - ratio : ratio)));
    }
    flags: Qt.FramelessWindowHint

    readonly property color accentCol: Bridge.accentColor
    readonly property bool effectsVisible: !root.fsMasked && !root.gameCursorBlocked && root.mode !== "hidden"
    property real s: Bridge.scaleFactor
    property string mode: Bridge.mode === "hidden" && root.isSearching ? "idle" : Bridge.mode
    property string subMenu: Bridge.ccSubMenu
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
    property bool isActivePopup: mode === "slider" || mode === "notification" || mode === "sudo_prompt" || mode === "media_expanded" || mode === "control_center" || isSearching
    readonly property bool fsMasked: root.gameCursorBlocked || (root.fsHidden && !root.fsPeek && !root.cursorPeek && !root.isActivePopup)
    onFsMaskedChanged: updateMask()
    readonly property real compactBubbleSz: Math.max(26, Bridge.idleHeight + 2) * root.s
    readonly property bool compactUpdate: mode === "media_compact" && Bridge.primaryTaskKind === "update"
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
        if (kind === "transfer" || kind === "update") return kind;
        return task.isClock ? "clock" : "music";
    }
    property bool hasSecondTask: (root.mode === "media_compact" || root.mode === "notification")
        && !hoverHandler.hovered
        && Bridge.secondaryTasks.length > 0
        && !root.isSearching
        && !root.ccEditMode
    property bool showBehindStack: (root.mode === "media_expanded" || (root.mode === "media_compact" && hoverHandler.hovered))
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
            if (Bridge.reduceMotion || Bridge.dndGlowEffect === "none") return;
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
            if (tabId && tabId !== "") {
                root.ccPage = root.tabIndexOf(tabId);
            }
        }
        function onSearchChanged() {
            if (islandSearchInput.text !== Bridge.searchQuery) {
                islandSearchInput.text = Bridge.searchQuery;
                islandSearchInput.cursorPosition = islandSearchInput.text.length;
            }
        }
    }

    readonly property bool explicitSearchFocus: Bridge.searchFocusAllowed && !Bridge.fullscreenActive &&
        !root.gamePointerGrabbed && root.mode !== "control_center"
    onExplicitSearchFocusChanged: {
        if (explicitSearchFocus) {
            Bridge.requestWindowActivate();
            islandSearchInput.forceActiveFocus();
            islandSearchInput.cursorPosition = islandSearchInput.text.length;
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

    function formatClockStr() {
        var d = new Date();
        var h = d.getHours();
        var m = d.getMinutes();
        var mStr = m < 10 ? ("0" + m) : ("" + m);
        if (Bridge.clock24h) {
            var hStr = h < 10 ? ("0" + h) : ("" + h);
            return hStr + ":" + mStr;
        } else {
            var ap = h >= 12 ? "PM" : "AM";
            var h12 = h % 12;
            if (h12 === 0) h12 = 12;
            return h12 + ":" + mStr + " " + ap;
        }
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

    readonly property real ccContentW: Math.max((root.activeTabId === "calendar" || root.activeTabId === "tasks" || root.ccEditMode) ? 396 : 340, Bridge.searchWidth + 24) * s - 24 * s

    property real targetW: {
        if (mode === "hidden") return 28 * s;
        if (root.isSearching && mode !== "control_center") return Bridge.searchWidth * s;
        if (mode === "idle") return Bridge.idleWidth * s;
        if (root.compactUpdate) return Math.max(214, Bridge.idleWidth + 52) * s;
        if (mode === "media_compact") {
            if (Bridge.primaryTaskKind === "media" || root.progressInFront) {
                return Math.max(142, Bridge.idleWidth + 52) * s;
            }
            return Math.max(106, Bridge.idleWidth + 16) * s;
        }
        if (mode === "media_expanded") return 296 * s;
        if (mode === "slider") return 188 * s;
        if (mode === "notification") return (Bridge.notifActions.length > 0 ? 300 : 276) * s;
        if (mode === "sudo_prompt") return 312 * s;
        if (mode === "control_center") {
            if (root.subMenu === "display") return Math.max(380, Bridge.searchWidth + 24) * s;
            return Math.max((root.activeTabId === "calendar" || root.activeTabId === "tasks" || root.ccEditMode) ? 396 : 340, Bridge.searchWidth + 24) * s;
        }
        return Bridge.idleWidth * s;
    }

    property real targetH: {
        if (mode === "hidden") return 6 * s;
        if (root.isSearching && mode !== "control_center") {
            var resCnt = Bridge.searchResults.length;
            var sh = resCnt > 0 ? (44 + resCnt * 36) : 34;
            if (root.ctxSearchIdx >= 0 && root.ctxSearchActions.length > 0) {
                sh += (root.ctxSearchActions.length * 28 + 32);
            }
            return sh * s;
        }
        if (mode === "idle") return Bridge.idleHeight * s;
        if (root.compactUpdate) return Math.max(42, Bridge.idleHeight + 2) * s;
        if (mode === "media_compact") return Math.max(26, Bridge.idleHeight + 2) * s;
        if (mode === "media_expanded") return 78 * s;
        if (mode === "slider") return 30 * s;
        if (mode === "notification") return (Bridge.notifActions.length > 0 ? 74 : 48) * s;
        if (mode === "sudo_prompt") return (Bridge.sudoPromptError !== "" ? 124 : 106) * s;
        if (mode === "control_center") {
            if (root.subMenu === "wifi") {
                if (Bridge.wifiPasswordSsid !== "" && wifiMenuLoader.item)
                    return wifiMenuLoader.item.implicitHeight + 2 * wifiMenuLoader.anchors.margins;
                return 230 * s;
            }
            if (root.subMenu === "bluetooth") {
                return (root.btSettingsOpen ? 266 : 230) * s;
            }
            if (root.subMenu === "audio") {
                return 276 * s;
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
            return ccMainCol.implicitHeight + 24 * s;
        }
        return Bridge.idleHeight * s;
    }

    property real targetR: {
        if (mode === "hidden") return 3 * s;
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
        var effW = Math.max(pill.width, root.targetW);
        var effH = Math.max(pill.height, root.targetH);
        var left = Math.round((root.width - effW) / 2 + root.centerOffset);
        var px = Math.round(pill.x);
        var x0 = Math.min(left, px);
        var extraW = root.secCount > 0 ? Math.round(secHoverHandler.hovered ? root.secExpandedW : root.secTotalW) : 0;
        var extraH = root.expBackCount > 0 ? Math.round(root.expBackCount * 12 * root.s + 6) : 0;
        var osdH = root.showFloatingOsd ? Math.round(40 * root.s) : 0;
        var glowPad = root.edgeGlowActive ? Math.ceil((6 + Math.max(1, Math.min(10, Bridge.dndGlowThickness || 3)) * 1.4) * root.s) : 0;
        var rx = Math.max(0, x0 - glowPad);
        var leftAdded = x0 - rx;
        var rw = Math.min(root.width - rx, Math.round(effW + extraW + Math.abs(left - px) + 8 + leftAdded + glowPad));
        var rh = Math.min(root.height, Math.round(pill.y + effH + extraH + osdH + 8 + glowPad));
        Bridge.setInputRegion(rx, 0, rw, rh);
    }

    // Apple Dynamic Island Stacked Secondary Task Bubbles (queued one behind another with depth; fans out smoothly on hover!)
    property int secCount: root.hasSecondTask ? Math.min(5, Bridge.secondaryTasks.length) : 0
    property int expBackCount: root.showBehindStack ? Math.min(4, Bridge.expandedBackTasks.length) : 0
    property real secPeekStep: 9 * s
    property real secGap: 4 * s
    property real secTotalW: secCount > 0 ? (7 * s + root.compactBubbleSz + (secCount - 1) * secPeekStep) : 0
    property real secExpandedW: secCount > 0 ? (7 * s + secCount * root.compactBubbleSz + (secCount - 1) * secGap) : 0
    property real centerOffset: -Math.round(secTotalW / 2)
    Behavior on centerOffset {
        enabled: !Bridge.reduceMotion
        NumberAnimation { duration: Math.max(130, Math.round(Bridge.animDuration * 0.85)); easing.type: Easing.OutQuart }
    }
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
            enabled: root.mode !== "slider" && !(root.mode === "control_center" && (root.subMenu !== "" || root.notifMutedOpen || root.activeTabId === "tasks" || root.activeTabId === "notifications"))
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
                color: Qt.darker(Bridge.bgColor, 1.18 + index * 0.14)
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
                        anchors.verticalCenter: parent.verticalCenter
                        text: modelData.label || ""
                        color: "#94a3b8"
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
            enabled: root.mode !== "slider" && !(root.mode === "control_center" && (root.subMenu !== "" || root.notifMutedOpen || root.activeTabId === "tasks" || root.activeTabId === "notifications"))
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
                radius: height / 2
                x: fanned ? (index * (secRow.height + root.secGap)) : (index * root.secPeekStep)
                anchors.verticalCenter: parent.verticalCenter
                z: 50 - index
                scale: fanned ? 1.0 : Math.max(0.72, 1.0 - index * 0.09)
                opacity: fanned ? 1.0 : Math.max(0.76, 1.0 - index * 0.08)
                color: index === 0 ? Bridge.bgColor : Qt.darker(Bridge.bgColor, 1.12 + index * 0.08)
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
        z: 20
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.horizontalCenterOffset: root.centerOffset
        y: Bridge.screenTopInset > 0 ? Math.min(4, Bridge.marginTop) : Bridge.marginTop
        property real animW: root.targetW
        property real animH: root.targetH
        property real animR: root.targetR
        property bool _geoInit: false

        width: animW
        height: animH
        scale: (root.mode === "media_expanded" || root.mode === "media_compact") ? root.pillSwitchBounce : 1.0
        radius: Math.max(2, Math.min(height * 0.5, width * 0.5, animR))
        color: Bridge.bgColor
        opacity: (root.mode === "hidden" || root.fsMasked) ? 0.0 : Bridge.bgOpacity
        border.width: 1
        border.color: root.mode === "idle" && !root.isSearching ? Qt.rgba(1, 1, 1, 0.14) : Qt.rgba(1, 1, 1, 0.22)
        clip: true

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
            enabled: !root.fsMasked
            onHoveredChanged: {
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
            enabled: root.mode !== "slider" && !(root.mode === "control_center" && (root.subMenu !== "" || root.notifMutedOpen || root.activeTabId === "tasks" || root.activeTabId === "notifications"))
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

        Loader {
            id: progressBackdrop
            anchors.fill: parent
            anchors.margins: 1
            active: root.effectsVisible && !!Bridge.progressTask.kind
                && ((root.mode !== "control_center" && Bridge.progressEffect !== "none")
                    || Bridge.progressEdgeEffect !== "none")
            sourceComponent: ProgressBackground { hostWindow: root; }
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
                    radius: 9 * root.s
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
                        if (event.key === Qt.Key_Escape) {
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
                                Bridge.executeSearchResult(Bridge.searchResults[idx].cmd);
                            }
                            event.accepted = true;
                        }
                    }
                }
            }

            Loader {
                width: parent.width
                visible: active
                asynchronous: false
                active: root.mode !== "control_center" && root.isSearching && Bridge.searchResults.length > 0
                sourceComponent: SearchResultsList {
                    hostWindow: root
                }
            }
        }

        // 1. IDLE VIEW (Hidden immediately as soon as the user starts typing!)
        Row {
            anchors.centerIn: parent
            opacity: (root.mode === "idle" && !root.isSearching) ? 1.0 : 0.0
            visible: (root.mode === "idle" && !root.isSearching) || opacity > 0.02
            Behavior on opacity {
                enabled: !Bridge.reduceMotion
                NumberAnimation { duration: 95; easing.type: Easing.OutQuad }
            }

            Text {
                id: clockTxt
                text: root.formatClockStr()
                color: Bridge.textColor
                font.family: root.activeClockFont !== "" ? root.activeClockFont : root.defaultFontFamily
                font.pixelSize: Bridge.fontSize * root.s
                font.bold: true
                anchors.verticalCenter: parent.verticalCenter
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

        Loader {
            anchors.fill: parent
            active: root.progressInFront && root.effectsVisible && !root.isSearching
                && (root.mode === "media_compact" || root.mode === "media_expanded")
            opacity: root.taskSwitchOpacity
            sourceComponent: ProgressCard { hostWindow: root; }
        }

        // 2. COMPACT MEDIA VIEW (Hidden when typing in search!)
        Item {
            id: cmpTaskStage
            readonly property bool showPlayer: Bridge.primaryTaskKind === "media"
            anchors.centerIn: parent
            width: Math.max(106, Bridge.primaryTaskKind === "media" ? Math.max(142, Bridge.idleWidth + 52) : Math.max(106, Bridge.idleWidth + 16)) * root.s - 18 * root.s
            height: root.compactBubbleSz
            property real cmpFade: (root.mode === "media_compact" && !root.isSearching) ? 1.0 : 0.0
            Behavior on cmpFade {
                enabled: !Bridge.reduceMotion
                NumberAnimation { duration: 100; easing.type: Easing.OutQuad }
            }
            opacity: cmpFade * (root.mode === "media_compact" ? root.taskSwitchOpacity : 1.0)
            visible: !root.progressInFront && ((root.mode === "media_compact" && !root.isSearching) || cmpFade > 0.02)
            enabled: root.mode === "media_compact" && !root.isSearching
            transform: Translate {
                y: root.mode === "media_compact" ? (root.taskSwitchOffset * 0.42) : 0
            }

            Item {
                id: cmpAppIconBox
                visible: cmpTaskStage.showPlayer
                width: 15 * root.s
                height: 15 * root.s
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter

                Image {
                    id: cmpAppImg
                    anchors.fill: parent
                    source: Bridge.playerIconUrl
                    asynchronous: true
                    sourceSize: Qt.size(Math.max(1, Math.ceil(width * Screen.devicePixelRatio)),
                                        Math.max(1, Math.ceil(height * Screen.devicePixelRatio)))
                    fillMode: Image.PreserveAspectFit
                    smooth: true
                    visible: status === Image.Ready
                }

                SysIcon {
                    hostWindow: root
                    anchors.fill: parent
                    kind: "music"
                    iconColor: root.accentCol
                    visible: cmpAppImg.status !== Image.Ready
                }
            }

            // When primaryTaskKind === "clock": shows centered Clock; when swapped to "media": shows Track Title!
            MarqueeText {
                hostWindow: root
                text: Bridge.primaryTaskKind === "clock" ? clockTxt.text : Bridge.trackTitle
                color: Bridge.textColor
                fontFamily: (Bridge.primaryTaskKind === "clock" && root.activeClockFont !== "") ? root.activeClockFont : root.defaultFontFamily
                fontPixelSize: Bridge.fontSize * root.s
                fontBold: true
                horizontalAlignment: Bridge.primaryTaskKind === "clock" ? Text.AlignHCenter : Text.AlignLeft
                anchors.left: cmpTaskStage.showPlayer ? cmpAppIconBox.right : parent.left
                anchors.right: cmpTaskStage.showPlayer ? cmpEqBars.left : parent.right
                anchors.leftMargin: cmpTaskStage.showPlayer ? 6 * root.s : 0
                anchors.rightMargin: anchors.leftMargin
                anchors.verticalCenter: parent.verticalCenter
            }

            Item {
                id: cmpEqBars
                visible: cmpTaskStage.showPlayer
                width: Math.min(52, 8 + Bridge.visualizerBars * 2) * root.s
                height: 14 * root.s
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                readonly property bool live: visible && root.effectsVisible && !Bridge.reduceMotion && Bridge.isPlaying && root.mode === "media_compact" && !root.isSearching && (!root.fsHidden || root.fsPeek || Bridge.cursorPeek)
                property real phase: 0
                NumberAnimation on phase {
                    running: cmpEqBars.live
                    from: 0; to: Math.PI * 2; duration: 1200
                    loops: Animation.Infinite
                }
                Repeater {
                    model: cmpEqBars.visible ? Bridge.visualizerBars : 0
                    Rectangle {
                        required property int index
                        readonly property real step: cmpEqBars.width / Bridge.visualizerBars
                        x: index * step
                        width: step * 0.7
                        height: (Bridge.isPlaying ? 8 + 5 * Math.sin(index * 1.8 + cmpEqBars.phase * (2 + index % 3)) : 4) * root.s
                        radius: width / 2
                        color: root.accentCol
                        anchors.verticalCenter: parent.verticalCenter
                    }
                }
            }
        }

        // 3. EXPANDED MEDIA & CLOCK VIEW (seek bar + wheel task cycling + stacked cards behind island!)
        Loader {
            anchors.centerIn: parent
            width: 296 * root.s
            height: 78 * root.s
            opacity: (root.mode === "media_expanded" && !root.isSearching) ? 1.0 : 0.0
            visible: !root.progressInFront && ((root.mode === "media_expanded" && !root.isSearching) || opacity > 0.02)
            enabled: root.mode === "media_expanded" && !root.isSearching
            Behavior on opacity {
                enabled: !Bridge.reduceMotion
                NumberAnimation { duration: 95; easing.type: Easing.OutQuad }
            }
            asynchronous: false
            active: !root.progressInFront && (enabled || opacity > 0.01)
            sourceComponent: Item {

                MediaBgEffect {
                    hostWindow: root
                    cornerRadius: pill.radius
                    visible: !Bridge.expandedShowClock && !progressBackdrop.active
                }

                MouseArea {
                    anchors.fill: parent
                    acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
                    onClicked: function(mouse) {
                        if (mouse.button === Qt.RightButton) {
                            Bridge.openGuiSettings();
                        } else if (mouse.button === Qt.MiddleButton) {
                            Bridge.mediaPlayPause();
                        } else {
                            Bridge.onPillClicked();
                        }
                    }
                }

                Item {
                    id: expTaskStage
                    anchors.fill: parent
                    opacity: root.taskSwitchOpacity
                    transform: [
                        Scale {
                            origin.x: expTaskStage.width * 0.5
                            origin.y: expTaskStage.height * 0.5
                            xScale: root.taskSwitchScale
                            yScale: root.taskSwitchScale
                        },
                        Translate {
                            y: root.taskSwitchOffset
                        }
                    ]

                // Expanded Clock & Date Card (Shown when user cycles to the Clock task via Mouse Wheel!)
                Item {
                    anchors.fill: parent
                    anchors.margins: 12 * root.s
                    visible: Bridge.expandedShowClock

                    Row {
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 10 * root.s

                        Rectangle {
                            width: 38 * root.s
                            height: 38 * root.s
                            radius: 19 * root.s
                            color: Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.18)
                            anchors.verticalCenter: parent.verticalCenter

                            SysIcon {
                                hostWindow: root
                                anchors.centerIn: parent
                                kind: "clock"
                                iconColor: root.accentCol
                                width: 19 * root.s
                                height: 19 * root.s
                            }
                        }

                        Column {
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 2 * root.s

                            Text {
                                text: clockTxt.text
                                color: Bridge.textColor
                                font.family: root.activeClockFont !== "" ? root.activeClockFont : root.defaultFontFamily
                                font.pixelSize: (Bridge.fontSize + 7) * root.s
                                font.bold: true
                            }

                            Text {
                                text: Bridge.todayDateStr
                                color: "#cbd5e1"
                                font.pixelSize: 10 * root.s
                                font.bold: true
                            }
                        }
                    }

                    Text {
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        text: Bridge.compactStatusText
                        color: "#94a3b8"
                        font.pixelSize: 8.8 * root.s
                        font.bold: true
                        visible: Bridge.hasSystemStats
                    }
                }

                Item {
                    anchors.fill: parent
                    anchors.margins: 10 * root.s
                    visible: !Bridge.expandedShowClock

                    Item {
                        id: expTop
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        height: 38 * root.s

                        MediaCover {
                            hostWindow: root
                            id: expArtBox
                            width: 38 * root.s
                            height: width
                            anchors.left: parent.left
                            anchors.leftMargin: 5 * root.s
                            anchors.verticalCenter: parent.verticalCenter
                            artInset: 1
                            fallbackIconSize: 18 * root.s
                        }

                        Row {
                            id: expBtnRow
                            spacing: 5 * root.s
                            anchors.right: parent.right
                            anchors.rightMargin: 5 * root.s
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.verticalCenterOffset: 3 * root.s

                            Rectangle {
                                width: 24 * root.s; height: 24 * root.s; radius: 12 * root.s
                                color: Qt.rgba(0, 0, 0, 0.35)
                                border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.16)
                                MediaIcon {  hostWindow: root; kind: "prev"; iconColor: Bridge.textColor; width: 11 * root.s; height: 11 * root.s }
                                MouseArea { anchors.fill: parent; onClicked: Bridge.mediaPrev() }
                            }
                            Rectangle {
                                width: 26 * root.s; height: 26 * root.s; radius: 13 * root.s
                                color: root.mediaColor1
                                MediaIcon {  hostWindow: root; kind: Bridge.isPlaying ? "pause" : "play"; iconColor: "#0d0e13"; width: 12 * root.s; height: 12 * root.s }
                                MouseArea { anchors.fill: parent; onClicked: Bridge.mediaPlayPause() }
                            }
                            Rectangle {
                                width: 24 * root.s; height: 24 * root.s; radius: 12 * root.s
                                color: Qt.rgba(0, 0, 0, 0.35)
                                border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.16)
                                MediaIcon {  hostWindow: root; kind: "next"; iconColor: Bridge.textColor; width: 11 * root.s; height: 11 * root.s }
                                MouseArea { anchors.fill: parent; onClicked: Bridge.mediaNext() }
                            }
                        }

                        Column {
                            anchors.left: expArtBox.right
                            anchors.right: expBtnRow.left
                            anchors.leftMargin: 8 * root.s
                            anchors.rightMargin: 8 * root.s
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 2 * root.s

                            MarqueeText {
                                hostWindow: root
                                text: Bridge.trackTitle || "Medya"
                                color: Bridge.textColor
                                fontPixelSize: (Bridge.fontSize + 1) * root.s
                                fontBold: true
                                width: parent.width
                            }

                            MarqueeText {
                                hostWindow: root
                                text: Bridge.trackArtist
                                color: "#cbd5e1"
                                fontPixelSize: Math.max(9, Bridge.fontSize - 1) * root.s
                                width: parent.width
                            }
                        }
                    }

                    MediaSeekBar {
                        hostWindow: root
                        anchors.bottom: parent.bottom
                        visible: Bridge.trackLenSec > 0
                    }
                }
                }
            }
        }

        // 4. SLIDER VIEW (Classic bar OR Full-Island Fill + interactive mouse drag/click/wheel + charging fill animation)
        Item {
            id: mainOsdSlider
            anchors.fill: parent
            visible: root.mode === "slider"
            readonly property bool isFill: Bridge.osdStyle === "fill"
            readonly property bool isCharging: Bridge.sliderIcon === "charging"
            readonly property bool isBattery: Bridge.sliderIcon === "battery" || isCharging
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
            property real chargeSweepFrac: 1.0
            property real chargeWaveProg: 0.0

            function startChargeEntrance() {
                chargeFillAnim.stop();
                if (visible && isCharging && !Bridge.reduceMotion) {
                    chargeFillAnim.from = Math.max(0.0, targetFrac - 0.42);
                    chargeFillAnim.to = targetFrac;
                    chargeFillAnim.start();
                } else {
                    chargeSweepFrac = targetFrac;
                }
            }

            onVisibleChanged: {
                if (visible) {
                    settled = false;
                    startChargeEntrance();
                    Qt.callLater(function() { mainOsdSlider.settled = true; });
                } else {
                    settled = false;
                    dragging = false;
                    chargeFillAnim.stop();
                }
            }
            onIsChargingChanged: if (visible) startChargeEntrance()
            onTargetFracChanged: {
                if (!chargeFillAnim.running) chargeSweepFrac = targetFrac;
            }

            NumberAnimation {
                id: chargeFillAnim
                target: mainOsdSlider
                property: "chargeSweepFrac"
                duration: 540
                easing.type: Easing.OutCubic
            }

            NumberAnimation {
                id: chargeWaveAnim
                target: mainOsdSlider
                property: "chargeWaveProg"
                from: 0.0
                to: 1.0
                duration: 1150
                easing.type: Easing.InOutSine
                loops: Animation.Infinite
                running: mainOsdSlider.visible && mainOsdSlider.isCharging && !Bridge.reduceMotion
            }

            property real animFrac: isCharging ? chargeSweepFrac : targetFrac
            Behavior on animFrac {
                enabled: !Bridge.reduceMotion && !mainOsdSlider.dragging && mainOsdSlider.settled && !mainOsdSlider.isCharging
                NumberAnimation { duration: 100; easing.type: Easing.OutCubic }
            }

            // Full-Island Fill backdrop (exact capsule-clipped Canvas -> zero corner overflow at 0..15%!)
            Canvas {
                id: mainOsdFillCanvas
                transform: Scale { origin.x: mainOsdFillCanvas.width / 2; xScale: Bridge.rtl ? -1 : 1 }
                anchors.fill: parent
                anchors.margins: 1
                visible: mainOsdSlider.visible && mainOsdSlider.isFill
                antialiasing: true
                property real frac: mainOsdSlider.animFrac
                property color col: mainOsdSlider.barCol
                property real rad: Math.max(1, pill.radius - 1)
                property real wave: mainOsdSlider.chargeWaveProg
                property bool charging: mainOsdSlider.isCharging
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
                id: sldInner
                anchors.fill: parent
                anchors.leftMargin: 12 * root.s
                anchors.rightMargin: 12 * root.s

                SysIcon {
                    hostWindow: root
                    id: sldIcon
                    kind: Bridge.sliderIcon
                    iconColor: mainOsdSlider.isFill
                        ? (Bridge.sliderIcon === "mute" ? "#ffffff" : (mainOsdSlider.animFrac > 0.14 ? "#0d0e13" : mainOsdSlider.barCol))
                        : mainOsdSlider.barCol
                    Behavior on iconColor { enabled: !Bridge.reduceMotion; ColorAnimation { duration: 90 } }
                    width: 15 * root.s
                    height: 15 * root.s
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    scale: 1.0
                    SequentialAnimation on scale {
                        running: mainOsdSlider.visible && mainOsdSlider.isCharging && !Bridge.reduceMotion
                        loops: Animation.Infinite
                        NumberAnimation { to: 1.18; duration: 480; easing.type: Easing.InOutSine }
                        NumberAnimation { to: 1.0; duration: 480; easing.type: Easing.InOutSine }
                    }
                }

                Text {
                    id: sldText
                    text: Bridge.sliderText
                    color: mainOsdSlider.isFill
                        ? (Bridge.sliderIcon === "mute" ? "#ffffff" : (mainOsdSlider.animFrac > 0.78 ? "#0d0e13" : Bridge.textColor))
                        : Bridge.textColor
                    Behavior on color { enabled: !Bridge.reduceMotion; ColorAnimation { duration: 90 } }
                    font.pixelSize: Bridge.fontSize * root.s
                    font.bold: true
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    horizontalAlignment: Text.AlignRight
                }

                Rectangle {
                    id: sldTrack
                    visible: !mainOsdSlider.isFill
                    anchors.left: sldIcon.right
                    anchors.right: sldText.left
                    anchors.leftMargin: 10 * root.s
                    anchors.rightMargin: 10 * root.s
                    anchors.verticalCenter: parent.verticalCenter
                    height: (sldMouse.containsMouse || mainOsdSlider.dragging) ? 6.5 * root.s : 5 * root.s
                    Behavior on height { enabled: !Bridge.reduceMotion; NumberAnimation { duration: 100; easing.type: Easing.OutCubic } }
                    radius: height / 2
                    color: Qt.rgba(1, 1, 1, 0.15)
                    clip: true

                    Rectangle {
                        id: sldClassicFill
                        anchors.left: parent.left
                        width: parent.width * mainOsdSlider.animFrac
                        height: parent.height
                        radius: parent.radius
                        color: mainOsdSlider.barCol
                        clip: true

                        Rectangle {
                            visible: mainOsdSlider.isCharging && !Bridge.reduceMotion && parent.width > 8
                            width: Math.max(14 * root.s, parent.width * 0.36)
                            height: parent.height
                            x: (mainOsdSlider.chargeWaveProg * 1.4 - 0.2) * parent.width - width * 0.5
                            radius: height / 2
                            gradient: Gradient {
                                orientation: Gradient.Horizontal
                                GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, 0.0) }
                                GradientStop { position: 0.5; color: Qt.rgba(1, 1, 1, 0.55) }
                                GradientStop { position: 1.0; color: Qt.rgba(1, 1, 1, 0.0) }
                            }
                        }
                    }
                }
            }

            MouseArea {
                id: sldMouse
                anchors.fill: parent
                enabled: mainOsdSlider.adjustable
                hoverEnabled: true
                preventStealing: true
                cursorShape: Qt.PointingHandCursor
                function applyX(mx) {
                    var ratio;
                    if (mainOsdSlider.isFill) {
                        ratio = mx / Math.max(1, width);
                    } else {
                        var left = sldInner.x + sldTrack.x;
                        var span = Math.max(1, sldTrack.width);
                        ratio = (mx - left) / span;
                    }
                    var pct = root.sliderPercent(ratio);
                    Bridge.setOsdSliderValue(pct);
                }
                onPressed: function(mouse) {
                    mainOsdSlider.dragging = true;
                    applyX(mouse.x);
                }
                onPositionChanged: function(mouse) {
                    if (pressed) applyX(mouse.x);
                }
                onReleased: mainOsdSlider.dragging = false
                onCanceled: mainOsdSlider.dragging = false
                onWheel: function(wheel) {
                    var step = wheel.angleDelta.y > 0 ? 4 : -4;
                    Bridge.setOsdSliderValue(Bridge.sliderPct + step);
                    wheel.accepted = true;
                }
            }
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
                        radius: 13 * root.s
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
                            color: "#cbd5e1"
                            fontPixelSize: Math.max(9, Bridge.fontSize - 1) * root.s
                            width: parent.width
                        }
                    }

                    Rectangle {
                        id: notifCloseBtn
                        width: 16 * root.s
                        height: 16 * root.s
                        radius: 8 * root.s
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
                            radius: 11 * root.s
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
                        radius: 8.5 * root.s
                        color: Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.18)
                        visible: Bridge.sudoPromptSubtitle !== ""
                        Text {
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
                    radius: 8 * root.s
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
                            }
                        }
                        Keys.onEscapePressed: Bridge.cancelSudoPrompt()

                        Text {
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
                        radius: 6 * root.s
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
                        radius: 12 * root.s
                        color: sudoCancelMouse.containsMouse ? Qt.rgba(1, 1, 1, 0.18) : Qt.rgba(1, 1, 1, 0.10)
                        opacity: Bridge.sudoPromptBusy ? 0.45 : 1.0
                        Text {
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
                        radius: 12 * root.s
                        color: (sudoPassInput.text.length > 0 && !Bridge.sudoPromptBusy)
                            ? (sudoOkMouse.containsMouse ? Qt.lighter(root.accentCol, 1.1) : root.accentCol)
                            : Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.35)
                        Text {
                            anchors.centerIn: parent
                            text: Bridge.sudoPromptBusy
                                ? (Bridge.tr.sudo_verifying || "Doğrulanıyor...")
                                : (Bridge.tr.btn_update_now || "Güncelle")
                            color: (sudoPassInput.text.length > 0 && !Bridge.sudoPromptBusy) ? "#0d0e13" : Bridge.textColor
                            font.pixelSize: 10 * root.s
                            font.bold: true
                        }
                        MouseArea {
                            id: sudoOkMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            enabled: sudoPassInput.text.length > 0 && !Bridge.sudoPromptBusy
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Bridge.submitSudoPassword(sudoPassInput.text)
                        }
                    }
                }
            }
        }

        // 6. CONTROL CENTER MAIN VIEW (page 1 = controls, page 2 = apps and extra toggles)
        Loader {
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
            }
            onActiveChanged: if (!active && root.mode !== "control_center") Bridge.trimClosedCenter()
            sourceComponent: Column {
                property alias searchInput: ccSearchTop.input
                spacing: 8 * root.s

                // Top Header: stats (or the search box when every stat is hidden) + Power + Settings
                Item {
                    id: ccHeader
                    width: parent.width
                    height: 28 * root.s

                    WheelHandler {
                        target: null
                        acceptedDevices: PointerDevice.AllDevices
                        orientation: Qt.Vertical | Qt.Horizontal
                        onWheel: function(event) {
                            root.switchPageByWheel(event);
                            event.accepted = true;
                        }
                    }

                    CcSearchBar {
                        hostWindow: root
                        id: ccSearchTop
                        anchors.left: parent.left
                        anchors.right: topActionBtns.left
                        anchors.rightMargin: 8 * root.s
                        anchors.verticalCenter: parent.verticalCenter
                        height: 28 * root.s
                    }

                    Row {
                        id: topActionBtns
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 6 * root.s

                        Rectangle {
                            width: 24 * root.s; height: 24 * root.s; radius: 12 * root.s
                            color: root.powerMenuOpen ? "#ef4444" : Qt.rgba(239/255, 68/255, 68/255, 0.22)
                            visible: Bridge.powerButtons.length > 0
                            SysIcon {
                                hostWindow: root
                                anchors.centerIn: parent
                                kind: "power"
                                iconColor: "#ffffff"
                                width: 12 * root.s
                                height: 12 * root.s
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: root.powerMenuOpen = !root.powerMenuOpen
                            }
                        }

                        Rectangle {
                            width: 24 * root.s; height: 24 * root.s; radius: 12 * root.s
                            color: root.ccEditMode ? root.accentCol : Qt.rgba(1, 1, 1, 0.1)
                            visible: root.activeTabId === "controls" || root.activeTabId === "apps" || root.ccEditMode
                            SysIcon {
                                hostWindow: root
                                anchors.centerIn: parent
                                kind: "edit"
                                iconColor: root.ccEditMode ? "#0d0e13" : Bridge.textColor
                                width: 12 * root.s
                                height: 12 * root.s
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: {
                                    root.ctxAppIdx = -1;
                                    if (root.ccEditMode) {
                                        var kt = root.activeTabId;
                                        Bridge.cancelCcEdit();
                                        root.ccEditMode = false;
                                        root.ccPage = root.tabIndexOf(kt);
                                    } else {
                                        Bridge.beginCcEdit();
                                        root.ccEditMode = true;
                                    }
                                }
                            }
                        }

                        Rectangle {
                            width: 24 * root.s; height: 24 * root.s; radius: 12 * root.s
                            color: Qt.rgba(1, 1, 1, 0.1)
                            SysIcon {
                                hostWindow: root
                                anchors.centerIn: parent
                                kind: "settings"
                                iconColor: Bridge.textColor
                                width: 12 * root.s
                                height: 12 * root.s
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: Bridge.openGuiSettings()
                            }
                        }
                    }
                }

                // Customizable Dynamic Power Menu Row
                Loader {
                    width: parent.width
                    visible: active
                    asynchronous: false
                    active: root.powerMenuOpen && Bridge.powerButtons.length > 0
                    sourceComponent: Row {
                        height: (Bridge.powerCompact ? 32 : 40) * root.s
                        spacing: 6 * root.s

                        Repeater {
                            model: Bridge.powerButtons
                            Rectangle {
                                id: pwrBtnItem
                                property int cnt: Math.max(1, Bridge.powerButtons.length)
                                width: (parent.width - (cnt - 1) * 6 * root.s) / cnt
                                height: (Bridge.powerCompact ? 32 : 40) * root.s
                                radius: 9 * root.s
                                color: modelData.tone === "danger"
                                    ? Qt.rgba(239/255, 68/255, 68/255, 0.25)
                                    : (modelData.tone === "warn" ? Qt.rgba(245/255, 158/255, 11/255, 0.22) : Qt.rgba(1, 1, 1, 0.09))
                                border.width: (modelData.tone === "danger" || modelData.tone === "warn") ? 1 : 0
                                border.color: modelData.tone === "danger"
                                    ? Qt.rgba(239/255, 68/255, 68/255, 0.5)
                                    : Qt.rgba(245/255, 158/255, 11/255, 0.45)

                                property color itemFg: modelData.tone === "danger"
                                    ? "#f87171"
                                    : (modelData.tone === "warn" ? "#fbbf24" : Bridge.textColor)

                                SysIcon {
                                    hostWindow: root
                                    anchors.centerIn: parent
                                    kind: modelData.icon
                                    iconColor: pwrBtnItem.itemFg
                                    width: 14 * root.s
                                    height: 14 * root.s
                                    visible: Bridge.powerCompact
                                }

                                Column {
                                    anchors.centerIn: parent
                                    width: parent.width - 6 * root.s
                                    spacing: 3 * root.s
                                    visible: !Bridge.powerCompact

                                    SysIcon {
                                        hostWindow: root
                                        kind: modelData.icon
                                        iconColor: pwrBtnItem.itemFg
                                        width: 12 * root.s
                                        height: 12 * root.s
                                        anchors.horizontalCenter: parent.horizontalCenter
                                    }
                                    Text {
                                        width: parent.width
                                        text: modelData.label
                                        color: pwrBtnItem.itemFg
                                        font.pixelSize: 8.5 * root.s
                                        font.bold: true
                                        horizontalAlignment: Text.AlignHCenter
                                        elide: Text.ElideRight
                                    }
                                }

                                MouseArea {
                                    anchors.fill: parent
                                    onClicked: Bridge.powerAction(modelData.action)
                                }
                            }
                        }
                    }
                }

                Loader {
                    width: parent.width
                    visible: active
                    asynchronous: false
                    active: Bridge.searchResults.length > 0
                    sourceComponent: SearchResultsList {
                        hostWindow: root
                    }
                }

                // Android-Style In-Island Layout & Menu Customizer Toolbar
                Loader {
                    width: parent.width
                    visible: active
                    asynchronous: false
                    active: root.ccEditMode
                    sourceComponent: Rectangle {
                        height: editToolbarCol.implicitHeight + 14 * root.s
                        radius: 11 * root.s
                        color: Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.09)
                        border.width: 1
                        border.color: Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.38)

                        Column {
                            id: editToolbarCol
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.margins: 7 * root.s
                            spacing: 6 * root.s

                            // Row 1: Title + Reset + Done
                            Item {
                                width: parent.width
                                height: 20 * root.s

                                Row {
                                    anchors.left: parent.left
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 5 * root.s
                                    SysIcon {
                                        hostWindow: root
                                        kind: "edit"
                                        iconColor: root.accentCol
                                        width: 11 * root.s
                                        height: 11 * root.s
                                        anchors.verticalCenter: parent.verticalCenter
                                    }
                                    Text {
                                        text: Bridge.tr.edit_mode_title || "Düzenleme Modu"
                                        color: root.accentCol
                                        font.pixelSize: 9.8 * root.s
                                        font.bold: true
                                        anchors.verticalCenter: parent.verticalCenter
                                    }
                                }

                                Row {
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 4 * root.s

                                    Rectangle {
                                        width: rstEditTxt.implicitWidth + 11 * root.s
                                        height: 19 * root.s
                                        radius: 9.5 * root.s
                                        color: Qt.rgba(1, 1, 1, 0.11)
                                        Text {
                                            id: rstEditTxt
                                            anchors.centerIn: parent
                                            text: Bridge.tr.btn_reset_layout || "Sıfırla"
                                            color: Bridge.textColor
                                            font.pixelSize: 8.3 * root.s
                                            font.bold: true
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            onClicked: {
                                                var keepTab = root.activeTabId;
                                                Bridge.resetCcLayout();
                                                root.ccPage = root.tabIndexOf(keepTab);
                                            }
                                        }
                                    }

                                    Rectangle {
                                        width: cancelEditTxt.implicitWidth + 11 * root.s
                                        height: 19 * root.s
                                        radius: 9.5 * root.s
                                        color: Qt.rgba(239/255, 68/255, 68/255, 0.24)
                                        Text {
                                            id: cancelEditTxt
                                            anchors.centerIn: parent
                                            text: Bridge.tr.btn_cancel_edit || "İptal"
                                            color: "#f87171"
                                            font.pixelSize: 8.3 * root.s
                                            font.bold: true
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            onClicked: {
                                                var keepTab = root.activeTabId;
                                                Bridge.cancelCcEdit();
                                                root.ccEditMode = false;
                                                root.ccPage = root.tabIndexOf(keepTab);
                                            }
                                        }
                                    }

                                    Rectangle {
                                        width: saveEditTxt.implicitWidth + 13 * root.s
                                        height: 19 * root.s
                                        radius: 9.5 * root.s
                                        color: root.accentCol
                                        Text {
                                            id: saveEditTxt
                                            anchors.centerIn: parent
                                            text: Bridge.tr.btn_save_edit || "Kaydet"
                                            color: "#0d0e13"
                                            font.pixelSize: 8.6 * root.s
                                            font.bold: true
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            onClicked: {
                                                var keepTab = root.activeTabId;
                                                Bridge.saveCcEdit();
                                                root.ccEditMode = false;
                                                root.ccPage = root.tabIndexOf(keepTab);
                                            }
                                        }
                                    }
                                }
                            }

                            // Row 2: Reorder Menus / Tabs
                            Column {
                                width: parent.width
                                spacing: 3 * root.s

                                Text {
                                    text: Bridge.tr.lbl_menu_order || "Menü Sırası"
                                    color: "#94a3b8"
                                    font.pixelSize: 8.2 * root.s
                                    font.bold: true
                                }

                                Row {
                                    width: parent.width
                                    spacing: 4 * root.s
                                    Repeater {
                                        model: Bridge.ccTabOrder
                                        Rectangle {
                                            readonly property bool isCur: modelData === root.activeTabId
                                            width: (parent.width - 16 * root.s) / 5
                                            height: 22 * root.s
                                            radius: 7 * root.s
                                            color: isCur ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.26) : Qt.rgba(1, 1, 1, 0.08)
                                            border.width: isCur ? 1 : 0
                                            border.color: root.accentCol

                                            Text {
                                                anchors.left: parent.left
                                                anchors.leftMargin: 3 * root.s
                                                anchors.verticalCenter: parent.verticalCenter
                                                text: Bridge.rtl ? "›" : "‹"
                                                color: index > 0 ? Bridge.textColor : "#475569"
                                                font.pixelSize: 10 * root.s
                                                font.bold: true
                                                MouseArea {
                                                    anchors.fill: parent
                                                    anchors.margins: -3
                                                    onClicked: {
                                                        if (index > 0) {
                                                            var keepTab = root.activeTabId;
                                                            Bridge.moveCcTab(index, -1);
                                                            root.ccPage = root.tabIndexOf(keepTab);
                                                        }
                                                    }
                                                }
                                            }

                                            Text {
                                                anchors.centerIn: parent
                                                width: parent.width - 20 * root.s
                                                horizontalAlignment: Text.AlignHCenter
                                                elide: Text.ElideRight
                                                text: root.tabShortLabel(modelData)
                                                color: Bridge.textColor
                                                font.pixelSize: 7.8 * root.s
                                                font.bold: true
                                                MouseArea {
                                                    anchors.fill: parent
                                                    onClicked: {
                                                        if (modelData === "controls" || modelData === "apps") {
                                                            root.ccPage = index;
                                                        }
                                                    }
                                                }
                                            }

                                            Text {
                                                anchors.right: parent.right
                                                anchors.rightMargin: 3 * root.s
                                                anchors.verticalCenter: parent.verticalCenter
                                                text: Bridge.rtl ? "‹" : "›"
                                                color: index < 4 ? Bridge.textColor : "#475569"
                                                font.pixelSize: 10 * root.s
                                                font.bold: true
                                                MouseArea {
                                                    anchors.fill: parent
                                                    anchors.margins: -3
                                                    onClicked: {
                                                        if (index < 4) {
                                                            var keepTab = root.activeTabId;
                                                            Bridge.moveCcTab(index, 1);
                                                            root.ccPage = root.tabIndexOf(keepTab);
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // Row 3: Tile Size Selector for Current Page
                            Row {
                                width: parent.width
                                height: 20 * root.s
                                spacing: 5 * root.s

                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: (Bridge.tr.lbl_tile_size || "Buton Boyutu") + ":"
                                    color: "#cbd5e1"
                                    font.pixelSize: 8.6 * root.s
                                    font.bold: true
                                }

                                Repeater {
                                    model: [
                                        { k: "compact", lbl: Bridge.tr.size_compact || "Küçük" },
                                        { k: "normal", lbl: Bridge.tr.size_normal || "Normal" },
                                        { k: "large", lbl: Bridge.tr.size_large || "Geniş" }
                                    ]
                                    Rectangle {
                                        readonly property string curStyle: root.activeTabId === "controls" ? Bridge.ccControlsTileStyle : Bridge.ccAppsTileStyle
                                        readonly property bool sel: curStyle === modelData.k
                                        width: szTxt.implicitWidth + 14 * root.s
                                        height: 19 * root.s
                                        radius: 9.5 * root.s
                                        anchors.verticalCenter: parent.verticalCenter
                                        color: sel ? root.accentCol : Qt.rgba(1, 1, 1, 0.10)

                                        Text {
                                            id: szTxt
                                            anchors.centerIn: parent
                                            text: modelData.lbl
                                            color: sel ? "#0d0e13" : Bridge.textColor
                                            font.pixelSize: 8.4 * root.s
                                            font.bold: true
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            onClicked: Bridge.setCcTileStyle(root.activeTabId === "controls" ? "controls" : "apps", modelData.k)
                                        }
                                    }
                                }

                                Rectangle {
                                    width: tileLblToggleTxt.implicitWidth + 12 * root.s
                                    height: 19 * root.s
                                    radius: 9.5 * root.s
                                    anchors.verticalCenter: parent.verticalCenter
                                    color: Bridge.showCcTileLabels ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.25) : Qt.rgba(1, 1, 1, 0.10)
                                    Text {
                                        id: tileLblToggleTxt
                                        anchors.centerIn: parent
                                        text: Bridge.tr.btn_sc_labels || "İsimler"
                                        color: Bridge.showCcTileLabels ? root.accentCol : "#94a3b8"
                                        font.pixelSize: 8.2 * root.s
                                        font.bold: true
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: Bridge.toggleCcTileLabels()
                                    }
                                }
                            }

                            // Row 4 (Apps Page Only): Shortcut Size & Label Toggle
                            Row {
                                width: parent.width
                                height: 20 * root.s
                                spacing: 5 * root.s
                                visible: root.activeTabId === "apps"

                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: (Bridge.tr.lbl_sc_size || "Kısayol Boyutu") + ":"
                                    color: "#cbd5e1"
                                    font.pixelSize: 8.6 * root.s
                                    font.bold: true
                                }

                                Repeater {
                                    model: [
                                        { k: "compact", lbl: Bridge.tr.size_compact || "Küçük" },
                                        { k: "normal", lbl: Bridge.tr.size_normal || "Normal" },
                                        { k: "large", lbl: Bridge.tr.size_large || "Geniş" }
                                    ]
                                    Rectangle {
                                        readonly property bool sel: Bridge.ccShortcutSize === modelData.k
                                        width: scSzTxt.implicitWidth + 12 * root.s
                                        height: 19 * root.s
                                        radius: 9.5 * root.s
                                        anchors.verticalCenter: parent.verticalCenter
                                        color: sel ? root.accentCol : Qt.rgba(1, 1, 1, 0.10)

                                        Text {
                                            id: scSzTxt
                                            anchors.centerIn: parent
                                            text: modelData.lbl
                                            color: sel ? "#0d0e13" : Bridge.textColor
                                            font.pixelSize: 8.4 * root.s
                                            font.bold: true
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            onClicked: Bridge.setCcShortcutSize(modelData.k)
                                        }
                                    }
                                }

                                Rectangle {
                                    width: scLblToggleTxt.implicitWidth + 12 * root.s
                                    height: 19 * root.s
                                    radius: 9.5 * root.s
                                    anchors.verticalCenter: parent.verticalCenter
                                    color: Bridge.showShortcutLabels ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.28) : Qt.rgba(1, 1, 1, 0.10)
                                    border.width: Bridge.showShortcutLabels ? 1 : 0
                                    border.color: root.accentCol

                                    Text {
                                        id: scLblToggleTxt
                                        anchors.centerIn: parent
                                        text: Bridge.tr.sc_labels_short || "İsimler"
                                        color: Bridge.showShortcutLabels ? root.accentCol : Bridge.textColor
                                        font.pixelSize: 8.4 * root.s
                                        font.bold: true
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: Bridge.toggleShortcutLabels()
                                    }
                                }
                            }
                        }
                    }
                }

                Item {
                    id: ccPagesBox
                    width: parent.width
                    height: root.activeTabId === "calendar" ? ccCalPage.implicitHeight
                          : (root.activeTabId === "tasks" ? ccPage0.implicitHeight
                          : (root.activeTabId === "controls" ? ccPage1.implicitHeight
                          : (root.activeTabId === "apps" ? ccPage2.implicitHeight : ccPage3.implicitHeight)))
                    clip: true

                    // CALENDAR & PLANNER PAGE
                    PanelLoader {
                        id: ccCalPage
                        width: parent.width
                        x: (root.idxCalendar - root.ccPage) * (width + 24 * root.s)
                        opacity: root.ccPage === root.idxCalendar ? 1.0 : 0.0
                        visible: opacity > 0.01
                        enabled: root.ccPage === root.idxCalendar
                        Behavior on x { enabled: root.animateTabSwitch && !Bridge.reduceMotion; NumberAnimation { duration: Math.max(110, Bridge.animDuration); easing.type: Easing.OutCubic } }
                        Behavior on opacity { enabled: root.animateTabSwitch && !Bridge.reduceMotion; NumberAnimation { duration: Math.max(90, Math.round(Bridge.animDuration * 0.8)); easing.type: Easing.OutCubic } }
                        asynchronous: false
                        active: root.ccPage === root.idxCalendar || opacity > 0.01
                        focus: true
                        hostWindow: root
                        panel: "CalendarPage.qml"
                    }

                    // WINDOWS-STYLE TASK MANAGER (CPU, RAM, DISK, NETWORK + RIGHT-CLICK ACTIONS)
                    PanelLoader {
                        id: ccPage0
                        width: parent.width
                        x: (root.idxTasks - root.ccPage) * (width + 24 * root.s)
                        opacity: root.ccPage === root.idxTasks ? 1.0 : 0.0
                        visible: opacity > 0.01
                        enabled: root.ccPage === root.idxTasks
                        Behavior on x { enabled: root.animateTabSwitch && !Bridge.reduceMotion; NumberAnimation { duration: Math.max(110, Bridge.animDuration); easing.type: Easing.OutCubic } }
                        Behavior on opacity { enabled: root.animateTabSwitch && !Bridge.reduceMotion; NumberAnimation { duration: Math.max(90, Math.round(Bridge.animDuration * 0.8)); easing.type: Easing.OutCubic } }
                        asynchronous: false
                        active: root.ccPage === root.idxTasks || opacity > 0.01
                        focus: true
                        hostWindow: root
                        panel: "TasksPage.qml"
                    }

                    // MAIN CONTROLS + SLIDERS + INTEGRATED MEDIA PLAYER (CUSTOMIZABLE ORDER & SIZES!)
                    PanelLoader {
                        id: ccPage1
                        width: parent.width
                        x: (root.idxControls - root.ccPage) * (width + 24 * root.s)
                        opacity: root.ccPage === root.idxControls ? 1.0 : 0.0
                        visible: opacity > 0.01
                        enabled: root.ccPage === root.idxControls
                        Behavior on x { enabled: root.animateTabSwitch && !Bridge.reduceMotion; NumberAnimation { duration: Math.max(110, Bridge.animDuration); easing.type: Easing.OutCubic } }
                        Behavior on opacity { enabled: root.animateTabSwitch && !Bridge.reduceMotion; NumberAnimation { duration: Math.max(90, Math.round(Bridge.animDuration * 0.8)); easing.type: Easing.OutCubic } }
                        asynchronous: false
                        active: root.ccPage === root.idxControls || opacity > 0.01
                        focus: true
                        hostWindow: root
                        panel: "ControlsPage.qml"
                    }

                    // EXTRA TOGGLES + APP SHORTCUTS PAGE (CUSTOMIZABLE ORDER & SIZES!)
                    PanelLoader {
                        id: ccPage2
                        width: parent.width
                        x: (root.idxApps - root.ccPage) * (width + 24 * root.s)
                        opacity: root.ccPage === root.idxApps ? 1.0 : 0.0
                        visible: opacity > 0.01
                        enabled: root.ccPage === root.idxApps
                        Behavior on x { enabled: root.animateTabSwitch && !Bridge.reduceMotion; NumberAnimation { duration: Math.max(110, Bridge.animDuration); easing.type: Easing.OutCubic } }
                        Behavior on opacity { enabled: root.animateTabSwitch && !Bridge.reduceMotion; NumberAnimation { duration: Math.max(90, Math.round(Bridge.animDuration * 0.8)); easing.type: Easing.OutCubic } }
                        asynchronous: false
                        active: root.ccPage === root.idxApps || opacity > 0.01
                        focus: true
                        hostWindow: root
                        panel: "AppsPage.qml"
                    }

                    // NOTIFICATIONS PANEL PAGE
                    PanelLoader {
                        id: ccPage3
                        width: parent.width
                        x: (root.idxNotifications - root.ccPage) * (width + 24 * root.s)
                        opacity: root.ccPage === root.idxNotifications ? 1.0 : 0.0
                        visible: opacity > 0.01
                        enabled: root.ccPage === root.idxNotifications
                        Behavior on x {
                            enabled: root.animateTabSwitch && !Bridge.reduceMotion
                            NumberAnimation { duration: Math.max(110, Bridge.animDuration); easing.type: Easing.OutCubic }
                        }
                        Behavior on opacity {
                            enabled: root.animateTabSwitch && !Bridge.reduceMotion
                            NumberAnimation { duration: Math.max(90, Math.round(Bridge.animDuration * 0.8)); easing.type: Easing.OutCubic }
                        }
                        asynchronous: false
                        active: root.ccPage === root.idxNotifications || opacity > 0.01
                        focus: true
                        hostWindow: root
                        panel: "NotificationsPage.qml"
                    }
                }

                // System stats and page navigation share the footer wheel handler.
                Item {
                    id: ccFooterBar
                    width: parent.width
                    height: (Bridge.ccIconNavigation ? (Bridge.hasSystemStats ? 54 : 34) : 20) * root.s

                    Item {
                        x: -12 * root.s
                        y: -8 * root.s
                        width: parent.width + 24 * root.s
                        height: parent.height + 20 * root.s

                        WheelHandler {
                            target: null
                            acceptedDevices: PointerDevice.AllDevices
                            orientation: Qt.Vertical | Qt.Horizontal
                            onWheel: function(event) {
                                root.switchPageByWheel(event);
                                event.accepted = true;
                            }
                        }
                    }

                    Row {
                        id: ccStatsRow
                        anchors.left: Bridge.ccIconNavigation ? undefined : parent.left
                        anchors.horizontalCenter: Bridge.ccIconNavigation ? parent.horizontalCenter : undefined
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.verticalCenterOffset: Bridge.ccIconNavigation ? -18 * root.s : 0
                        spacing: 4 * root.s
                        visible: Bridge.hasSystemStats

                        SysIcon {
                            hostWindow: root
                            kind: Bridge.batCharging ? "charging" : "battery"
                            iconColor: Bridge.batCharging ? "#4ade80" : "#94a3b8"
                            width: 11 * root.s
                            height: 11 * root.s
                            anchors.verticalCenter: parent.verticalCenter
                            visible: Bridge.showBattery
                        }

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: Bridge.compactStatusText
                            color: "#94a3b8"
                            font.pixelSize: 8.5 * root.s
                            font.bold: true
                        }
                    }

                    Row {
                        anchors.bottom: parent.bottom
                        anchors.horizontalCenter: parent.horizontalCenter
                        spacing: 4 * root.s
                        Repeater {
                            model: Bridge.ccIconNavigation ? Bridge.ccTabOrder : []
                            Rectangle {
                                id: navButton
                                required property string modelData
                                required property int index
                                readonly property bool selected: root.ccPage === index
                                width: 48 * root.s
                                height: 34 * root.s
                                radius: 12 * root.s
                                color: selected ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.22)
                                                : Qt.rgba(1, 1, 1, navMouse.containsMouse ? 0.13 : 0.045)
                                border.width: activeFocus ? 1 : 0
                                border.color: root.accentCol
                                activeFocusOnTab: true
                                Accessible.role: Accessible.PageTab
                                Accessible.name: root.tabShortLabel(modelData)
                                Accessible.selected: selected
                                Accessible.onPressAction: root.ccPage = index
                                Keys.onSpacePressed: root.ccPage = index
                                Keys.onReturnPressed: root.ccPage = index
                                SysIcon {
                                    hostWindow: root
                                    anchors.centerIn: parent
                                    width: 19 * root.s
                                    height: width
                                    kind: navButton.modelData === "notifications" ? "bell" : navButton.modelData
                                    iconColor: navButton.selected ? root.accentCol : Bridge.textColor
                                }
                                MouseArea {
                                    id: navMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.ccPage = navButton.index
                                }
                            }
                        }
                    }

                    Row {
                        visible: !Bridge.ccIconNavigation
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.right: Bridge.hasSystemStats ? parent.right : undefined
                        anchors.horizontalCenter: Bridge.hasSystemStats ? undefined : parent.horizontalCenter
                        spacing: 7 * root.s

                        Text {
                            text: Bridge.rtl ? "›" : "‹"
                            color: root.ccPage > 0 ? Bridge.textColor : Qt.rgba(1, 1, 1, 0.24)
                            font.pixelSize: 13 * root.s
                            font.bold: true
                            anchors.verticalCenter: parent.verticalCenter
                            MouseArea {
                                anchors.fill: parent
                                anchors.margins: -6
                                onClicked: if (root.ccPage > 0) root.ccPage -= 1
                            }
                        }

                        Row {
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 5 * root.s
                            Repeater {
                                model: 5
                                Rectangle {
                                    width: (root.ccPage === index ? 16 : 6) * root.s
                                    height: 6 * root.s
                                    radius: 3 * root.s
                                    color: root.ccPage === index ? root.accentCol : Qt.rgba(1, 1, 1, 0.28)
                                    Behavior on width { enabled: !Bridge.reduceMotion; NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
                                    MouseArea { anchors.fill: parent; anchors.margins: -5; onClicked: root.ccPage = index }
                                }
                            }
                        }

                        Text {
                            text: Bridge.rtl ? "‹" : "›"
                            color: root.ccPage < 4 ? Bridge.textColor : Qt.rgba(1, 1, 1, 0.24)
                            font.pixelSize: 13 * root.s
                            font.bold: true
                            anchors.verticalCenter: parent.verticalCenter
                            MouseArea {
                                anchors.fill: parent
                                anchors.margins: -6
                                onClicked: if (root.ccPage < 4) root.ccPage += 1
                            }
                        }
                    }
                }
            }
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
            radius: height / 2
            color: Qt.rgba(Bridge.bgColor.r, Bridge.bgColor.g, Bridge.bgColor.b, Bridge.bgOpacity)
            border.width: 1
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
                running: fltOsdBox.isCharging && !Bridge.reduceMotion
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
                        ? (Bridge.sliderIcon === "mute" ? "#ffffff" : (fltOsdBox.animFrac > 0.14 ? "#0d0e13" : fltOsdBox.barCol))
                        : fltOsdBox.barCol
                    Behavior on iconColor { enabled: !Bridge.reduceMotion; ColorAnimation { duration: 90 } }
                    width: 14 * root.s
                    height: 14 * root.s
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                }

                Text {
                    id: fltText
                    text: Bridge.sliderText
                    color: fltOsdBox.isFill
                        ? (Bridge.sliderIcon === "mute" ? "#ffffff" : (fltOsdBox.animFrac > 0.78 ? "#0d0e13" : Bridge.textColor))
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
                    radius: height / 2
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
    Loader {
        z: 25
        active: root.edgeGlowActive
        sourceComponent: EdgeGlow { hostWindow: root }
    }
}
