import QtQuick
import QtQuick.Window
import org.kde.layershell 1.0 as LayerShell

Window {
    id: root
    width: Math.max(520, Math.ceil(420 * root.s))
    height: Math.max(540, Math.ceil(480 * root.s))
    visible: true
    color: "transparent"
    flags: Qt.FramelessWindowHint

    LayerShell.Window.anchors: LayerShell.Window.AnchorTop
    LayerShell.Window.layer: LayerShell.Window.LayerOverlay
    LayerShell.Window.exclusionZone: -1
    LayerShell.Window.keyboardInteractivity: Bridge.fullscreenActive
        ? LayerShell.Window.KeyboardInteractivityNone
        : ((root.isSearching || (root.isHovered && root.mode !== "control_center"))
            ? LayerShell.Window.KeyboardInteractivityExclusive
            : (root.mode === "control_center" ? LayerShell.Window.KeyboardInteractivityOnDemand : LayerShell.Window.KeyboardInteractivityNone))
    LayerShell.Window.scope: "dock"

    readonly property color accentCol: Bridge.accentColor
    readonly property bool effectsVisible: !root.fsMasked && !root.gameCursorBlocked && root.mode !== "hidden"
    property real s: Bridge.scaleFactor
    property string mode: Bridge.mode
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
    property int selectedDisplayIdx: 0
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
    property bool isActivePopup: mode === "slider" || mode === "notification" || mode === "media_expanded" || mode === "control_center" || isSearching
    readonly property bool fsMasked: root.gameCursorBlocked || (root.fsHidden && !root.fsPeek && !root.cursorPeek && !root.isActivePopup)
    onFsMaskedChanged: updateMask()
    readonly property real compactBubbleSz: Math.max(26, Bridge.idleHeight + 2) * root.s
    property bool hasSecondTask: (root.mode === "media_compact" || root.mode === "notification")
        && !hoverHandler.hovered
        && Bridge.hasMedia
        && Bridge.secondaryTasks.length > 0
        && !root.isSearching
        && !root.ccEditMode
    property bool showBehindStack: (root.mode === "media_expanded" || (root.mode === "media_compact" && hoverHandler.hovered))
        && Bridge.hasMedia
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
            easing.type: Easing.InOutSine
        }
        SequentialAnimation {
            NumberAnimation { target: root; property: "dndGlowAlpha"; from: 0.0; to: 1.0; duration: Math.round(root.dndGlowTotalMs * 0.16); easing.type: Easing.OutCubic }
            NumberAnimation { target: root; property: "dndGlowAlpha"; to: 0.88; duration: Math.round(root.dndGlowTotalMs * 0.56); easing.type: Easing.InOutSine }
            NumberAnimation { target: root; property: "dndGlowAlpha"; to: 0.0; duration: Math.round(root.dndGlowTotalMs * 0.28); easing.type: Easing.InCubic }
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
            if (Bridge.dndGlowEffect === "none") return;
            dndGlowAnim.restart();
        }
        function onOpenTabRequested(tabId) {
            if (tabId && tabId !== "") {
                root.ccPage = root.tabIndexOf(tabId);
            }
        }
        function onStateChanged() {
            if (root.mode !== "control_center" && Bridge.searchForced) {
                Bridge.requestWindowActivate();
                islandSearchInput.forceActiveFocus();
                islandSearchInput.cursorPosition = islandSearchInput.text.length;
            }
        }
        function onSearchChanged() {
            if (islandSearchInput.text !== Bridge.searchQuery) {
                islandSearchInput.text = Bridge.searchQuery;
                islandSearchInput.cursorPosition = islandSearchInput.text.length;
            }
            if (root.mode !== "control_center" && Bridge.searchForced) {
                Bridge.requestWindowActivate();
                islandSearchInput.forceActiveFocus();
            }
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

    component MediaBgEffect: Item {
        id: mfx
        readonly property string effectKind: Bridge.mediaEffect
        readonly property color col1: root.mediaColor1
        readonly property color col2: root.mediaColor2
        property real cornerRadius: height * 0.5
        readonly property bool playing: Bridge.isPlaying && effectKind !== "none"
        readonly property bool activeAnim: root.effectsVisible && playing && visible && !Bridge.reduceMotion

        anchors.fill: parent
        opacity: playing ? 1 : 0
        Behavior on opacity {
            enabled: !Bridge.reduceMotion
            NumberAnimation { duration: 250 }
        }

        function repaintActive() {
            if (artCanvas.visible) artCanvas.requestPaint();
            if (waveCanvas.visible) waveCanvas.requestPaint();
        }
        onCol1Changed: repaintActive()
        onCol2Changed: repaintActive()
        onCornerRadiusChanged: repaintActive()

        Canvas {
            id: artCanvas
            width: visible ? parent.width : 0
            height: visible ? parent.height : 0
            visible: root.effectsVisible && mfx.opacity > 0 && mfx.effectKind !== "wave" && mfx.effectKind !== "none"
            property real time: 0
            readonly property real tau: Math.PI * 2
            readonly property color primary: lift(mfx.col1)
            readonly property color secondary: lift(mfx.col2)
            readonly property color frost: "#eaf3ff"
            // Unit-height brushes follow each ray's transform. Only palette changes
            // require rebuilding the color stops.
            property var brushes: ({})
            onPrimaryChanged: brushes = ({})
            onSecondaryChanged: brushes = ({})
            onAvailableChanged: brushes = ({})

            function verticalBrush(ctx, family, index, count, start, end) {
                let row = brushes[family];
                if (!row) row = brushes[family] = [];
                if (row[index]) return row[index];
                const color = mix(start, end, index / (count - 1));
                const brush = ctx.createLinearGradient(0, 0, 0, 1);
                if (family === "spectrum") {
                    brush.addColorStop(0, tint(mix(color, frost, 0.40), 0.73));
                    brush.addColorStop(0.24, color);
                    brush.addColorStop(0.67, tint(color, 0.44));
                } else {
                    brush.addColorStop(0, tint(color, 0));
                    brush.addColorStop(0.55, tint(color, 0.33));
                    brush.addColorStop(0.86, color);
                }
                brush.addColorStop(1, tint(color, 0));
                row[index] = brush;
                return brush;
            }

            // Coordinates and sizes stay stable between frames and palette changes.
            readonly property var orbs: [
                [0.12, 0.82, 0.21, 0.23], [0.82, 0.31, 0.33, 0.29],
                [0.59, 0.94, 0.26, 0.34], [0.36, 0.53, 0.13, 0.47],
                [0.94, 0.77, 0.19, 0.42], [0.71, 0.57, 0.12, 0.56],
                [0.25, 0.24, 0.084, 0.64], [0.49, 0.75, 0.064, 0.71]
            ]

            FrameAnimation {
                running: mfx.activeAnim && artCanvas.visible
                onTriggered: {
                    artCanvas.time += Math.min(frameTime, 0.05);
                    artCanvas.requestPaint();
                }
            }
            onVisibleChanged: {
                if (visible) requestPaint();
                else brushes = ({});
            }
            onWidthChanged: if (visible) requestPaint()
            onHeightChanged: if (visible) requestPaint()
            Connections {
                target: mfx
                function onEffectKindChanged() {
                    if (artCanvas.visible) artCanvas.requestPaint();
                }
            }

            function tint(color, opacity) {
                return Qt.rgba(color.r, color.g, color.b, opacity);
            }

            function mix(a, b, amount) {
                return Qt.rgba(a.r + (b.r - a.r) * amount,
                               a.g + (b.g - a.g) * amount,
                               a.b + (b.b - a.b) * amount, 1);
            }

            function lift(color) {
                const peak = Math.max(color.r, color.g, color.b);
                return mix(color, frost, 0.10 + (1 - peak) * 0.22);
            }

            function disc(ctx, x, y, radius) {
                ctx.beginPath();
                ctx.arc(x, y, radius, 0, tau);
            }

            function glow(ctx, x, y, radius, color, opacity) {
                const light = ctx.createRadialGradient(x, y, 0, x, y, radius);
                light.addColorStop(0, tint(color, opacity));
                light.addColorStop(0.48, tint(color, opacity * 0.32));
                light.addColorStop(1, tint(color, 0));
                ctx.fillStyle = light;
                ctx.fillRect(x - radius, y - radius, radius * 2, radius * 2);
            }

            function wash(ctx, strength) {
                const wash = ctx.createLinearGradient(0, height, width, 0);
                wash.addColorStop(0, tint(primary, strength));
                wash.addColorStop(0.53, tint(primary, strength * 0.24));
                wash.addColorStop(1, tint(secondary, strength * 1.1));
                ctx.fillStyle = wash;
                ctx.fillRect(0, 0, width, height);
            }

            function curtainY(u, phase, offset) {
                return height * (0.63 + offset - 0.27 * u
                    - 0.155 * Math.sin(tau * u + phase)
                    + 0.055 * Math.sin(tau * 2 * u - phase * 0.55));
            }

            function auroraCurtain(ctx, phase, offset, depth, start, end, intensity) {
                const first = width * 0.09;
                const last = width * 1.02;
                const step = (last - first) / 39;

                // Adjacent vertical rays form the curtain. Their bright ends follow the same fold.
                for (let i = 0; i < 40; i++) {
                    const u = i / 39;
                    const x = first + step * i;
                    const y = curtainY(u, phase, offset);
                    const length = height * depth * (0.79 + 0.21 * Math.cos(tau * u + phase));
                    const fade = Math.sin(Math.PI * u) * (0.35 + 0.65 * u);
                    const shimmer = 0.80 + 0.20 * Math.sin(i * 2.10 + phase);
                    ctx.save();
                    ctx.translate(x, y - length);
                    ctx.scale(1, length + height * 0.08);
                    ctx.globalAlpha = intensity * fade * shimmer;
                    ctx.fillStyle = verticalBrush(ctx, offset < 0 ? "rear" : "front", i, 40, start, end);
                    ctx.fillRect(-step * 0.52, 0, step * 1.04, 1);
                    ctx.restore();
                }

                const edge = ctx.createLinearGradient(first, 0, last, 0);
                edge.addColorStop(0, tint(start, 0));
                edge.addColorStop(0.35, tint(start, intensity * 0.47));
                edge.addColorStop(0.72, tint(mix(end, frost, 0.42), intensity * 0.92));
                edge.addColorStop(1, tint(end, 0));
                ctx.beginPath();
                ctx.moveTo(first, curtainY(0, phase, offset) + height * 0.012);
                for (let i = 1; i < 40; i++) {
                    ctx.lineTo(first + step * i, curtainY(i / 39, phase, offset) + height * 0.012);
                }
                ctx.strokeStyle = edge;
                ctx.lineWidth = Math.max(0.65, 1.05 * root.s);
                ctx.stroke();
            }

            function aurora(ctx) {
                wash(ctx, 0.09);
                const drift = Math.sin(time * 0.44);
                glow(ctx, width * 0.71, height * 0.28, height * 1.53, secondary, 0.27);
                auroraCurtain(ctx, 0.86 + drift * 0.58, -0.10, 0.59, secondary, primary, 0.40);
                auroraCurtain(ctx, -0.69 - drift * 0.73, 0.12, 0.51, primary, secondary, 0.61);
            }

            function orbit(ctx) {
                wash(ctx, 0.10);
                const x = width * 0.70;
                const y = height * 0.53;
                const tilt = -0.26 + Math.sin(time * 0.43) * 0.08;
                glow(ctx, x, y, height * 1.45, secondary, 0.27);
                glow(ctx, x, y, height * 0.29, primary, 0.23);

                ctx.save();
                ctx.translate(x, y);
                ctx.rotate(tilt);
                for (let i = 0; i < 2; i++) {
                    const rx = width * (i === 0 ? 0.28 : 0.37);
                    const ry = height * (i === 0 ? 0.23 : 0.36);
                    const color = i === 0 ? primary : secondary;
                    const angle = i === 0 ? time * 0.79 + 2.18 : -time * 0.55 - 0.62;

                    const rail = ctx.createLinearGradient(-rx, 0, rx, 0);
                    rail.addColorStop(0, tint(color, 0.08));
                    rail.addColorStop(0.36, tint(color, 0.34));
                    rail.addColorStop(1, tint(color, 0.22));
                    ctx.beginPath();
                    ctx.ellipse(-rx, -ry, rx * 2, ry * 2);
                    ctx.lineWidth = Math.max(0.75, 0.90 * root.s);
                    ctx.strokeStyle = rail;
                    ctx.stroke();

                    const sx = Math.cos(angle) * rx;
                    const sy = Math.sin(angle) * ry;
                    const head = mix(color, frost, 0.57);
                    for (let j = 4; j > 0; j--) {
                        const trail = angle + (i === 0 ? -1 : 1) * j * 0.083;
                        disc(ctx, Math.cos(trail) * rx, Math.sin(trail) * ry,
                             (1.64 - j * 0.23) * root.s);
                        ctx.fillStyle = tint(color, 0.46 - j * 0.08);
                        ctx.fill();
                    }
                    glow(ctx, sx, sy, 9 * root.s, color, 0.66);
                    disc(ctx, sx, sy, (i === 0 ? 2.0 : 1.6) * root.s);
                    ctx.fillStyle = tint(head, 0.91);
                    ctx.fill();
                }
                ctx.restore();
            }

            function spectrum(ctx) {
                wash(ctx, 0.08);
                const center = width * (0.68 + 0.13 * Math.sin(time * 0.51));
                glow(ctx, center, height * 0.52, height * 1.34, primary, 0.26);
                const left = width * 0.15;
                const span = width * 0.88;
                const count = 26;
                const pitch = span / count;
                const baseline = height * 0.84;

                // Several slow envelopes keep the bands moving together without a flashing peak.
                for (let i = 0; i < count; i++) {
                    const u = i / (count - 1);
                    const x = left + (i + 0.5) * pitch;
                    const carrier = 0.47 + 0.27 * Math.sin(u * 10 - time * 1.54)
                                         + 0.14 * Math.cos(u * 21 + time * 1.18);
                    const level = 0.19 + carrier * (0.65 + 0.35 * Math.sin(Math.PI * u));
                    const light = Math.max(0, 1 - Math.abs(x - center) / (width * 0.41));
                    const length = (0.18 + 0.71 * level) * height;
                    const top = baseline - length;
                    const opacity = (0.16 + 0.49 * light) * Math.sin(Math.PI * (0.1 + 0.88 * u));
                    const widthOfBand = pitch * (i % 3 === 0 ? 0.43 : 0.60);
                    const radius = widthOfBand / 2;
                    const bandHeight = length + height * 0.15;
                    ctx.save();
                    ctx.translate(x, top);
                    ctx.scale(1, bandHeight);
                    ctx.globalAlpha = opacity;
                    ctx.fillStyle = verticalBrush(ctx, "spectrum", i, count, primary, secondary);
                    ctx.beginPath();
                    ctx.roundedRect(-radius, 0, widthOfBand, 1, radius, radius / bandHeight);
                    ctx.fill();
                    ctx.restore();
                }
            }

            function starfield(ctx) {
                wash(ctx, 0.10);
                glow(ctx, width * 0.77, height * 0.45, height * 1.55, secondary, 0.26);
                glow(ctx, width * 0.28, height * 0.84, height * 0.89, primary, 0.14);

                const count = Math.max(16, Math.min(32, Math.round(width / (10 * root.s))));
                for (let index = 0; index < count; index++) {
                    // Incommensurate steps distribute stars without changing their seed while drawing.
                    const depth = (index % 5) / 4;
                    const u = (index * 0.618033989 + 0.21 + time * (0.006 + depth * 0.008)) % 1;
                    const v = (index * 0.381966011 + index * index * 0.017 + 0.19) % 1;
                    const x = u * width;
                    const y = (0.12 + 0.76 * v) * height;
                    const twinkle = 0.70 + 0.30 * Math.sin(time * (1.25 + depth) + index * 2.4);
                    const fade = Math.min(1, 10 * u, 10 * (1 - u)) * (0.58 + 0.42 * u);
                    const sparkle = index % 9 === 4;
                    const color = mix(index % 2 === 0 ? primary : secondary, frost, 0.56);
                    const brightness = fade * twinkle * (0.36 + depth * 0.34);
                    const radius = (0.48 + depth * 0.62) * root.s;
                    if (sparkle) {
                        glow(ctx, x, y, 5.5 * root.s, color, brightness * 0.45);
                        ctx.strokeStyle = tint(color, brightness * 0.60);
                        ctx.lineWidth = Math.max(0.65, 0.62 * root.s);
                        ctx.beginPath();
                        ctx.moveTo(x - 3.1 * root.s, y);
                        ctx.lineTo(x + 3.1 * root.s, y);
                        ctx.moveTo(x, y - 2.5 * root.s);
                        ctx.lineTo(x, y + 2.5 * root.s);
                        ctx.stroke();
                    }
                    disc(ctx, x, y, radius);
                    ctx.fillStyle = tint(color, brightness);
                    ctx.fill();
                }
            }

            function particles(ctx) {
                wash(ctx, 0.10);
                const size = Math.min(height, width * 0.43);
                for (let index = 0; index < orbs.length; index++) {
                    const orb = orbs[index];
                    const phase = time * orb[3] + index * 1.14;
                    const cx = width * orb[0] + size * 0.20 * Math.sin(phase);
                    const cy = height * orb[1] + size * 0.15 * Math.cos(phase * 0.82);
                    const radius = size * orb[2];
                    const color = index % 2 === 0 ? primary : secondary;
                    const rim = mix(color, frost, 0.32);
                    const front = index >= 3;
                    const sphere = ctx.createRadialGradient(cx - radius * 0.29, cy - radius * 0.35, 0,
                                                           cx, cy, radius);
                    sphere.addColorStop(0, tint(rim, front ? 0.52 : 0.35));
                    sphere.addColorStop(0.18, tint(color, front ? 0.36 : 0.23));
                    sphere.addColorStop(0.59, tint(color, 0.10));
                    sphere.addColorStop(0.88, tint(color, 0.23));
                    sphere.addColorStop(0.96, tint(rim, front ? 0.44 : 0.25));
                    sphere.addColorStop(1, tint(color, 0));
                    disc(ctx, cx, cy, radius);
                    ctx.fillStyle = sphere;
                    ctx.fill();
                }
            }

            function neon(ctx, radius) {
                wash(ctx, 0.11);
                const pad = Math.min(2.6 * root.s, height * 0.12, width * 0.12);
                const innerHeight = height - pad * 2;
                const innerWidth = width - pad * 2;
                const innerRadius = Math.max(0, Math.min(radius - pad, innerWidth / 2, innerHeight / 2));
                const drift = 0.50 + 0.24 * Math.sin(time * 0.78);
                const tube = ctx.createLinearGradient(0, height * 0.75, width, height * 0.20);
                tube.addColorStop(0, tint(primary, 0.77));
                tube.addColorStop(drift, tint(mix(mix(primary, secondary, drift), frost, 0.45), 0.92));
                tube.addColorStop(1, tint(secondary, 0.77));

                ctx.beginPath();
                ctx.roundedRect(pad, pad, innerWidth, innerHeight, innerRadius, innerRadius);
                ctx.strokeStyle = tube;
                ctx.globalAlpha = 0.11;
                ctx.lineWidth = 11 * root.s;
                ctx.stroke();
                ctx.globalAlpha = 0.22;
                ctx.lineWidth = 5 * root.s;
                ctx.stroke();
                ctx.globalAlpha = 0.58;
                ctx.lineWidth = 2.3 * root.s;
                ctx.stroke();
                ctx.globalAlpha = 1;
                ctx.lineWidth = Math.max(0.7, 0.95 * root.s);
                ctx.stroke();
            }

            onPaint: {
                const ctx = getContext("2d");
                ctx.clearRect(0, 0, width, height);
                if (width <= 6 || height <= 6) return;
                const radius = Math.min(mfx.cornerRadius, width / 2, height / 2);
                ctx.save();
                ctx.beginPath();
                ctx.roundedRect(0, 0, width, height, radius, radius);
                ctx.clip();
                switch (mfx.effectKind) {
                case "aurora": aurora(ctx); break;
                case "orbit": orbit(ctx); break;
                case "starfield": starfield(ctx); break;
                case "spectrum": spectrum(ctx); break;
                case "particles": particles(ctx); break;
                case "neon": neon(ctx, radius); break;
                }
                ctx.restore();
            }
        }

        // The wave keeps its existing paths and phase speed.
        Canvas {
            id: waveCanvas
            width: visible ? parent.width : 0
            height: visible ? parent.height : 0
            visible: root.effectsVisible && mfx.opacity > 0 && mfx.visible && mfx.effectKind === "wave"
            property real phase: 0.0
            FrameAnimation {
                running: mfx.activeAnim && mfx.effectKind === "wave"
                onTriggered: {
                    waveCanvas.phase += 3.333 * Math.min(0.05, Math.max(0.002, frameTime));
                    waveCanvas.requestPaint();
                }
            }
            onWidthChanged: if (visible) requestPaint()
            onHeightChanged: if (visible) requestPaint()
            onPaint: {
                var ctx = getContext("2d");
                ctx.clearRect(0, 0, width, height);
                if (width <= 0 || height <= 0) return;
                ctx.save();
                ctx.beginPath();
                ctx.roundedRect(0, 0, width, height, mfx.cornerRadius, mfx.cornerRadius);
                ctx.clip();

                var waves = [
                    { amp: height * 0.16, freq: 0.026, speed: 1.0, base: height * 0.62, col: mfx.col1, alpha: 0.26 },
                    { amp: height * 0.13, freq: 0.034, speed: -1.35, base: height * 0.68, col: mfx.col2, alpha: 0.24 },
                    { amp: height * 0.10, freq: 0.045, speed: 1.7, base: height * 0.74, col: mfx.col1, alpha: 0.18 }
                ];
                for (var w = 0; w < waves.length; w++) {
                    var cfg = waves[w];
                    ctx.beginPath();
                    ctx.moveTo(0, height);
                    for (var x = 0; x <= width; x += 6) {
                        var y = cfg.base + Math.sin(x * cfg.freq + phase * cfg.speed + w * 1.4) * cfg.amp;
                        ctx.lineTo(x, y);
                    }
                    ctx.lineTo(width, height);
                    ctx.closePath();
                    ctx.fillStyle = Qt.rgba(cfg.col.r, cfg.col.g, cfg.col.b, cfg.alpha);
                    ctx.fill();
                }
                ctx.restore();
            }
        }
    }

    // Crisp Vector System Icon Component (Pure cached SVG Image — zero Canvas/Context2D RAM!)
    component SysIcon: Image {
        id: sic
        property string kind: "wifi"
        property color iconColor: "#f8fafc"
        width: 14 * root.s
        height: 14 * root.s
        fillMode: Image.PreserveAspectFit
        smooth: true
        asynchronous: true
        sourceSize.width: Math.max(24, Math.ceil(width * 2))
        sourceSize.height: Math.max(24, Math.ceil(height * 2))

        function svgFor(k, colStr) {
            var body = "";
            if (k === "wifi" || k === "wifi-3") {
                body = "<circle cx='12' cy='19' r='1.7' fill='" + colStr + "'/>"
                     + "<path d='M8.5 15.5a5 5 0 0 1 7 0M5.2 12.2a9.5 9.5 0 0 1 13.6 0M2 9a14 14 0 0 1 20 0' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round'/>";
            } else if (k === "wifi-2") {
                body = "<circle cx='12' cy='19' r='1.7' fill='" + colStr + "'/>"
                     + "<path d='M8.5 15.5a5 5 0 0 1 7 0M5.2 12.2a9.5 9.5 0 0 1 13.6 0' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round'/>"
                     + "<path d='M2 9a14 14 0 0 1 20 0' fill='none' stroke='" + colStr + "' stroke-opacity='0.26' stroke-width='2.1' stroke-linecap='round'/>";
            } else if (k === "wifi-1") {
                body = "<circle cx='12' cy='19' r='1.7' fill='" + colStr + "'/>"
                     + "<path d='M8.5 15.5a5 5 0 0 1 7 0' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round'/>"
                     + "<path d='M5.2 12.2a9.5 9.5 0 0 1 13.6 0M2 9a14 14 0 0 1 20 0' fill='none' stroke='" + colStr + "' stroke-opacity='0.26' stroke-width='2.1' stroke-linecap='round'/>";
            } else if (k === "wifi-0") {
                body = "<circle cx='12' cy='19' r='1.7' fill='" + colStr + "' fill-opacity='0.65'/>"
                     + "<path d='M8.5 15.5a5 5 0 0 1 7 0M5.2 12.2a9.5 9.5 0 0 1 13.6 0M2 9a14 14 0 0 1 20 0' fill='none' stroke='" + colStr + "' stroke-opacity='0.32' stroke-width='2.1' stroke-linecap='round'/>";
            } else if (k === "wifi-off") {
                body = "<circle cx='12' cy='19' r='1.6' fill='" + colStr + "' fill-opacity='0.55'/>"
                     + "<path d='M8.5 15.5a5 5 0 0 1 7 0M5.2 12.2a9.5 9.5 0 0 1 13.6 0M2 9a14 14 0 0 1 20 0' fill='none' stroke='" + colStr + "' stroke-opacity='0.35' stroke-width='2.0' stroke-linecap='round'/>"
                     + "<path d='M4 4l16 16' fill='none' stroke='" + colStr + "' stroke-width='2.2' stroke-linecap='round'/>";
            } else if (k === "bluetooth") {
                body = "<path d='M7 7l10 10-5 5V2l5 5L7 17' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round' stroke-linejoin='round'/>";
            } else if (k === "clock") {
                body = "<circle cx='12' cy='12' r='9' fill='none' stroke='" + colStr + "' stroke-width='2.1'/>"
                     + "<path d='M12 6.5V12l4 2.5' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round' stroke-linejoin='round'/>";
            } else if (k === "volume" || k === "volume-low" || k === "mute") {
                body = "<path d='M3 9h4l5-4v14l-5-4H3z' fill='" + colStr + "'/>";
                if (k === "mute") {
                    body += "<path d='M16 9l5 6m0-6l-5 6' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round'/>";
                } else if (k === "volume-low") {
                    body += "<path d='M15.5 8.5a5 5 0 0 1 0 7' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round'/>";
                } else {
                    body += "<path d='M15.5 8.5a5 5 0 0 1 0 7M18.5 5.5a9.2 9.2 0 0 1 0 13' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round'/>";
                }
            } else if (k === "brightness") {
                body = "<circle cx='12' cy='12' r='4.5' fill='" + colStr + "'/>"
                     + "<path d='M12 2v2.5M12 19.5V22M2 12h2.5M19.5 12H22M4.9 4.9l1.8 1.8M17.3 17.3l1.8 1.8M19.1 4.9l-1.8 1.8M6.7 17.3l-1.8 1.8' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round'/>";
            } else if (k === "moon" || k === "nightlight") {
                body = "<path d='M20.5 14.5A8.5 8.5 0 0 1 9.5 3.5a8.5 8.5 0 1 0 11 11z' fill='" + colStr + "'/>";
                if (k === "nightlight") {
                    body += "<circle cx='18' cy='6' r='1.7' fill='" + colStr + "'/>";
                }
            } else if (k === "power") {
                body = "<path d='M12 3v8M17.5 6.5a8 8 0 1 1-11 0' fill='none' stroke='" + colStr + "' stroke-width='2.2' stroke-linecap='round'/>";
            } else if (k === "lock") {
                body = "<rect x='5' y='11' width='14' height='10' rx='2' fill='" + colStr + "'/>"
                     + "<path d='M8 11V7a4 4 0 0 1 8 0v4' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round'/>";
            } else if (k === "reboot") {
                body = "<path d='M20 12a8 8 0 1 1-2.4-5.7' fill='none' stroke='" + colStr + "' stroke-width='2.2' stroke-linecap='round'/>"
                     + "<path d='M20 3v5h-5' fill='none' stroke='" + colStr + "' stroke-width='2.2' stroke-linecap='round' stroke-linejoin='round'/>";
            } else if (k === "back") {
                body = "<path d='M15 5l-7 7 7 7' fill='none' stroke='" + colStr + "' stroke-width='2.3' stroke-linecap='round' stroke-linejoin='round'/>";
            } else if (k === "settings") {
                body = "<circle cx='12' cy='12' r='3.5' fill='none' stroke='" + colStr + "' stroke-width='2.1'/>"
                     + "<path d='M12 2.5v2.5M12 19v2.5M2.5 12H5M19 12h2.5M5.3 5.3l1.8 1.8M16.9 16.9l1.8 1.8M18.7 5.3l-1.8 1.8M7.1 16.9l-1.8 1.8' fill='none' stroke='" + colStr + "' stroke-width='2.2' stroke-linecap='round'/>";
            } else if (k === "close") {
                body = "<path d='M6 6l12 12M18 6L6 18' fill='none' stroke='" + colStr + "' stroke-width='2.3' stroke-linecap='round'/>";
            } else if (k === "music") {
                body = "<circle cx='7' cy='17.5' r='2.8' fill='" + colStr + "'/><circle cx='17' cy='15.5' r='2.8' fill='" + colStr + "'/>"
                     + "<path d='M9.5 17.5V6l10-2v11.5' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round' stroke-linejoin='round'/>";
            } else if (k === "bell") {
                body = "<path d='M18 16H6l1.5-2.5V10a4.5 4.5 0 0 1 9 0v3.5z' fill='" + colStr + "'/>"
                     + "<path d='M10 18a2 2 0 0 0 4 0' fill='" + colStr + "'/>";
            } else if (k === "search") {
                body = "<circle cx='10.5' cy='10.5' r='6.5' fill='none' stroke='" + colStr + "' stroke-width='2.2'/>"
                     + "<path d='M15.5 15.5L21 21' fill='none' stroke='" + colStr + "' stroke-width='2.2' stroke-linecap='round'/>";
            } else if (k === "hotspot") {
                body = "<circle cx='12' cy='12.5' r='2.2' fill='" + colStr + "'/>"
                     + "<path d='M8.2 8.7a5.4 5.4 0 0 0 0 7.6M15.8 8.7a5.4 5.4 0 0 1 0 7.6M5.2 5.7a9.6 9.6 0 0 0 0 13.6M18.8 5.7a9.6 9.6 0 0 1 0 13.6' fill='none' stroke='" + colStr + "' stroke-width='2.0' stroke-linecap='round'/>";
            } else if (k === "airplane") {
                body = "<path d='M12 2l2 6.5 7 3.5v2l-7-1.8v5l2.5 2v1.5L12 19.5 7.5 20.7v-1.5l2.5-2v-5L3 14v-2l7-3.5z' fill='" + colStr + "'/>";
            } else if (k === "dnd") {
                body = "<circle cx='12' cy='12' r='9' fill='none' stroke='" + colStr + "' stroke-width='2.2'/>"
                     + "<rect x='7' y='10.6' width='10' height='2.8' rx='1' fill='" + colStr + "'/>";
            } else if (k === "edit") {
                body = "<path d='M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4L16.5 3.5z' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round' stroke-linejoin='round'/>";
            } else if (k === "battery" || k === "charging") {
                body = "<rect x='2.5' y='6.5' width='16.5' height='11' rx='2' fill='none' stroke='" + colStr + "' stroke-width='2.0'/>"
                     + "<rect x='19.5' y='9.5' width='2.2' height='5' rx='0.8' fill='" + colStr + "'/>";
                if (k === "charging") {
                    body += "<path d='M12 7.8L8.8 12.4h3l-1 4.2 3.8-5.2h-3z' fill='" + colStr + "'/>";
                } else {
                    body += "<rect x='4.8' y='8.8' width='11.8' height='6.4' rx='1' fill='" + colStr + "'/>";
                }
            } else if (k === "caffeine") {
                body = "<path d='M4.5 9.5h11v4.8a4.5 4.5 0 0 1-4.5 4.5H9a4.5 4.5 0 0 1-4.5-4.5V9.5z' fill='" + colStr + "'/>"
                     + "<path d='M15.5 10.5h1.8a2.2 2.2 0 0 1 0 4.4h-1.8M7.8 3.6c0 1.4 1.3 1.4 1.3 2.8M11.8 3.6c0 1.4 1.3 1.4 1.3 2.8' fill='none' stroke='" + colStr + "' stroke-width='1.9' stroke-linecap='round'/>";
            } else if (k === "power-saver") {
                body = "<path d='M19.2 4.2C11.2 4.2 5.2 9.6 5.2 17c0 1.1.3 2.1.8 2.9 4.4-4.4 8-6.4 11-7.4-2.5 2-5.1 4.2-7.2 7.2 6-0.2 10.2-5.5 9.4-15.5z' fill='" + colStr + "'/>";
            } else if (k === "power-balanced") {
                body = "<path d='M4.5 17.5a9 9 0 1 1 15 0' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round'/>"
                     + "<path d='M12 13.5l2.6-5.5' fill='none' stroke='" + colStr + "' stroke-width='2.2' stroke-linecap='round'/>"
                     + "<circle cx='12' cy='13.8' r='1.9' fill='" + colStr + "'/>";
            } else if (k === "power-perf") {
                body = "<path d='M13.2 2.2L5.8 13.2h5.4L9.8 21.8l8.6-11.2h-5.4z' fill='" + colStr + "'/>";
            } else if (k === "rotate") {
                body = "<rect x='5' y='4.5' width='10.5' height='15' rx='2' fill='none' stroke='" + colStr + "' stroke-width='2.0'/>"
                     + "<path d='M18.8 8.5a5 5 0 0 1 0 7m0 0l-2-1.8m2 1.8l1.8-2' fill='none' stroke='" + colStr + "' stroke-width='1.9' stroke-linecap='round' stroke-linejoin='round'/>";
            }
            var svg = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'>" + body + "</svg>";
            return "data:image/svg+xml;utf8," + encodeURIComponent(svg);
        }

        source: svgFor(sic.kind, String(sic.iconColor))
    }

    component MediaIcon: Image {
        id: ic
        property string kind: "play"
        property color iconColor: "#ffffff"
        width: 12 * root.s
        height: 12 * root.s
        anchors.centerIn: parent
        fillMode: Image.PreserveAspectFit
        smooth: true
        asynchronous: true
        sourceSize.width: Math.max(24, Math.ceil(width * 2))
        sourceSize.height: Math.max(24, Math.ceil(height * 2))

        function svgFor(k, colStr) {
            var body = "";
            if (k === "play") {
                body = "<path d='M6 4l14 8-14 8z' fill='" + colStr + "'/>";
            } else if (k === "pause") {
                body = "<rect x='5' y='4' width='5' height='16' rx='1' fill='" + colStr + "'/><rect x='14' y='4' width='5' height='16' rx='1' fill='" + colStr + "'/>";
            } else if (k === "prev") {
                body = "<rect x='4' y='4.5' width='3.5' height='15' rx='1' fill='" + colStr + "'/><path d='M20 4.5L9 12l11 7.5z' fill='" + colStr + "'/>";
            } else if (k === "next") {
                body = "<path d='M4 4.5L15 12 4 19.5z' fill='" + colStr + "'/><rect x='16.5' y='4.5' width='3.5' height='15' rx='1' fill='" + colStr + "'/>";
            }
            var svg = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'>" + body + "</svg>";
            return "data:image/svg+xml;utf8," + encodeURIComponent(svg);
        }

        source: svgFor(ic.kind, String(ic.iconColor))
    }

    component MarqueeText: Item {
        id: mq
        property string text: ""
        property color color: Bridge.textColor
        property real fontPixelSize: 10 * root.s
        property bool fontBold: false
        property bool fontStrikeout: false
        property string fontFamily: root.defaultFontFamily
        property int horizontalAlignment: Text.AlignLeft

        implicitWidth: mqTxt.implicitWidth
        implicitHeight: mqTxt.implicitHeight
        height: mqTxt.implicitHeight
        clip: mq.overflows

        readonly property real travelPx: Math.max(0, mqTxt.implicitWidth - mq.width + 4 * root.s)
        readonly property bool overflows: mq.visible && mq.width > 6 && (mqTxt.implicitWidth > mq.width + 1.5)
        readonly property bool shouldAnimate: mq.overflows
            && !Bridge.reduceMotion
            && root.mode !== "hidden"
            && !root.fsMasked

        Text {
            id: mqTxt
            x: 0
            y: Math.round((mq.height - implicitHeight) * 0.5)
            width: mq.overflows ? implicitWidth : mq.width
            text: mq.text
            color: mq.color
            font.family: mq.fontFamily
            font.pixelSize: mq.fontPixelSize
            font.bold: mq.fontBold
            font.strikeout: mq.fontStrikeout
            horizontalAlignment: mq.overflows ? Text.AlignLeft : mq.horizontalAlignment
            elide: mq.shouldAnimate ? Text.ElideNone : (mq.overflows ? Text.ElideRight : Text.ElideNone)
            maximumLineCount: 1
        }

        SequentialAnimation {
            id: mqAnim
            running: mq.shouldAnimate
            loops: Animation.Infinite

            PauseAnimation { duration: 1100 }
            NumberAnimation {
                target: mqTxt
                property: "x"
                from: 0
                to: -mq.travelPx
                duration: Math.max(900, Math.round((mq.travelPx / Math.max(12, 28 * root.s)) * 1000))
                easing.type: Easing.InOutSine
            }
            PauseAnimation { duration: 950 }
            NumberAnimation {
                target: mqTxt
                property: "x"
                from: -mq.travelPx
                to: 0
                duration: Math.max(800, Math.round((mq.travelPx / Math.max(12, 34 * root.s)) * 1000))
                easing.type: Easing.InOutSine
            }
        }

        onTextChanged: {
            mqTxt.x = 0;
            if (mq.shouldAnimate) {
                mqAnim.restart();
            }
        }
        onShouldAnimateChanged: {
            if (!mq.shouldAnimate) {
                mqTxt.x = 0;
            }
        }
        onWidthChanged: {
            if (!mq.overflows) {
                mqTxt.x = 0;
            }
        }
    }

    // Mini In-Island Animated Switch (used inside Bluetooth Settings menu)
    component MiniSwitch: Rectangle {
        id: msw
        property bool checked: false
        signal toggled()
        width: 34 * root.s
        height: 18 * root.s
        radius: 9 * root.s
        color: checked ? root.accentCol : Qt.rgba(1, 1, 1, 0.16)
        Behavior on color { ColorAnimation { duration: 140 } }

        Rectangle {
            width: 14 * root.s
            height: 14 * root.s
            radius: 7 * root.s
            y: 2 * root.s
            x: msw.checked ? (msw.width - width - 2 * root.s) : (2 * root.s)
            color: msw.checked ? "#0d0e13" : "#cbd5e1"
            Behavior on x { NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
        }

        MouseArea {
            anchors.fill: parent
            onClicked: msw.toggled()
        }
    }

    component MediaCover: Rectangle {
        id: cover
        property real artInset: 0
        property real fallbackIconSize: 16
        readonly property string artUrl: Bridge.trackArt !== "" ? Bridge.trackArt : Bridge.playerIconUrl

        radius: width * 0.29
        color: Qt.rgba(1, 1, 1, 0.10)

        Image {
            id: art
            anchors.fill: parent
            anchors.margins: cover.artInset
            source: cover.artUrl !== "" ? "image://media-cover/" + encodeURIComponent(cover.artUrl) : ""
            asynchronous: true
            sourceSize: root.coverThumbnailSize
            visible: status === Image.Ready
        }

        SysIcon {
            anchors.centerIn: parent
            kind: "music"
            iconColor: root.accentCol
            width: cover.fallbackIconSize
            height: width
            visible: art.status !== Image.Ready
        }
    }

    // Reusable Interactive Media Seek / Progress Bar Component
    component MediaSeekBar: Item {
        id: msb
        readonly property real timeLabelInset: 10 * root.s
        width: parent.width
        height: 14 * root.s

        Text {
            id: msbPosTxt
            anchors.left: parent.left
            anchors.leftMargin: msb.timeLabelInset
            anchors.verticalCenter: parent.verticalCenter
            text: Bridge.trackPosText
            color: "#cbd5e1"
            font.pixelSize: 8.8 * root.s
            font.bold: true
            width: 28 * root.s
        }

        Text {
            id: msbLenTxt
            anchors.right: parent.right
            anchors.rightMargin: msb.timeLabelInset
            anchors.verticalCenter: parent.verticalCenter
            text: Bridge.trackLenText
            color: "#94a3b8"
            font.pixelSize: 8.8 * root.s
            font.bold: true
            width: 28 * root.s
            horizontalAlignment: Text.AlignRight
        }

        Item {
            id: msbTrackWrap
            anchors.left: msbPosTxt.right
            anchors.right: msbLenTxt.left
            anchors.leftMargin: 6 * root.s
            anchors.rightMargin: 6 * root.s
            height: parent.height
            anchors.verticalCenter: parent.verticalCenter

            Rectangle {
                id: msbTrack
                width: parent.width
                height: 4.5 * root.s
                radius: 2.25 * root.s
                anchors.verticalCenter: parent.verticalCenter
                color: Qt.rgba(1, 1, 1, 0.18)

                property real ratio: Math.max(0.0, Math.min(1.0, Bridge.trackProgressRatio))

                Rectangle {
                    width: parent.width * parent.ratio
                    height: parent.height
                    radius: parent.radius
                    color: root.mediaColor1
                }

                Rectangle {
                    width: (msbMouse.containsMouse || msbMouse.pressed ? 10 : 7) * root.s
                    height: width
                    radius: width / 2
                    x: Math.max(0, Math.min(parent.width - width, parent.width * parent.ratio - width / 2))
                    anchors.verticalCenter: parent.verticalCenter
                    color: "#ffffff"
                    border.width: 1
                    border.color: root.mediaColor1
                }
            }

            MouseArea {
                id: msbMouse
                anchors.fill: parent
                hoverEnabled: true
                preventStealing: true
                onPressed: function(mouse) {
                    if (width > 0) {
                        Bridge.seekMediaRatio(Math.max(0.0, Math.min(1.0, mouse.x / width)));
                    }
                }
                onPositionChanged: function(mouse) {
                    if (pressed && width > 0) {
                        Bridge.seekMediaRatio(Math.max(0.0, Math.min(1.0, mouse.x / width)));
                    }
                }
            }
        }
    }

    // Reusable Control Center search box (placed in the header when system stats are hidden, below it otherwise)
    component CcSearchBar: Rectangle {
        id: csb
        property alias input: csbInput
        height: 30 * root.s
        radius: 10 * root.s
        color: Qt.rgba(1, 1, 1, 0.08)
        border.width: csbInput.activeFocus || Bridge.searchQuery !== "" ? 1 : 0
        border.color: root.accentCol

        Item {
            anchors.fill: parent
            anchors.leftMargin: 10 * root.s
            anchors.rightMargin: 8 * root.s

            SysIcon {
                id: csbIcon
                kind: "search"
                iconColor: root.accentCol
                width: 13 * root.s
                height: 13 * root.s
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
            }

            Rectangle {
                id: csbClear
                width: 18 * root.s
                height: 18 * root.s
                radius: 9 * root.s
                color: Qt.rgba(1, 1, 1, 0.14)
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                visible: Bridge.searchQuery !== ""
                SysIcon {
                    anchors.centerIn: parent
                    kind: "close"
                    iconColor: Bridge.textColor
                    width: 9.5 * root.s
                    height: 9.5 * root.s
                }
                MouseArea {
                    anchors.fill: parent
                    onClicked: Bridge.clearSearch()
                }
            }

            Text {
                anchors.left: csbIcon.right
                anchors.right: csbClear.left
                anchors.leftMargin: 8 * root.s
                anchors.rightMargin: 6 * root.s
                anchors.verticalCenter: parent.verticalCenter
                text: Bridge.tr.search_placeholder || "Uygulama veya komut ara..."
                color: "#94a3b8"
                font.pixelSize: 10.5 * root.s
                elide: Text.ElideRight
                visible: Bridge.searchQuery === ""
            }

            TextInput {
                id: csbInput
                anchors.left: csbIcon.right
                anchors.right: csbClear.left
                anchors.leftMargin: 8 * root.s
                anchors.rightMargin: 6 * root.s
                anchors.verticalCenter: parent.verticalCenter
                color: Bridge.textColor
                font.pixelSize: 10.5 * root.s
                font.bold: true
                clip: true
                selectByMouse: true
                text: Bridge.searchQuery
                onTextEdited: {
                    root.searchSelIdx = 0;
                    root.ctxSearchIdx = -1;
                    Bridge.setSearchQuery(text);
                }
                Keys.onPressed: function(event) {
                    if (event.key === Qt.Key_Escape) {
                        if (Bridge.searchQuery !== "") {
                            Bridge.clearSearch();
                        } else {
                            Bridge.closeControlCenter();
                        }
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
    }

    // Unified Customizable Quick Tile Component (supports all system toggles, smart Wi-Fi/BT, animated icons & 6 click animations!)
    Component {
        id: iconPopAnim
        ParallelAnimation {
            id: motion
            required property Item tile
            onFinished: { tile.releaseMotion(motion); destroy(); }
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
            onFinished: { tile.releaseMotion(motion); destroy(); }
            NumberAnimation { target: motion.tile; property: "animScale"; from: 1.0; to: 0.86; duration: Math.round(motion.tile.animMs * 0.28); easing.type: Easing.OutQuad }
            NumberAnimation { target: motion.tile; property: "animScale"; to: 1.0; duration: Math.round(motion.tile.animMs * 0.72); easing.type: Easing.OutBack; easing.overshoot: 2.2 }
        }
    }

    Component {
        id: btnPulseAnim
        ParallelAnimation {
            id: motion
            required property Item tile
            onFinished: { tile.releaseMotion(motion); destroy(); }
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
            onFinished: { tile.releaseMotion(motion); destroy(); }
            NumberAnimation { target: motion.tile; property: "animFlipX"; from: 1.0; to: 0.08; duration: Math.round(motion.tile.animMs * 0.45); easing.type: Easing.InQuad }
            NumberAnimation { target: motion.tile; property: "animFlipX"; to: 1.0; duration: Math.round(motion.tile.animMs * 0.55); easing.type: Easing.OutBack; easing.overshoot: 1.3 }
        }
    }

    Component {
        id: btnGlowAnim
        SequentialAnimation {
            id: motion
            required property Item tile
            onFinished: { tile.releaseMotion(motion); destroy(); }
            NumberAnimation { target: motion.tile; property: "animGlowAlpha"; from: 0.0; to: 0.68; duration: Math.round(motion.tile.animMs * 0.28); easing.type: Easing.OutQuad }
            NumberAnimation { target: motion.tile; property: "animGlowAlpha"; to: 0.0; duration: Math.round(motion.tile.animMs * 0.72); easing.type: Easing.OutCubic }
        }
    }

    Component {
        id: btnShakeAnim
        SequentialAnimation {
            id: motion
            required property Item tile
            onFinished: { tile.releaseMotion(motion); destroy(); }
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
            onFinished: { tile.releaseMotion(motion); destroy(); }
            NumberAnimation { target: motion.tile; property: "animScale"; from: 1.0; to: 0.91; duration: Math.round(motion.tile.animMs * 0.38); easing.type: Easing.OutQuad }
            NumberAnimation { target: motion.tile; property: "animScale"; to: 1.0; duration: Math.round(motion.tile.animMs * 0.62); easing.type: Easing.OutCubic }
        }
    }

    readonly property var tileAnimations: ({
        bounce: btnBounceAnim, pulse: btnPulseAnim, flip: btnFlipAnim,
        glow: btnGlowAnim, shake: btnShakeAnim, press: btnPressAnim
    })

    component DynamicQuickTile: Rectangle {
        id: dqt
        property string tileId: "wifi"
        property string tileStyle: "normal"
        property string pageKey: "controls"
        property int tileIndex: 0
        property int tileCount: 4
        property int gridCols: 4
        property real cellW: 72 * root.s

        readonly property bool showLabel: Bridge.showCcTileLabels || root.ccEditMode
        readonly property bool hasBtBat: tileId === "bluetooth" && Bridge.btOn && Bridge.btConnectedCount > 0 && Bridge.btBatteryPct >= 0
        readonly property int animMs: Math.max(80, Math.min(800, Bridge.ccBtnAnimSpeedMs || 240))
        readonly property string animStyle: Bridge.reduceMotion ? "none" : (Bridge.ccBtnAnim || "bounce")

        property real animScale: 1.0
        property real animFlipX: 1.0
        property real animOffsetX: 0.0
        property real animGlowAlpha: 0.0
        property real animPulseProg: 0.0
        property real iconRot: 0.0
        property real iconScale: 1.0
        property real iconOffsetY: 0.0

        readonly property bool isActive: {
            if (tileId === "wifi") return Bridge.wifiOn;
            if (tileId === "bluetooth") return Bridge.btOn;
            if (tileId === "mute") return Bridge.volMuted;
            if (tileId === "powerprofile") return Bridge.powerProfile === "performance" || Bridge.powerProfile === "power-saver";
            if (tileId === "caffeine") return Bridge.caffeineOn;
            if (tileId === "theme") return false;
            if (tileId === "hotspot") return Bridge.hotspotOn;
            if (tileId === "nightlight") return Bridge.nightLightOn;
            if (tileId === "airplane") return Bridge.airplaneOn;
            if (tileId === "dnd") return Bridge.dndOn;
            return false;
        }

        property bool initialized: false
        Component.onCompleted: initialized = true
        onIsActiveChanged: {
            if (initialized && !Bridge.reduceMotion && root.mode === "control_center") {
                playIcon();
            }
        }

        readonly property string iconKind: {
            if (tileId === "wifi") {
                if (!Bridge.wifiOn) return "wifi-off";
                if (Bridge.wifiSsid === "") return "wifi-0";
                if (Bridge.wifiSignalPct >= 67) return "wifi-3";
                if (Bridge.wifiSignalPct >= 34) return "wifi-2";
                return "wifi-1";
            }
            if (tileId === "bluetooth") return "bluetooth";
            if (tileId === "mute") return Bridge.volMuted ? "mute" : "volume";
            if (tileId === "powerprofile") {
                if (Bridge.powerProfile === "power-saver") return "power-saver";
                if (Bridge.powerProfile === "performance") return "power-perf";
                return "power-balanced";
            }
            if (tileId === "caffeine") return "caffeine";
            if (tileId === "theme") return Bridge.darkTheme ? "moon" : "brightness";
            if (tileId === "hotspot") return "hotspot";
            if (tileId === "nightlight") return "nightlight";
            if (tileId === "airplane") return "airplane";
            if (tileId === "dnd") return "dnd";
            return "wifi";
        }

        readonly property string tileLabel: {
            if (tileId === "wifi") {
                var wLbl = (Bridge.wifiOn && Bridge.wifiSsid !== "") ? Bridge.wifiSsid : (Bridge.tr.wifi || "Wi-Fi");
                return wLbl + " ▾";
            }
            if (tileId === "bluetooth") {
                if (!Bridge.btOn || Bridge.btConnectedCount <= 0) return (Bridge.tr.bluetooth || "Bluetooth") + " ▾";
                if (Bridge.btConnectedCount === 1 && Bridge.btConnectedName !== "") return Bridge.btConnectedName + " ▾";
                return Bridge.btConnectedCount + " " + (Bridge.tr.devices_suffix || "Cihaz") + " ▾";
            }
            if (tileId === "mute") return Bridge.volMuted ? (Bridge.tr.silent || "Sessiz") : (Bridge.tr.sound_on || "Ses Açık");
            if (tileId === "powerprofile") {
                if (Bridge.powerProfile === "power-saver") return Bridge.tr.power_saver || "Tasarruf";
                if (Bridge.powerProfile === "performance") return Bridge.tr.power_perf || "Performans";
                return Bridge.tr.power_balanced || "Dengeli";
            }
            if (tileId === "caffeine") return Bridge.tr.caffeine || "Uyanık Tut";
            if (tileId === "theme") return Bridge.darkTheme ? (Bridge.tr.dark || "Koyu") : (Bridge.tr.light || "Açık");
            if (tileId === "hotspot") return Bridge.tr.hotspot || "Hotspot";
            if (tileId === "nightlight") return Bridge.tr.night_light || "Gece Işığı";
            if (tileId === "airplane") return Bridge.tr.airplane || "Uçak Modu";
            if (tileId === "dnd") return Bridge.tr.dnd || "Rahatsız Etme";
            return tileId;
        }

        readonly property color fgColor: {
            if (tileId === "mute" && Bridge.volMuted) return Bridge.textColor;
            if (tileId === "theme") return Bridge.textColor;
            if (tileId === "powerprofile" && Bridge.powerProfile === "balanced") return Bridge.textColor;
            return isActive ? "#0d0e13" : Bridge.textColor;
        }

        readonly property color icColor: {
            if (tileId === "mute" && Bridge.volMuted) return Bridge.textColor;
            if (tileId === "theme") return Bridge.darkTheme ? root.accentCol : "#fbbf24";
            if (tileId === "powerprofile" && Bridge.powerProfile === "balanced") return root.accentCol;
            return isActive ? "#0d0e13" : Bridge.textColor;
        }

        width: Math.max(40 * root.s, dqt.cellW)
        height: (dqt.showLabel
            ? (tileStyle === "compact" ? 34 : (tileStyle === "large" ? 40 : 44))
            : (tileStyle === "compact" ? 30 : 36)) * root.s + (root.ccEditMode ? 16 * root.s : 0)
        radius: 11 * root.s
        color: {
            if (tileId === "mute" && Bridge.volMuted) return "#f43f5e";
            if (tileId === "powerprofile") {
                if (Bridge.powerProfile === "power-saver") return "#10b981";
                if (Bridge.powerProfile === "performance") return root.accentCol;
                return Qt.rgba(1, 1, 1, 0.08);
            }
            return isActive ? root.accentCol : Qt.rgba(1, 1, 1, 0.08);
        }
        Behavior on color { enabled: !Bridge.reduceMotion; ColorAnimation { duration: 170 } }
        border.width: root.ccEditMode ? 1 : 0
        border.color: Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.45)

        transform: [
            Scale {
                origin.x: dqt.width * 0.5
                origin.y: dqt.height * 0.5
                xScale: dqt.animScale * dqt.animFlipX
                yScale: dqt.animScale
            },
            Translate {
                x: dqt.animOffsetX
            }
        ]

        property var iconMotion: null
        property var buttonMotion: null
        property string buttonMotionStyle: ""
        function releaseMotion(animation) {
            if (buttonMotion === animation) buttonMotion = null;
            if (iconMotion === animation) iconMotion = null;
        }

        function playIcon() {
            if (!iconMotion) iconMotion = iconPopAnim.createObject(dqt, {tile: dqt});
            iconMotion.restart();
        }

        function playClickAnim() {
            if (Bridge.reduceMotion) return;
            playIcon();
            const effect = root.tileAnimations[dqt.animStyle];
            if (!effect) return;
            if (!buttonMotion || buttonMotionStyle !== dqt.animStyle) {
                buttonMotion = effect.createObject(dqt, {tile: dqt});
                buttonMotionStyle = dqt.animStyle;
            }
            buttonMotion.restart();
        }

        // Visual overlay for Glow & Pulse animations
        Rectangle {
            anchors.fill: parent
            radius: parent.radius
            color: "#ffffff"
            opacity: dqt.animGlowAlpha
            visible: opacity > 0.01
        }
        Rectangle {
            anchors.centerIn: parent
            width: parent.width * (0.72 + 0.42 * dqt.animPulseProg)
            height: parent.height * (0.72 + 0.42 * dqt.animPulseProg)
            radius: parent.radius * (0.8 + 0.35 * dqt.animPulseProg)
            color: "transparent"
            border.width: 2 * root.s
            border.color: root.accentCol
            opacity: (dqt.animPulseProg > 0.005 && dqt.animPulseProg < 0.995) ? (1.0 - dqt.animPulseProg) * 0.90 : 0.0
            visible: opacity > 0.01
        }

        function triggerTile(isRightOrHold) {
            if (root.ccEditMode) return;
            dqt.playClickAnim();
            if (tileId === "wifi") {
                if (isRightOrHold) Bridge.openSubMenu("wifi");
                else Bridge.toggleWifi();
            } else if (tileId === "bluetooth") {
                if (isRightOrHold) Bridge.openSubMenu("bluetooth");
                else Bridge.toggleBluetooth();
            } else if (tileId === "mute") {
                Bridge.toggleMute();
            } else if (tileId === "powerprofile") {
                Bridge.cyclePowerProfile();
            } else if (tileId === "caffeine") {
                Bridge.toggleCaffeine();
            } else if (tileId === "theme") {
                Bridge.toggleDarkTheme();
            } else if (tileId === "hotspot") {
                Bridge.toggleHotspot();
            } else if (tileId === "nightlight") {
                Bridge.toggleNightLight();
            } else if (tileId === "airplane") {
                Bridge.toggleAirplaneMode();
            } else if (tileId === "dnd") {
                Bridge.toggleDnd();
            }
        }

        // Wide Android 2-Column Pill Layout
        Loader {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.leftMargin: 10 * root.s
            anchors.rightMargin: 8 * root.s
            height: (dqt.showLabel ? 40 : 36) * root.s
            visible: active
            asynchronous: false
            active: dqt.tileStyle === "large"
            sourceComponent: Item {

                SysIcon {
                    id: lgIcon
                    anchors.left: dqt.showLabel ? parent.left : undefined
                    anchors.horizontalCenter: dqt.showLabel ? undefined : parent.horizontalCenter
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.verticalCenterOffset: dqt.iconOffsetY
                    kind: dqt.iconKind
                    iconColor: dqt.icColor
                    width: 15 * root.s
                    height: 15 * root.s
                    rotation: dqt.iconRot
                    scale: dqt.iconScale
                }

                Rectangle {
                    id: lgBtBatPill
                    visible: dqt.hasBtBat
                    width: lgBtBatTxt.implicitWidth + 8 * root.s
                    height: 15 * root.s
                    radius: 7.5 * root.s
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    color: dqt.isActive ? Qt.rgba(0, 0, 0, 0.22) : Qt.rgba(1, 1, 1, 0.14)

                    Text {
                        id: lgBtBatTxt
                        anchors.centerIn: parent
                        text: Bridge.btBatteryPct + "%"
                        color: dqt.fgColor
                        font.pixelSize: 8.2 * root.s
                        font.bold: true
                    }
                }

                MarqueeText {
                    visible: dqt.showLabel
                    anchors.left: lgIcon.right
                    anchors.right: dqt.hasBtBat ? lgBtBatPill.left : parent.right
                    anchors.leftMargin: 8 * root.s
                    anchors.rightMargin: dqt.hasBtBat ? (5 * root.s) : 0
                    anchors.verticalCenter: parent.verticalCenter
                    text: dqt.tileLabel
                    color: dqt.fgColor
                    fontPixelSize: 9.8 * root.s
                    fontBold: true
                }
            }
        }

        // Standard & Compact 4-Column Layout
        Loader {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            height: parent.height - (root.ccEditMode ? 16 * root.s : 0)
            visible: active
            asynchronous: false
            active: dqt.tileStyle !== "large"
            sourceComponent: Item {

                // Connected Bluetooth battery badge on right side
                Rectangle {
                    visible: dqt.hasBtBat
                    width: smBtBatTxt.implicitWidth + 5 * root.s
                    height: 12 * root.s
                    radius: 6 * root.s
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.rightMargin: 3 * root.s
                    anchors.topMargin: 3 * root.s
                    color: dqt.isActive ? Qt.rgba(0, 0, 0, 0.22) : Qt.rgba(1, 1, 1, 0.16)

                    Text {
                        id: smBtBatTxt
                        anchors.centerIn: parent
                        text: Bridge.btBatteryPct + "%"
                        color: dqt.fgColor
                        font.pixelSize: 7.2 * root.s
                        font.bold: true
                    }
                }

                Column {
                    anchors.centerIn: parent
                    spacing: (dqt.tileStyle === "compact" ? 1.5 : 3) * root.s

                    SysIcon {
                        anchors.horizontalCenter: parent.horizontalCenter
                        kind: dqt.iconKind
                        iconColor: dqt.icColor
                        width: (dqt.tileStyle === "compact" ? 13.5 : 15.5) * root.s
                        height: (dqt.tileStyle === "compact" ? 13.5 : 15.5) * root.s
                        rotation: dqt.iconRot
                        scale: dqt.iconScale
                        transform: Translate { y: dqt.iconOffsetY }
                    }
                    MarqueeText {
                        visible: dqt.showLabel
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: dqt.width - 6 * root.s
                        horizontalAlignment: Text.AlignHCenter
                        text: dqt.tileLabel
                        color: dqt.fgColor
                        fontPixelSize: (dqt.tileStyle === "compact" ? 8.2 : 9) * root.s
                        fontBold: true
                    }
                }
            }
        }

        MouseArea {
            anchors.fill: parent
            enabled: !root.ccEditMode
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            pressAndHoldInterval: 320
            onClicked: function(mouse) {
                dqt.triggerTile(mouse.button === Qt.RightButton);
            }
            onPressAndHold: dqt.triggerTile(true)
        }

        // Edit Mode Action Strip: Clean Left ‹ and Right › Buttons (Zero Overlap!)
        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            height: 16 * root.s
            radius: 6 * root.s
            color: Qt.rgba(0, 0, 0, 0.58)
            visible: root.ccEditMode

            Row {
                anchors.centerIn: parent
                spacing: 8 * root.s

                Rectangle {
                    width: 22 * root.s
                    height: 13 * root.s
                    radius: 4 * root.s
                    color: dqt.tileIndex > 0 ? Qt.rgba(1, 1, 1, 0.16) : "transparent"
                    Text {
                        anchors.centerIn: parent
                        text: "‹"
                        color: dqt.tileIndex > 0 ? "#ffffff" : "#64748b"
                        font.pixelSize: 11 * root.s
                        font.bold: true
                    }
                    MouseArea {
                        anchors.fill: parent
                        onClicked: if (dqt.tileIndex > 0) Bridge.moveCcTile(dqt.pageKey, dqt.tileIndex, -1)
                    }
                }

                Rectangle {
                    width: 22 * root.s
                    height: 13 * root.s
                    radius: 4 * root.s
                    color: dqt.tileIndex < dqt.tileCount - 1 ? Qt.rgba(1, 1, 1, 0.16) : "transparent"
                    Text {
                        anchors.centerIn: parent
                        text: "›"
                        color: dqt.tileIndex < dqt.tileCount - 1 ? "#ffffff" : "#64748b"
                        font.pixelSize: 11 * root.s
                        font.bold: true
                    }
                    MouseArea {
                        anchors.fill: parent
                        onClicked: if (dqt.tileIndex < dqt.tileCount - 1) Bridge.moveCcTile(dqt.pageKey, dqt.tileIndex, 1)
                    }
                }
            }
        }
    }

    // Section Reorder & Visibility Header Strip (Shown in Android Edit Mode)
    component SectionEditHeader: Item {
        id: seh
        property string pageKey: "controls"
        property string secId: ""
        property string secLabel: ""
        property bool secVisible: true
        property int secIndex: 0
        property int secCount: 4
        width: parent.width
        height: 18 * root.s
        visible: root.ccEditMode

        Text {
            anchors.left: parent.left
            anchors.leftMargin: 2 * root.s
            anchors.verticalCenter: parent.verticalCenter
            text: seh.secLabel
            color: root.accentCol
            font.pixelSize: 8.8 * root.s
            font.bold: true
        }

        Row {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: 4 * root.s

            Rectangle {
                width: 18 * root.s; height: 16 * root.s; radius: 5 * root.s
                color: Qt.rgba(1, 1, 1, 0.12)
                Text { anchors.centerIn: parent; text: "▲"; color: seh.secIndex > 0 ? Bridge.textColor : "#64748b"; font.pixelSize: 7.5 * root.s }
                MouseArea { anchors.fill: parent; onClicked: if (seh.secIndex > 0) Bridge.moveCcSection(seh.pageKey, seh.secIndex, -1) }
            }
            Rectangle {
                width: 18 * root.s; height: 16 * root.s; radius: 5 * root.s
                color: Qt.rgba(1, 1, 1, 0.12)
                Text { anchors.centerIn: parent; text: "▼"; color: seh.secIndex < seh.secCount - 1 ? Bridge.textColor : "#64748b"; font.pixelSize: 7.5 * root.s }
                MouseArea { anchors.fill: parent; onClicked: if (seh.secIndex < seh.secCount - 1) Bridge.moveCcSection(seh.pageKey, seh.secIndex, 1) }
            }
            Rectangle {
                width: visToggleTxt.implicitWidth + 10 * root.s
                height: 16 * root.s
                radius: 5 * root.s
                color: seh.secVisible
                    ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.25)
                    : Qt.rgba(239/255, 68/255, 68/255, 0.25)
                Text {
                    id: visToggleTxt
                    anchors.centerIn: parent
                    text: seh.secVisible ? (Bridge.tr.sec_show || "Görünür") : (Bridge.tr.sec_hide || "Gizli")
                    color: seh.secVisible ? root.accentCol : "#f87171"
                    font.pixelSize: 8 * root.s
                    font.bold: true
                }
                MouseArea { anchors.fill: parent; onClicked: Bridge.toggleCcSection(seh.pageKey, seh.secId) }
            }
        }
    }

    // Page loaders discard their delegates after a transition. Keep only each
    // list's scroll offset so returning to it resumes at the same row.
    readonly property var pageScrollOffsets: ({})
    component PageListView: ListView {
        required property string scrollKey
        Component.onCompleted: {
            forceLayout();
            const offset = root.pageScrollOffsets[scrollKey] || 0;
            contentY = originY + Math.min(offset, Math.max(0, contentHeight - height));
        }
        Component.onDestruction: root.pageScrollOffsets[scrollKey] = Math.max(0, contentY - originY)
    }

    // Live search results and the selected result’s context actions.
    component SearchResultsList: Column {
        id: srCol
        width: parent.width
        spacing: 4 * root.s
        visible: Bridge.searchResults.length > 0

        Repeater {
            model: Bridge.searchResults
            Rectangle {
                width: srCol.width
                height: 32 * root.s
                radius: 9 * root.s
                property bool isSel: index === root.searchSelIdx || index === root.ctxSearchIdx
                color: isSel ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.24) : Qt.rgba(1, 1, 1, 0.06)
                border.width: isSel ? 1 : 0
                border.color: root.accentCol

                Item {
                    anchors.fill: parent
                    anchors.leftMargin: 8 * root.s
                    anchors.rightMargin: 8 * root.s

                    Item {
                        id: srIconBox
                        width: 18 * root.s
                        height: 18 * root.s
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter

                        Image {
                            id: srImg
                            cache: false
                            anchors.fill: parent
                            source: modelData.iconUrl || ""
                            fillMode: Image.PreserveAspectFit
                            smooth: true
                            asynchronous: true
                            sourceSize.width: 48
                            sourceSize.height: 48
                            visible: status === Image.Ready && String(modelData.iconUrl || "") !== ""
                        }

                        SysIcon {
                            anchors.centerIn: parent
                            kind: modelData.sysIcon || "search"
                            iconColor: root.accentCol
                            width: 13 * root.s
                            height: 13 * root.s
                            visible: srImg.status !== Image.Ready || String(modelData.iconUrl || "") === ""
                        }
                    }

                    MarqueeText {
                        id: srTitleTxt
                        anchors.left: srIconBox.right
                        anchors.right: srSubTxt.left
                        anchors.leftMargin: 8 * root.s
                        anchors.rightMargin: 6 * root.s
                        anchors.verticalCenter: parent.verticalCenter
                        text: modelData.name
                        color: Bridge.textColor
                        fontPixelSize: 10.5 * root.s
                        fontBold: true
                    }

                    Text {
                        id: srSubTxt
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.min(implicitWidth, parent.width * 0.42)
                        text: modelData.sub || ""
                        color: "#94a3b8"
                        font.pixelSize: 9 * root.s
                        elide: Text.ElideRight
                        horizontalAlignment: Text.AlignRight
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    pressAndHoldInterval: 320
                    onEntered: root.searchSelIdx = index
                    onClicked: function(mouse) {
                        var acts = modelData.actions || [];
                        if (mouse.button === Qt.RightButton && acts.length > 0) {
                            if (root.ctxSearchIdx === index) {
                                root.ctxSearchIdx = -1;
                            } else {
                                root.ctxSearchIdx = index;
                                root.ctxSearchActions = acts;
                                root.ctxSearchName = modelData.name || "Uygulama";
                                root.ctxSearchIconUrl = modelData.iconUrl || "";
                            }
                        } else {
                            root.ctxSearchIdx = -1;
                            Bridge.executeSearchResult(modelData.cmd);
                        }
                    }
                    onPressAndHold: {
                        var acts = modelData.actions || [];
                        if (acts.length > 0) {
                            root.ctxSearchIdx = index;
                            root.ctxSearchActions = acts;
                            root.ctxSearchName = modelData.name || "Uygulama";
                            root.ctxSearchIconUrl = modelData.iconUrl || "";
                        }
                    }
                }
            }
        }

        // Right-Click Context Menu for Selected Search Result
        Loader {
            width: srCol.width
            visible: active
            asynchronous: false
            active: root.ctxSearchIdx >= 0 && root.ctxSearchActions.length > 0
            sourceComponent: Rectangle {
                height: (root.ctxSearchActions.length * 28 + 28) * root.s
                radius: 10 * root.s
                color: Qt.rgba(1, 1, 1, 0.09)
                border.width: 1
                border.color: Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.42)
                clip: true

                Column {
                    anchors.fill: parent
                    anchors.margins: 5 * root.s
                    spacing: 3 * root.s

                    Item {
                        width: parent.width
                        height: 18 * root.s

                        Row {
                            anchors.left: parent.left
                            anchors.leftMargin: 4 * root.s
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 6 * root.s

                            Image {
                                width: 13 * root.s
                                height: 13 * root.s
                                source: root.ctxSearchIconUrl
                                asynchronous: true
                                sourceSize: Qt.size(Math.max(1, Math.ceil(width * Screen.devicePixelRatio)),
                                                    Math.max(1, Math.ceil(height * Screen.devicePixelRatio)))
                                fillMode: Image.PreserveAspectFit
                                smooth: true
                                anchors.verticalCenter: parent.verticalCenter
                                visible: status === Image.Ready && root.ctxSearchIconUrl !== ""
                            }

                            Text {
                                text: root.ctxSearchName + " Seçenekleri"
                                color: root.accentCol
                                font.pixelSize: 9.5 * root.s
                                font.bold: true
                                anchors.verticalCenter: parent.verticalCenter
                            }
                        }

                        Rectangle {
                            width: 16 * root.s
                            height: 16 * root.s
                            radius: 8 * root.s
                            color: Qt.rgba(1, 1, 1, 0.14)
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            SysIcon {
                                anchors.centerIn: parent
                                kind: "close"
                                iconColor: Bridge.textColor
                                width: 8.5 * root.s
                                height: 8.5 * root.s
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: root.ctxSearchIdx = -1
                            }
                        }
                    }

                    Repeater {
                        model: root.ctxSearchActions
                        Rectangle {
                            width: parent.width
                            height: 25 * root.s
                            radius: 7 * root.s
                            color: srActHover.containsMouse
                                ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.26)
                                : Qt.rgba(1, 1, 1, 0.05)

                            MarqueeText {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.leftMargin: 9 * root.s
                                anchors.rightMargin: 9 * root.s
                                anchors.verticalCenter: parent.verticalCenter
                                text: modelData.label
                                color: Bridge.textColor
                                fontPixelSize: 9.8 * root.s
                                fontBold: srActHover.containsMouse
                            }

                            MouseArea {
                                id: srActHover
                                anchors.fill: parent
                                hoverEnabled: true
                                onClicked: {
                                    var targetCmd = modelData.cmd;
                                    root.ctxSearchIdx = -1;
                                    Bridge.executeSearchResult(targetCmd);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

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
            if (root.mode === "control_center" && root.subMenu === "") {
                if (root.activeTabId !== "calendar" && !root.ccEditMode) {
                    root.focusCcSearch();
                }
            } else if (root.mode !== "control_center") {
                islandSearchInput.forceActiveFocus();
            }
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
        if (mode === "media_compact") {
            if (Bridge.primaryTaskKind === "media") {
                return Math.max(142, Bridge.idleWidth + 52) * s;
            }
            return Math.max(106, Bridge.idleWidth + 16) * s;
        }
        if (mode === "media_expanded") return 296 * s;
        if (mode === "slider") return 188 * s;
        if (mode === "notification") return (Bridge.notifActions.length > 0 ? 300 : 276) * s;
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
        if (mode === "media_compact") return Math.max(26, Bridge.idleHeight + 2) * s;
        if (mode === "media_expanded") return 78 * s;
        if (mode === "slider") return 30 * s;
        if (mode === "notification") return (Bridge.notifActions.length > 0 ? 74 : 48) * s;
        if (mode === "control_center") {
            if (root.subMenu === "wifi") {
                return (Bridge.wifiPasswordSsid !== "" ? 268 : 230) * s;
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
            return ccMainCol.implicitHeight + 24 * s;
        }
        return Bridge.idleHeight * s;
    }

    property real targetR: {
        if (mode === "hidden") return 3 * s;
        if (mode === "control_center" || (mode === "notification" && Bridge.notifActions.length > 0) || (root.isSearching && Bridge.searchResults.length > 0)) {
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
            if (!hoverHandler.hovered && !secHoverHandler.hovered && !backStackHoverHandler.hovered) {
                peekHideTimer.restart();
            }
            if (root.isHovered) {
                islandSearchInput.forceActiveFocus();
            }
        } else if (root.subMenu === "") {
            Bridge.requestWindowActivate();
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
        interval: 260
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
    property bool edgeGlowActive: root.dndGlowAlpha > 0.01 && (root.effectiveGlowFx === "breathe_edge" || root.effectiveGlowFx === "orbit" || root.effectiveGlowFx === "shimmer_edge") && root.mode !== "hidden"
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
        var glowPad = root.edgeGlowActive ? Math.ceil((12 + Math.max(1, Math.min(10, Bridge.dndGlowThickness || 3)) * 1.8) * root.s) : 0;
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
            enabled: !(root.mode === "control_center" && (root.subMenu !== "" || root.notifMutedOpen || root.activeTabId === "tasks" || root.activeTabId === "notifications"))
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
                        width: 7.5 * root.s
                        height: 7.5 * root.s
                        anchors.verticalCenter: parent.verticalCenter
                        kind: modelData.isClock ? "clock" : "music"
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
            enabled: !(root.mode === "control_center" && (root.subMenu !== "" || root.notifMutedOpen || root.activeTabId === "tasks" || root.activeTabId === "notifications"))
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
                        anchors.fill: parent
                        kind: modelData.isClock ? "clock" : "music"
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
                : Math.max(120, Math.round(Bridge.animDuration * 0.85));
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
            enabled: !root.gameCursorBlocked
            NumberAnimation { duration: Math.round(Bridge.animDuration * 0.75) }
        }

        WheelHandler {
            target: null
            acceptedDevices: PointerDevice.AllDevices
            orientation: Qt.Vertical
            enabled: !(root.mode === "control_center" && (root.subMenu !== "" || root.notifMutedOpen || root.activeTabId === "tasks" || root.activeTabId === "notifications"))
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

        // NOTIFICATION LIGHT — INNER ISLAND EFFECTS (Lazy-loaded only while glowing -> 0 Canvas objects in idle!)
        Loader {
            anchors.fill: parent
            z: 0
            active: root.dndGlowAlpha > 0.01 && (root.effectiveGlowFx === "breathe_inner" || root.effectiveGlowFx === "wave_inner" || root.effectiveGlowFx === "shimmer_inner") && root.mode !== "hidden"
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
                width: visible ? parent.width : 0
                height: visible ? parent.height : 0
                visible: dndInnerGlowOverlay.visible && dndInnerGlowOverlay.fx === "breathe_inner"
                property real prog: root.dndGlowProg
                property real alp: root.dndGlowAlpha
                onProgChanged: if (visible) requestPaint()
                onAlpChanged: if (visible) requestPaint()
                onPaint: {
                    var ctx = getContext("2d");
                    ctx.clearRect(0, 0, width, height);
                    if (alp <= 0.01 || width <= 2 || height <= 2) return;
                    var r = Math.min(pill.radius, height / 2);
                    var breath = Math.sin(prog * Math.PI);
                    var spread = 0.14 + 0.86 * (0.5 - 0.5 * Math.cos(prog * Math.PI * 2));
                    var halfSpan = Math.max(8, (width * 0.5) * spread);
                    var cx = width * 0.5;
                    var intensity = Math.min(1.0, (0.42 + dndInnerGlowOverlay.thick * 0.06) * (0.45 + 0.55 * breath)) * alp;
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

                    // Symmetric horizontal gradient spreading from center to left & right
                    var grad = ctx.createLinearGradient(cx - halfSpan, 0, cx + halfSpan, 0);
                    grad.addColorStop(0.0, Qt.rgba(c2.r, c2.g, c2.b, 0.0));
                    grad.addColorStop(0.24, Qt.rgba(c2.r, c2.g, c2.b, intensity * 0.55));
                    grad.addColorStop(0.50, Qt.rgba(c1.r, c1.g, c1.b, intensity * 0.92));
                    grad.addColorStop(0.76, Qt.rgba(c2.r, c2.g, c2.b, intensity * 0.55));
                    grad.addColorStop(1.0, Qt.rgba(c2.r, c2.g, c2.b, 0.0));
                    ctx.fillStyle = grad;
                    ctx.fillRect(0, 0, width, height);
                    ctx.restore();
                }
            }

            // 2. WAVE (INNER): Flowing multi-layer sine wave inside the island (like media player wave)
            Canvas {
                id: innerWaveCanvas
                width: visible ? parent.width : 0
                height: visible ? parent.height : 0
                visible: dndInnerGlowOverlay.visible && dndInnerGlowOverlay.fx === "wave_inner"
                property real prog: root.dndGlowProg
                property real alp: root.dndGlowAlpha
                onProgChanged: if (visible) requestPaint()
                onAlpChanged: if (visible) requestPaint()
                onPaint: {
                    var ctx = getContext("2d");
                    ctx.clearRect(0, 0, width, height);
                    if (alp <= 0.01 || width <= 2 || height <= 2) return;
                    var r = Math.min(pill.radius, height / 2);
                    var c1 = dndInnerGlowOverlay.c1;
                    var c2 = dndInnerGlowOverlay.c2;
                    var th = Math.max(1.2, dndInnerGlowOverlay.thick * 0.65) * root.s;
                    var phase = prog * Math.PI * 2.4;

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

                    // Soft ambient tint
                    ctx.fillStyle = Qt.rgba(c1.r, c1.g, c1.b, 0.14 * alp);
                    ctx.fillRect(0, 0, width, height);

                    // 3 flowing sine waves (media-player style)
                    for (var wIdx = 0; wIdx < 3; wIdx++) {
                        var col = wIdx === 1 ? c2 : c1;
                        var amp = height * (0.20 + wIdx * 0.06);
                        var freq = (0.045 + wIdx * 0.014) / Math.max(0.5, root.s);
                        var midY = height * (0.50 + (wIdx - 1) * 0.08);
                        var ph = phase * (1.0 + wIdx * 0.14) + wIdx * 1.9;

                        ctx.beginPath();
                        for (var x = 0; x <= width; x += 3) {
                            var y = midY + Math.sin(x * freq + ph) * amp;
                            if (x === 0) ctx.moveTo(x, y);
                            else ctx.lineTo(x, y);
                        }
                        ctx.strokeStyle = Qt.rgba(col.r, col.g, col.b, (0.78 - wIdx * 0.18) * alp);
                        ctx.lineWidth = Math.max(1.0, th * (1.0 - wIdx * 0.18));
                        ctx.stroke();

                        ctx.lineTo(width, height);
                        ctx.lineTo(0, height);
                        ctx.closePath();
                        ctx.fillStyle = Qt.rgba(col.r, col.g, col.b, (0.16 - wIdx * 0.03) * alp);
                        ctx.fill();
                    }
                    ctx.restore();
                }
            }

            // 3. SHIMMER (INNER): Dual-color gradient flow sweeping inside the island
            Canvas {
                id: innerShimmerCanvas
                width: visible ? parent.width : 0
                height: visible ? parent.height : 0
                visible: dndInnerGlowOverlay.visible && dndInnerGlowOverlay.fx === "shimmer_inner"
                property real prog: root.dndGlowProg
                property real alp: root.dndGlowAlpha
                onProgChanged: if (visible) requestPaint()
                onAlpChanged: if (visible) requestPaint()
                onPaint: {
                    var ctx = getContext("2d");
                    ctx.clearRect(0, 0, width, height);
                    if (alp <= 0.01 || width <= 2 || height <= 2) return;
                    var r = Math.min(pill.radius, height / 2);
                    var c1 = dndInnerGlowOverlay.c1;
                    var c2 = dndInnerGlowOverlay.c2;
                    var boost = Math.min(0.92, 0.45 + dndInnerGlowOverlay.thick * 0.05);
                    var shift = (prog * 2.4 - 0.7) * width;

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

                    var grad = ctx.createLinearGradient(shift - width * 0.55, 0, shift + width * 0.55, height * 0.4);
                    grad.addColorStop(0.0, Qt.rgba(c1.r, c1.g, c1.b, 0.0));
                    grad.addColorStop(0.28, Qt.rgba(c1.r, c1.g, c1.b, boost * 0.75 * alp));
                    grad.addColorStop(0.50, Qt.rgba(1.0, 1.0, 1.0, boost * 0.55 * alp));
                    grad.addColorStop(0.72, Qt.rgba(c2.r, c2.g, c2.b, boost * 0.75 * alp));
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
                    } else {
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
            visible: root.mode !== "control_center" && (root.isHovered || root.isSearching)
            opacity: root.isSearching ? 1.0 : 0.0

            Item {
                width: parent.width
                height: root.isSearching ? 24 * root.s : 0

                SysIcon {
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

        // 2. COMPACT MEDIA VIEW (Hidden when typing in search!)
        Item {
            id: cmpTaskStage
            anchors.centerIn: parent
            width: Math.max(106, Bridge.primaryTaskKind === "media" ? Math.max(142, Bridge.idleWidth + 52) : Math.max(106, Bridge.idleWidth + 16)) * root.s - 18 * root.s
            height: root.compactBubbleSz
            property real cmpFade: (root.mode === "media_compact" && !root.isSearching) ? 1.0 : 0.0
            Behavior on cmpFade {
                enabled: !Bridge.reduceMotion
                NumberAnimation { duration: 100; easing.type: Easing.OutQuad }
            }
            opacity: cmpFade * (root.mode === "media_compact" ? root.taskSwitchOpacity : 1.0)
            visible: (root.mode === "media_compact" && !root.isSearching) || cmpFade > 0.02
            enabled: root.mode === "media_compact" && !root.isSearching
            transform: Translate {
                y: root.mode === "media_compact" ? (root.taskSwitchOffset * 0.42) : 0
            }

            Item {
                id: cmpAppIconBox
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
                    anchors.fill: parent
                    kind: "music"
                    iconColor: root.accentCol
                    visible: cmpAppImg.status !== Image.Ready
                }
            }

            // When primaryTaskKind === "clock": shows centered Clock; when swapped to "media": shows Track Title!
            MarqueeText {
                text: Bridge.primaryTaskKind === "clock" ? clockTxt.text : Bridge.trackTitle
                color: Bridge.textColor
                fontFamily: (Bridge.primaryTaskKind === "clock" && root.activeClockFont !== "") ? root.activeClockFont : root.defaultFontFamily
                fontPixelSize: Bridge.fontSize * root.s
                fontBold: true
                horizontalAlignment: Bridge.primaryTaskKind === "clock" ? Text.AlignHCenter : Text.AlignLeft
                anchors.left: cmpAppIconBox.right
                anchors.right: cmpEqBars.left
                anchors.leftMargin: 6 * root.s
                anchors.rightMargin: 6 * root.s
                anchors.verticalCenter: parent.verticalCenter
            }

            Row {
                id: cmpEqBars
                spacing: 2 * root.s
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                Repeater {
                    model: 4
                    Rectangle {
                        width: 2.5 * root.s
                        height: Bridge.isPlaying ? (6 + (index * 3) % 10) * root.s : 4 * root.s
                        radius: 1.5
                        color: root.accentCol
                        anchors.verticalCenter: parent.verticalCenter

                        SequentialAnimation on height {
                            running: root.effectsVisible && Bridge.isPlaying && root.mode === "media_compact" && !root.isSearching && (!root.fsHidden || root.fsPeek || Bridge.cursorPeek)
                            loops: Animation.Infinite
                            NumberAnimation { to: (12 - (index * 2)) * root.s; duration: 240 + index * 70 }
                            NumberAnimation { to: (4 + index * 2) * root.s; duration: 240 + index * 60 }
                        }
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
            visible: (root.mode === "media_expanded" && !root.isSearching) || opacity > 0.02
            enabled: root.mode === "media_expanded" && !root.isSearching
            Behavior on opacity {
                enabled: !Bridge.reduceMotion
                NumberAnimation { duration: 95; easing.type: Easing.OutQuad }
            }
            asynchronous: false
            active: enabled || opacity > 0.01
            sourceComponent: Item {

                MediaBgEffect {
                    cornerRadius: pill.radius
                    visible: !Bridge.expandedShowClock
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
                                MediaIcon { kind: "prev"; iconColor: Bridge.textColor; width: 11 * root.s; height: 11 * root.s }
                                MouseArea { anchors.fill: parent; onClicked: Bridge.mediaPrev() }
                            }
                            Rectangle {
                                width: 26 * root.s; height: 26 * root.s; radius: 13 * root.s
                                color: root.mediaColor1
                                MediaIcon { kind: Bridge.isPlaying ? "pause" : "play"; iconColor: "#0d0e13"; width: 12 * root.s; height: 12 * root.s }
                                MouseArea { anchors.fill: parent; onClicked: Bridge.mediaPlayPause() }
                            }
                            Rectangle {
                                width: 24 * root.s; height: 24 * root.s; radius: 12 * root.s
                                color: Qt.rgba(0, 0, 0, 0.35)
                                border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.16)
                                MediaIcon { kind: "next"; iconColor: Bridge.textColor; width: 11 * root.s; height: 11 * root.s }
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
                                text: Bridge.trackTitle || "Medya"
                                color: Bridge.textColor
                                fontPixelSize: (Bridge.fontSize + 1) * root.s
                                fontBold: true
                                width: parent.width
                            }

                            MarqueeText {
                                text: Bridge.trackArtist
                                color: "#cbd5e1"
                                fontPixelSize: Math.max(9, Bridge.fontSize - 1) * root.s
                                width: parent.width
                            }
                        }
                    }

                    MediaSeekBar {
                        anchors.bottom: parent.bottom
                        visible: Bridge.trackLenSec > 0
                    }
                }
                }
            }
        }

        // 4. SLIDER VIEW
        Item {
            anchors.fill: parent
            anchors.leftMargin: 12 * root.s
            anchors.rightMargin: 12 * root.s
            visible: root.mode === "slider"

            SysIcon {
                id: sldIcon
                kind: Bridge.sliderIcon
                iconColor: Bridge.sliderIcon === "brightness" ? "#fbbf24" : root.accentCol
                width: 15 * root.s
                height: 15 * root.s
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
            }

            Text {
                id: sldText
                text: Bridge.sliderText
                color: Bridge.textColor
                font.pixelSize: Bridge.fontSize * root.s
                font.bold: true
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                horizontalAlignment: Text.AlignRight
            }

            Rectangle {
                id: sldTrack
                anchors.left: sldIcon.right
                anchors.right: sldText.left
                anchors.leftMargin: 10 * root.s
                anchors.rightMargin: 10 * root.s
                anchors.verticalCenter: parent.verticalCenter
                height: 5 * root.s
                radius: 2.5 * root.s
                color: Qt.rgba(1, 1, 1, 0.15)
                clip: true

                property real animFrac: Math.max(0.0, Math.min(1.0, Bridge.sliderPct / 100.0))
                Behavior on animFrac {
                    enabled: !Bridge.reduceMotion
                    NumberAnimation { duration: 110; easing.type: Easing.OutCubic }
                }

                Rectangle {
                    width: parent.width * parent.animFrac
                    height: parent.height
                    radius: parent.radius
                    color: Bridge.sliderIcon === "brightness" ? "#fbbf24" : root.accentCol
                }
            }
        }

        // 5. NOTIFICATION VIEW
        Loader {
            anchors.centerIn: parent
            width: ((Bridge.notifActions.length > 0 ? 300 : 276) - 22) * root.s
            height: (Bridge.notifActions.length > 0 ? 74 : 48) * root.s
            opacity: root.mode === "notification" ? 1.0 : 0.0
            visible: root.mode === "notification" || opacity > 0.02
            enabled: root.mode === "notification"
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
                            text: Bridge.notifTitle
                            color: Bridge.textColor
                            fontPixelSize: Bridge.fontSize * root.s
                            fontBold: true
                            width: parent.width
                        }

                        MarqueeText {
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
                                                text: "‹"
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
                                                text: "›"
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
                    Loader {
                        id: ccCalPage
                        width: parent.width
                        x: (root.idxCalendar - root.ccPage) * (width + 24 * root.s)
                        opacity: root.ccPage === root.idxCalendar ? 1.0 : 0.0
                        visible: opacity > 0.01
                        enabled: root.ccPage === root.idxCalendar
                        Behavior on x { enabled: root.animateTabSwitch && !Bridge.reduceMotion; NumberAnimation { duration: Bridge.animDuration; easing.type: Easing.OutCubic } }
                        Behavior on opacity { enabled: root.animateTabSwitch; NumberAnimation { duration: Math.round(Bridge.animDuration * 0.8) } }
                        asynchronous: false
                        active: root.ccPage === root.idxCalendar || opacity > 0.01
                        focus: true
                        sourceComponent: Column {
                            spacing: 6 * root.s

                            Row {
                                width: parent.width
                                height: 194 * root.s
                                spacing: 8 * root.s

                                // Left Column: Interactive Month Calendar Grid
                                Column {
                                    width: 172 * root.s
                                    height: parent.height
                                    spacing: 4 * root.s

                                    // Month Header Bar
                                    Item {
                                        width: parent.width
                                        height: 22 * root.s

                                        Rectangle {
                                            width: 20 * root.s
                                            height: 20 * root.s
                                            radius: 10 * root.s
                                            color: calPrevMouse.containsMouse ? Qt.rgba(1, 1, 1, 0.16) : Qt.rgba(1, 1, 1, 0.08)
                                            anchors.left: parent.left
                                            anchors.verticalCenter: parent.verticalCenter
                                            Text {
                                                anchors.centerIn: parent
                                                text: "‹"
                                                color: Bridge.textColor
                                                font.pixelSize: 12 * root.s
                                                font.bold: true
                                            }
                                            MouseArea {
                                                id: calPrevMouse
                                                anchors.fill: parent
                                                hoverEnabled: true
                                                onClicked: Bridge.calChangeMonth(-1)
                                            }
                                        }

                                        Text {
                                            anchors.centerIn: parent
                                            text: Bridge.calMonthTitle
                                            color: Bridge.textColor
                                            font.pixelSize: 10 * root.s
                                            font.bold: true
                                            MouseArea {
                                                anchors.fill: parent
                                                onClicked: Bridge.calChangeMonth(0)
                                            }
                                        }

                                        Rectangle {
                                            width: 20 * root.s
                                            height: 20 * root.s
                                            radius: 10 * root.s
                                            color: calNextMouse.containsMouse ? Qt.rgba(1, 1, 1, 0.16) : Qt.rgba(1, 1, 1, 0.08)
                                            anchors.right: parent.right
                                            anchors.verticalCenter: parent.verticalCenter
                                            Text {
                                                anchors.centerIn: parent
                                                text: "›"
                                                color: Bridge.textColor
                                                font.pixelSize: 12 * root.s
                                                font.bold: true
                                            }
                                            MouseArea {
                                                id: calNextMouse
                                                anchors.fill: parent
                                                hoverEnabled: true
                                                onClicked: Bridge.calChangeMonth(1)
                                            }
                                        }
                                    }

                                    // Weekday Headers Row
                                    Row {
                                        width: parent.width
                                        height: 14 * root.s
                                        spacing: 1.5 * root.s
                                        Repeater {
                                            model: Bridge.calWeekdayHeaders
                                            Text {
                                                width: 23 * root.s
                                                height: 14 * root.s
                                                text: modelData
                                                color: "#94a3b8"
                                                font.pixelSize: 8 * root.s
                                                font.bold: true
                                                horizontalAlignment: Text.AlignHCenter
                                                verticalAlignment: Text.AlignVCenter
                                            }
                                        }
                                    }

                                    // 42-Cell Days Grid (6 rows x 7 cols)
                                    Grid {
                                        width: parent.width
                                        columns: 7
                                        columnSpacing: 1.5 * root.s
                                        rowSpacing: 2 * root.s

                                        Repeater {
                                            model: Bridge.calDays
                                            Rectangle {
                                                width: 23 * root.s
                                                height: 22 * root.s
                                                radius: 6 * root.s
                                                color: modelData.isSelected
                                                    ? root.accentCol
                                                    : (calDayMouse.containsMouse ? Qt.rgba(1, 1, 1, 0.14) : (modelData.isToday ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.22) : Qt.rgba(1, 1, 1, 0.04)))
                                                border.width: modelData.isToday && !modelData.isSelected ? 1 : 0
                                                border.color: root.accentCol
                                                opacity: modelData.inMonth ? 1.0 : 0.38

                                                Text {
                                                    anchors.centerIn: parent
                                                    anchors.verticalCenterOffset: modelData.eventCount > 0 ? (-2 * root.s) : 0
                                                    text: String(modelData.dayNum || "")
                                                    color: modelData.isSelected ? "#0d0e13" : Bridge.textColor
                                                    font.pixelSize: 8.8 * root.s
                                                    font.bold: modelData.isSelected || modelData.isToday
                                                }

                                                // Event Indicator Dot
                                                Rectangle {
                                                    width: 4 * root.s
                                                    height: 4 * root.s
                                                    radius: 2 * root.s
                                                    anchors.horizontalCenter: parent.horizontalCenter
                                                    anchors.bottom: parent.bottom
                                                    anchors.bottomMargin: 2 * root.s
                                                    color: modelData.isSelected ? "#0d0e13" : root.accentCol
                                                    visible: modelData.eventCount > 0
                                                }

                                                MouseArea {
                                                    id: calDayMouse
                                                    anchors.fill: parent
                                                    hoverEnabled: true
                                                    onClicked: Bridge.calSelectDate(modelData.dateStr)
                                                }
                                            }
                                        }
                                    }
                                }

                                // Right Column: Selected Day Plans & Add Plan Form
                                Column {
                                    width: parent.width - 180 * root.s
                                    height: parent.height
                                    spacing: 5 * root.s

                                    // Selected Date Title + Today Button
                                    Item {
                                        width: parent.width
                                        height: 22 * root.s

                                        Text {
                                            anchors.left: parent.left
                                            anchors.right: calTodayBtn.left
                                            anchors.rightMargin: 4 * root.s
                                            anchors.verticalCenter: parent.verticalCenter
                                            text: Bridge.calSelectedDateText
                                            color: Bridge.textColor
                                            font.pixelSize: 10 * root.s
                                            font.bold: true
                                            elide: Text.ElideRight
                                        }

                                        Rectangle {
                                            id: calTodayBtn
                                            width: 44 * root.s
                                            height: 19 * root.s
                                            radius: 9.5 * root.s
                                            color: calTodayMouse.containsMouse ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.28) : Qt.rgba(1, 1, 1, 0.10)
                                            anchors.right: parent.right
                                            anchors.verticalCenter: parent.verticalCenter

                                            Text {
                                                anchors.centerIn: parent
                                                text: Bridge.tr.cal_today || "Bugün"
                                                color: root.accentCol
                                                font.pixelSize: 8.5 * root.s
                                                font.bold: true
                                            }

                                            MouseArea {
                                                id: calTodayMouse
                                                anchors.fill: parent
                                                hoverEnabled: true
                                                onClicked: Bridge.calChangeMonth(0)
                                            }
                                        }
                                    }

                                    // Add Plan / Event Bar (Time + Title + '+' Button)
                                    Row {
                                        width: parent.width
                                        height: 26 * root.s
                                        spacing: 4 * root.s

                                        Rectangle {
                                            width: 42 * root.s
                                            height: parent.height
                                            radius: 7 * root.s
                                            color: Qt.rgba(1, 1, 1, 0.09)
                                            border.width: calTimeInput.activeFocus ? 1 : 0
                                            border.color: root.accentCol

                                            TextInput {
                                                id: calTimeInput
                                                Component.onCompleted: {
                                                    _fmtGuard = true;
                                                    text = root.calendarTimeDraft;
                                                    _prevVal = text;
                                                    _fmtGuard = false;
                                                }
                                                property bool _fmtGuard: false
                                                property string _prevVal: ""
                                                anchors.fill: parent
                                                anchors.leftMargin: 4 * root.s
                                                anchors.rightMargin: 4 * root.s
                                                verticalAlignment: TextInput.AlignVCenter
                                                horizontalAlignment: TextInput.AlignHCenter
                                                color: Bridge.textColor
                                                font.pixelSize: 9 * root.s
                                                clip: true
                                                maximumLength: 5
                                                onActiveFocusChanged: {
                                                    if (!activeFocus && text !== "") {
                                                        var d = text.replace(/[^0-9]/g, "");
                                                        if (d.length === 1) {
                                                            text = "0" + d + ":00";
                                                        } else if (d.length === 2) {
                                                            text = d + ":00";
                                                        } else if (d.length === 3) {
                                                            text = d.substring(0, 2) + ":0" + d.charAt(2);
                                                        }
                                                    }
                                                    Bridge.setCalInputActive(root.mode === "control_center" && root.activeTabId === "calendar"
                                                        && (activeFocus || calTitleInput.activeFocus || text !== "" || calTitleInput.text !== ""));
                                                }
                                                onTextChanged: {
                                                    if (_fmtGuard) return;
                                                    _fmtGuard = true;
                                                    var isDeleting = text.length < _prevVal.length;
                                                    var raw = text;
                                                    if (isDeleting && _prevVal.length === 3 && _prevVal.charAt(2) === ":" && raw.length === 2) {
                                                        raw = raw.substring(0, 1);
                                                    }
                                                    var digits = raw.replace(/[^0-9]/g, "");
                                                    var valid = "";
                                                    for (var i = 0; i < digits.length && valid.length < 4; i++) {
                                                        var c = digits.charCodeAt(i) - 48;
                                                        var pos = valid.length;
                                                        if (pos === 0) {
                                                            if (c <= 2) {
                                                                valid += digits.charAt(i);
                                                            } else {
                                                                valid += "0" + digits.charAt(i);
                                                            }
                                                        } else if (pos === 1) {
                                                            var h0 = valid.charCodeAt(0) - 48;
                                                            if (h0 < 2 || c <= 3) {
                                                                valid += digits.charAt(i);
                                                            }
                                                        } else if (pos === 2) {
                                                            if (c <= 5) {
                                                                valid += digits.charAt(i);
                                                            }
                                                        } else if (pos === 3) {
                                                            valid += digits.charAt(i);
                                                        }
                                                    }
                                                    var out = "";
                                                    if (valid.length === 0) {
                                                        out = "";
                                                    } else if (valid.length === 1) {
                                                        out = valid;
                                                    } else if (valid.length === 2) {
                                                        out = isDeleting ? valid : (valid + ":");
                                                    } else {
                                                        out = valid.substring(0, 2) + ":" + valid.substring(2, 4);
                                                    }
                                                    if (text !== out) {
                                                        text = out;
                                                        cursorPosition = out.length;
                                                    }
                                                    _prevVal = text;
                                                    root.calendarTimeDraft = text;
                                                    _fmtGuard = false;
                                                    Bridge.setCalInputActive(root.mode === "control_center" && root.activeTabId === "calendar"
                                                        && (activeFocus || calTitleInput.activeFocus || text !== "" || calTitleInput.text !== ""));
                                                }
                                                onAccepted: calTitleInput.forceActiveFocus()

                                                Text {
                                                    anchors.centerIn: parent
                                                    text: Bridge.tr.cal_time_hint || "SS:DD"
                                                    color: "#64748b"
                                                    font.pixelSize: 8.2 * root.s
                                                    visible: !calTimeInput.text && !calTimeInput.activeFocus
                                                }
                                            }
                                        }

                                        Rectangle {
                                            width: parent.width - 74 * root.s
                                            height: parent.height
                                            radius: 7 * root.s
                                            color: Qt.rgba(1, 1, 1, 0.09)
                                            border.width: calTitleInput.activeFocus ? 1 : 0
                                            border.color: root.accentCol

                                            TextInput {
                                                id: calTitleInput
                                                Component.onCompleted: text = root.calendarTitleDraft
                                                anchors.fill: parent
                                                anchors.leftMargin: 7 * root.s
                                                anchors.rightMargin: 7 * root.s
                                                verticalAlignment: TextInput.AlignVCenter
                                                color: Bridge.textColor
                                                font.pixelSize: 9.2 * root.s
                                                clip: true
                                                onActiveFocusChanged: Bridge.setCalInputActive(root.mode === "control_center" && root.activeTabId === "calendar"
                                                    && (activeFocus || calTimeInput.activeFocus || text !== "" || calTimeInput.text !== ""))
                                                onTextChanged: {
                                                    root.calendarTitleDraft = text;
                                                    Bridge.setCalInputActive(root.mode === "control_center" && root.activeTabId === "calendar"
                                                        && (activeFocus || calTimeInput.activeFocus || text !== "" || calTimeInput.text !== ""));
                                                }
                                                onAccepted: {
                                                    if (calTitleInput.text.trim() !== "") {
                                                        Bridge.calAddEvent(calTimeInput.text, calTitleInput.text);
                                                        calTimeInput.text = "";
                                                        calTitleInput.text = "";
                                                    }
                                                }

                                                Text {
                                                    anchors.left: parent.left
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    text: Bridge.tr.cal_add_hint || "Plan / etkinlik ekle..."
                                                    color: "#64748b"
                                                    font.pixelSize: 8.8 * root.s
                                                    visible: !calTitleInput.text
                                                }
                                            }
                                        }

                                        Rectangle {
                                            width: 24 * root.s
                                            height: parent.height
                                            radius: 7 * root.s
                                            color: calAddBtnMouse.containsMouse ? Qt.lighter(root.accentCol, 1.12) : root.accentCol

                                            Text {
                                                anchors.centerIn: parent
                                                text: "+"
                                                color: "#0d0e13"
                                                font.pixelSize: 14 * root.s
                                                font.bold: true
                                            }

                                            MouseArea {
                                                id: calAddBtnMouse
                                                anchors.fill: parent
                                                hoverEnabled: true
                                                onClicked: {
                                                    if (calTitleInput.text.trim() !== "") {
                                                        Bridge.calAddEvent(calTimeInput.text, calTitleInput.text);
                                                        calTimeInput.text = "";
                                                        calTitleInput.text = "";
                                                    } else {
                                                        calTitleInput.forceActiveFocus();
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    // Empty State when no plans for selected date
                                    Rectangle {
                                        width: parent.width
                                        height: 136 * root.s
                                        radius: 9 * root.s
                                        color: Qt.rgba(1, 1, 1, 0.04)
                                        visible: Bridge.calSelectedEvents.length === 0

                                        Text {
                                            anchors.centerIn: parent
                                            width: parent.width - 16 * root.s
                                            text: Bridge.tr.cal_no_events || "Bu gün için plan yok"
                                            color: "#94a3b8"
                                            font.pixelSize: 9.5 * root.s
                                            horizontalAlignment: Text.AlignHCenter
                                            wrapMode: Text.WordWrap
                                        }
                                    }

                                    // Plans / Events ListView for Selected Date
                                    PageListView {
                                        scrollKey: "calendar"
                                        id: calEventsListView
                                        width: parent.width
                                        height: 136 * root.s
                                        clip: true
                                        spacing: 4 * root.s
                                        boundsBehavior: Flickable.StopAtBounds
                                        interactive: contentHeight > height && !root.wheelPagingActive
                                        visible: Bridge.calSelectedEvents.length > 0
                                        model: Bridge.calSelectedEvents

                                        WheelHandler {
                                            target: null
                                            acceptedDevices: PointerDevice.AllDevices
                                            orientation: Qt.Vertical
                                            onWheel: function(event) {
                                                root.handleListWheel(calEventsListView, event);
                                            }
                                        }
                                        WheelHandler {
                                            target: null
                                            acceptedDevices: PointerDevice.AllDevices
                                            orientation: Qt.Horizontal
                                            onWheel: function(event) {
                                                root.handleListWheel(calEventsListView, event);
                                            }
                                        }

                                        delegate: Rectangle {
                                            width: calEventsListView.width
                                            height: 28 * root.s
                                            radius: 7 * root.s
                                            color: Qt.rgba(1, 1, 1, 0.07)

                                            // Check / Toggle Done Circle
                                            Rectangle {
                                                id: calDoneCheck
                                                width: 15 * root.s
                                                height: 15 * root.s
                                                radius: 7.5 * root.s
                                                anchors.left: parent.left
                                                anchors.leftMargin: 7 * root.s
                                                anchors.verticalCenter: parent.verticalCenter
                                                color: modelData.done ? root.accentCol : "transparent"
                                                border.width: 1.5
                                                border.color: modelData.done ? root.accentCol : "#94a3b8"

                                                Text {
                                                    anchors.centerIn: parent
                                                    text: "✓"
                                                    color: "#0d0e13"
                                                    font.pixelSize: 9 * root.s
                                                    font.bold: true
                                                    visible: modelData.done
                                                }

                                                MouseArea {
                                                    anchors.fill: parent
                                                    anchors.margins: -4
                                                    onClicked: Bridge.calToggleEventDone(modelData.id)
                                                }
                                            }

                                            // Time Badge (optional) + Title
                                            Row {
                                                anchors.left: calDoneCheck.right
                                                anchors.right: calDelBtn.left
                                                anchors.leftMargin: 6 * root.s
                                                anchors.rightMargin: 5 * root.s
                                                anchors.verticalCenter: parent.verticalCenter
                                                spacing: 5 * root.s

                                                Rectangle {
                                                    width: calEvTimeTxt.implicitWidth + 8 * root.s
                                                    height: 16 * root.s
                                                    radius: 5 * root.s
                                                    color: Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.20)
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    visible: (modelData.time || "") !== ""

                                                    Text {
                                                        id: calEvTimeTxt
                                                        anchors.centerIn: parent
                                                        text: modelData.time || ""
                                                        color: root.accentCol
                                                        font.pixelSize: 8.2 * root.s
                                                        font.bold: true
                                                    }
                                                }

                                                MarqueeText {
                                                    width: parent.width - ((modelData.time || "") !== "" ? (calEvTimeTxt.implicitWidth + 14 * root.s) : 0)
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    text: modelData.title || ""
                                                    color: modelData.done ? "#64748b" : Bridge.textColor
                                                    fontPixelSize: 9.3 * root.s
                                                    fontStrikeout: Boolean(modelData.done)

                                                    MouseArea {
                                                        anchors.fill: parent
                                                        onClicked: Bridge.calToggleEventDone(modelData.id)
                                                    }
                                                }
                                            }

                                            // Delete Plan Button
                                            Rectangle {
                                                id: calDelBtn
                                                width: 17 * root.s
                                                height: 17 * root.s
                                                radius: 8.5 * root.s
                                                anchors.right: parent.right
                                                anchors.rightMargin: 6 * root.s
                                                anchors.verticalCenter: parent.verticalCenter
                                                color: calDelMouse.containsMouse ? Qt.rgba(239/255, 68/255, 68/255, 0.30) : Qt.rgba(1, 1, 1, 0.08)

                                                Text {
                                                    anchors.centerIn: parent
                                                    text: "✕"
                                                    color: calDelMouse.containsMouse ? "#f87171" : "#94a3b8"
                                                    font.pixelSize: 8.5 * root.s
                                                    font.bold: true
                                                }

                                                MouseArea {
                                                    id: calDelMouse
                                                    anchors.fill: parent
                                                    hoverEnabled: true
                                                    onClicked: Bridge.calRemoveEvent(modelData.id)
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // WINDOWS-STYLE TASK MANAGER (CPU, RAM, DISK, NETWORK + RIGHT-CLICK ACTIONS)
                    Loader {
                        id: ccPage0
                        width: parent.width
                        x: (root.idxTasks - root.ccPage) * (width + 24 * root.s)
                        opacity: root.ccPage === root.idxTasks ? 1.0 : 0.0
                        visible: opacity > 0.01
                        enabled: root.ccPage === root.idxTasks
                        Behavior on x { enabled: root.animateTabSwitch && !Bridge.reduceMotion; NumberAnimation { duration: Bridge.animDuration; easing.type: Easing.OutCubic } }
                        Behavior on opacity { enabled: root.animateTabSwitch; NumberAnimation { duration: Math.round(Bridge.animDuration * 0.8) } }
                        asynchronous: false
                        active: root.ccPage === root.idxTasks || opacity > 0.01
                        focus: true
                        sourceComponent: Column {
                            spacing: 6 * root.s

                            // Task Manager Title + Total Network + Settings Shortcut
                            Item {
                                width: parent.width
                                height: 20 * root.s

                                Text {
                                    anchors.left: parent.left
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: Bridge.tr.task_manager || "Görev Yöneticisi"
                                    color: Bridge.textColor
                                    font.pixelSize: 10.5 * root.s
                                    font.bold: true
                                }

                                Row {
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 6 * root.s

                                    Text {
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: (Bridge.tr.net_prefix || "Ağ") + ": " + Bridge.netTotalText
                                        color: root.accentCol
                                        font.pixelSize: 9 * root.s
                                        font.bold: true
                                    }

                                    Rectangle {
                                        width: 46 * root.s
                                        height: 18 * root.s
                                        radius: 9 * root.s
                                        color: Qt.rgba(1, 1, 1, 0.10)
                                        Text { anchors.centerIn: parent; text: Bridge.tr.refresh || "Yenile"; color: Bridge.textColor; font.pixelSize: 8.5 * root.s; font.bold: true }
                                        MouseArea { anchors.fill: parent; onClicked: Bridge.refreshTaskManager() }
                                    }
                                }
                            }

                            // Sortable Column Headers
                            Rectangle {
                                width: parent.width
                                height: 20 * root.s
                                radius: 6 * root.s
                                color: Qt.rgba(1, 1, 1, 0.07)

                                Row {
                                    anchors.fill: parent
                                    anchors.leftMargin: 8 * root.s
                                    anchors.rightMargin: 8 * root.s

                                    Text {
                                        width: parent.width - 198 * root.s
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: Bridge.tr.app_col || "Uygulama"
                                        color: "#94a3b8"
                                        font.pixelSize: 8.5 * root.s
                                        font.bold: true
                                    }

                                    Repeater {
                                        model: [
                                            { key: "cpu", label: Bridge.tr.cpu_col || "CPU", w: 44 },
                                            { key: "mem", label: Bridge.tr.mem_col || "Bellek", w: 50 },
                                            { key: "disk", label: Bridge.tr.disk_col || "Disk", w: 54 },
                                            { key: "net", label: "TCP", w: 50 }
                                        ]
                                        Text {
                                            width: modelData.w * root.s
                                            anchors.verticalCenter: parent.verticalCenter
                                            horizontalAlignment: Text.AlignRight
                                            text: Bridge.taskSort === modelData.key ? (modelData.label + " ▾") : modelData.label
                                            color: Bridge.taskSort === modelData.key ? root.accentCol : "#94a3b8"
                                            font.pixelSize: 8.5 * root.s
                                            font.bold: true
                                            MouseArea {
                                                anchors.fill: parent
                                                onClicked: Bridge.setTaskSort(modelData.key)
                                            }
                                        }
                                    }
                                }
                            }

                            // Scrollable Process List (In-place ListModel sync so scroll position NEVER resets!)
                            ListModel {
                                id: tmListModel
                                Component.onCompleted: syncFromBridge()
                                function syncFromBridge() {
                                    var rows = Bridge.taskList;
                                    if (!rows) return;
                                    var i = 0;
                                    for (i = 0; i < rows.length; i++) {
                                        if (i < count) {
                                            set(i, rows[i]);
                                        } else {
                                            append(rows[i]);
                                        }
                                    }
                                    while (count > rows.length) {
                                        remove(count - 1);
                                    }
                                }
                            }

                            Connections {
                                target: Bridge
                                function onTaskListChanged() {
                                    tmListModel.syncFromBridge();
                                }
                            }

                            PageListView {
                                scrollKey: "tasks"
                                id: tmListView
                                width: parent.width
                                height: 158 * root.s
                                clip: true
                                spacing: 3 * root.s
                                boundsBehavior: Flickable.StopAtBounds
                                interactive: contentHeight > height && !root.wheelPagingActive
                                model: tmListModel

                                WheelHandler {
                                    target: null
                                    acceptedDevices: PointerDevice.AllDevices
                                    orientation: Qt.Vertical
                                    onWheel: function(event) {
                                        root.handleListWheel(tmListView, event);
                                    }
                                }
                                WheelHandler {
                                    target: null
                                    acceptedDevices: PointerDevice.AllDevices
                                    orientation: Qt.Horizontal
                                    onWheel: function(event) {
                                        root.handleListWheel(tmListView, event);
                                    }
                                }

                                delegate: Rectangle {
                                    width: tmListView.width
                                    height: 26 * root.s
                                    radius: 7 * root.s
                                    property bool isSel: root.ctxTaskIdx === index
                                    color: isSel
                                        ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.22)
                                        : (tmHover.containsMouse ? Qt.rgba(1, 1, 1, 0.10) : Qt.rgba(1, 1, 1, 0.05))
                                    border.width: isSel ? 1 : 0
                                    border.color: root.accentCol

                                    Row {
                                        anchors.fill: parent
                                        anchors.leftMargin: 6 * root.s
                                        anchors.rightMargin: 8 * root.s

                                        Item {
                                            width: parent.width - 198 * root.s
                                            height: parent.height

                                            Image {
                                                id: tmIcon
                                                cache: false
                                                width: 14 * root.s
                                                height: 14 * root.s
                                                anchors.left: parent.left
                                                anchors.verticalCenter: parent.verticalCenter
                                                source: model.iconUrl || ""
                                                fillMode: Image.PreserveAspectFit
                                                smooth: true
                                                asynchronous: true
                                                sourceSize.width: 36
                                                sourceSize.height: 36
                                                visible: status === Image.Ready && String(model.iconUrl || "") !== ""
                                            }

                                            Text {
                                                anchors.left: tmIcon.right
                                                anchors.right: parent.right
                                                anchors.leftMargin: 5 * root.s
                                                anchors.rightMargin: 4 * root.s
                                                anchors.verticalCenter: parent.verticalCenter
                                                text: model.name
                                                elide: Text.ElideRight
                                                color: Bridge.textColor
                                                font.pixelSize: 9.2 * root.s
                                                font.bold: true
                                            }
                                        }

                                        Text {
                                            width: 44 * root.s
                                            anchors.verticalCenter: parent.verticalCenter
                                            horizontalAlignment: Text.AlignRight
                                            text: model.cpuText
                                            color: Bridge.textColor
                                            font.pixelSize: 8.8 * root.s
                                        }
                                        Text {
                                            width: 50 * root.s
                                            anchors.verticalCenter: parent.verticalCenter
                                            horizontalAlignment: Text.AlignRight
                                            text: model.memText
                                            color: Bridge.textColor
                                            font.pixelSize: 8.8 * root.s
                                        }
                                        Text {
                                            width: 54 * root.s
                                            anchors.verticalCenter: parent.verticalCenter
                                            horizontalAlignment: Text.AlignRight
                                            text: model.diskText
                                            color: "#cbd5e1"
                                            font.pixelSize: 8.4 * root.s
                                        }
                                        Text {
                                            width: 50 * root.s
                                            anchors.verticalCenter: parent.verticalCenter
                                            horizontalAlignment: Text.AlignRight
                                            text: model.netText
                                            color: model.netText !== "0 B/s" ? root.accentCol : "#94a3b8"
                                            font.pixelSize: 8.4 * root.s
                                        }
                                    }

                                    MouseArea {
                                        id: tmHover
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                                        pressAndHoldInterval: 320
                                        onClicked: function(mouse) {
                                            if (mouse.button === Qt.RightButton || root.ctxTaskIdx === index) {
                                                if (root.ctxTaskIdx === index) {
                                                    root.ctxTaskIdx = -1;
                                                } else {
                                                    root.ctxTaskIdx = index;
                                                    root.ctxTaskData = { name: model.name, pidsCsv: model.pidsCsv };
                                                }
                                            } else {
                                                root.ctxTaskIdx = index;
                                                root.ctxTaskData = { name: model.name, pidsCsv: model.pidsCsv };
                                            }
                                        }
                                        onPressAndHold: {
                                            root.ctxTaskIdx = index;
                                            root.ctxTaskData = { name: model.name, pidsCsv: model.pidsCsv };
                                        }
                                    }
                                }
                            }

                            // Right-Click Task Context Menu (Görevi Sonlandır, Zorla Sonlandır, Duraklat, Devam Ettir, Ayarlar)
                            Loader {
                                width: parent.width
                                visible: active
                                asynchronous: false
                                active: root.ctxTaskIdx >= 0
                                sourceComponent: Rectangle {
                                    height: 62 * root.s
                                    radius: 10 * root.s
                                    color: Qt.rgba(1, 1, 1, 0.09)
                                    border.width: 1
                                    border.color: Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.42)

                                    Column {
                                        anchors.fill: parent
                                        anchors.margins: 6 * root.s
                                        spacing: 5 * root.s

                                        Item {
                                            width: parent.width
                                            height: 18 * root.s
                                            Text {
                                                anchors.left: parent.left
                                                anchors.verticalCenter: parent.verticalCenter
                                                text: (root.ctxTaskData.name || "Görev") + " İşlemleri"
                                                color: root.accentCol
                                                font.pixelSize: 9.2 * root.s
                                                font.bold: true
                                            }
                                            Rectangle {
                                                width: 16 * root.s; height: 16 * root.s; radius: 8 * root.s
                                                color: Qt.rgba(1, 1, 1, 0.12)
                                                anchors.right: parent.right
                                                anchors.verticalCenter: parent.verticalCenter
                                                SysIcon { anchors.centerIn: parent; kind: "close"; iconColor: Bridge.textColor; width: 8.5 * root.s; height: 8.5 * root.s }
                                                MouseArea { anchors.fill: parent; onClicked: root.ctxTaskIdx = -1 }
                                            }
                                        }

                                        Row {
                                            width: parent.width
                                            spacing: 5 * root.s

                                            Repeater {
                                                model: [
                                                    { label: Bridge.tr.end_task || "Sonlandır", act: "term", danger: true },
                                                    { label: Bridge.tr.force_kill || "Zorla", act: "kill", danger: true },
                                                    { label: Bridge.tr.pause_task || "Duraklat", act: "pause", danger: false },
                                                    { label: Bridge.tr.resume_task || "Devam", act: "resume", danger: false },
                                                    { label: Bridge.tr.settings || "Ayarlar", act: "settings", danger: false }
                                                ]
                                                Rectangle {
                                                    width: (parent.width - 20 * root.s) / 5
                                                    height: 25 * root.s
                                                    radius: 7 * root.s
                                                    color: modelData.danger ? Qt.rgba(239/255, 68/255, 68/255, 0.25) : Qt.rgba(1, 1, 1, 0.08)
                                                    border.width: modelData.danger ? 1 : 0
                                                    border.color: Qt.rgba(239/255, 68/255, 68/255, 0.45)

                                                    Text {
                                                        anchors.centerIn: parent
                                                        text: modelData.label
                                                        color: modelData.danger ? "#f87171" : Bridge.textColor
                                                        font.pixelSize: 8.6 * root.s
                                                        font.bold: true
                                                    }
                                                    MouseArea {
                                                        anchors.fill: parent
                                                        onClicked: {
                                                            if (modelData.act === "settings") {
                                                                root.ctxTaskIdx = -1;
                                                                Bridge.openGuiSettings();
                                                            } else {
                                                                var pcsv = String(root.ctxTaskData.pidsCsv || "");
                                                                root.ctxTaskIdx = -1;
                                                                Bridge.taskAction(pcsv, modelData.act);
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // MAIN CONTROLS + SLIDERS + INTEGRATED MEDIA PLAYER (CUSTOMIZABLE ORDER & SIZES!)
                    Loader {
                        id: ccPage1
                        width: parent.width
                        x: (root.idxControls - root.ccPage) * (width + 24 * root.s)
                        opacity: root.ccPage === root.idxControls ? 1.0 : 0.0
                        visible: opacity > 0.01
                        enabled: root.ccPage === root.idxControls
                        Behavior on x { enabled: root.animateTabSwitch && !Bridge.reduceMotion; NumberAnimation { duration: Bridge.animDuration; easing.type: Easing.OutCubic } }
                        Behavior on opacity { enabled: root.animateTabSwitch; NumberAnimation { duration: Math.round(Bridge.animDuration * 0.8) } }
                        asynchronous: false
                        active: root.ccPage === root.idxControls || opacity > 0.01
                        focus: true
                        sourceComponent: Column {
                            spacing: 8 * root.s

                            Repeater {
                                model: Bridge.ccControlsSections
                                Column {
                                    id: ctrlSecCol
                                    readonly property string secId: modelData.id
                                    readonly property bool secVis: Boolean(modelData.visible)
                                    width: ccPage1.width
                                    spacing: 4 * root.s
                                    opacity: (!secVis && root.ccEditMode) ? 0.48 : 1.0
                                    visible: root.ccEditMode || (secVis && (secId !== "media" || Bridge.hasMedia))

                                    SectionEditHeader {
                                        pageKey: "controls"
                                        secId: ctrlSecCol.secId
                                        secLabel: modelData.label || ""
                                        secVisible: ctrlSecCol.secVis
                                        secIndex: index
                                        secCount: Bridge.ccControlsSections.length
                                    }

                                    // 1. Quick Toggle Tiles Grid
                                    Loader {
                                        width: parent.width
                                        visible: active
                                        asynchronous: false
                                        active: (ctrlSecCol.secVis || root.ccEditMode) && ctrlSecCol.secId === "tiles" && Bridge.ccControlsTiles.length > 0
                                        sourceComponent: Grid {
                                            id: ctrlTilesGrid
                                            readonly property int tCount: Math.max(1, Bridge.ccControlsTiles.length)
                                            columns: Bridge.ccControlsTileStyle === "large" ? Math.min(2, tCount) : Math.min(4, tCount)
                                            columnSpacing: 8 * root.s
                                            rowSpacing: 8 * root.s

                                            Repeater {
                                                model: Bridge.ccControlsTiles
                                                DynamicQuickTile {
                                                    tileId: modelData
                                                    tileStyle: Bridge.ccControlsTileStyle
                                                    pageKey: "controls"
                                                    tileIndex: index
                                                    tileCount: Bridge.ccControlsTiles.length
                                                    gridCols: ctrlTilesGrid.columns
                                                    cellW: (ctrlTilesGrid.width - (ctrlTilesGrid.columns - 1) * 8 * root.s) / Math.max(1, ctrlTilesGrid.columns)
                                                }
                                            }
                                        }
                                    }

                                    // 2. Interactive Volume Slider + Audio Devices Button
                                    Loader {
                                        width: parent.width
                                        visible: active
                                        asynchronous: false
                                        active: (ctrlSecCol.secVis || root.ccEditMode) && ctrlSecCol.secId === "volume"
                                        sourceComponent: Rectangle {
                                            height: 30 * root.s
                                            radius: 10 * root.s
                                            color: Qt.rgba(1, 1, 1, 0.07)

                                            Row {
                                                anchors.fill: parent
                                                anchors.leftMargin: 8 * root.s
                                                anchors.rightMargin: 6 * root.s
                                                spacing: 6 * root.s

                                                Item {
                                                    width: 22 * root.s
                                                    height: 22 * root.s
                                                    anchors.verticalCenter: parent.verticalCenter

                                                    SysIcon {
                                                        anchors.centerIn: parent
                                                        kind: Bridge.volMuted ? "mute" : "volume"
                                                        iconColor: Bridge.volMuted ? "#f43f5e" : root.accentCol
                                                        width: 14 * root.s
                                                        height: 14 * root.s
                                                    }

                                                    MouseArea {
                                                        anchors.fill: parent
                                                        enabled: !root.ccEditMode
                                                        cursorShape: Qt.PointingHandCursor
                                                        onClicked: Bridge.toggleMute()
                                                    }
                                                }

                                                Item {
                                                    width: parent.width - 96 * root.s
                                                    height: parent.height
                                                    anchors.verticalCenter: parent.verticalCenter

                                                    Rectangle {
                                                        anchors.verticalCenter: parent.verticalCenter
                                                        width: parent.width
                                                        height: 6 * root.s
                                                        radius: 3 * root.s
                                                        color: Qt.rgba(1, 1, 1, 0.16)

                                                        Rectangle {
                                                            width: parent.width * (Bridge.volMuted ? 0 : (Bridge.volPct / 100.0))
                                                            height: parent.height
                                                            radius: parent.radius
                                                            color: root.accentCol
                                                        }
                                                    }

                                                    MouseArea {
                                                        anchors.fill: parent
                                                        enabled: !root.ccEditMode
                                                        onPressed: function(mouse) {
                                                            Bridge.setSystemVolume(Math.round((mouse.x / width) * 100));
                                                        }
                                                        onPositionChanged: function(mouse) {
                                                            if (pressed) {
                                                                Bridge.setSystemVolume(Math.round((mouse.x / width) * 100));
                                                            }
                                                        }
                                                    }
                                                }

                                                Text {
                                                    text: Bridge.volMuted ? "0%" : (Bridge.volPct + "%")
                                                    color: Bridge.textColor
                                                    font.pixelSize: 10.5 * root.s
                                                    font.bold: true
                                                    width: 30 * root.s
                                                    horizontalAlignment: Text.AlignRight
                                                    anchors.verticalCenter: parent.verticalCenter
                                                }

                                                Rectangle {
                                                    width: 22 * root.s
                                                    height: 22 * root.s
                                                    radius: 7 * root.s
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    color: audioBtnMa.containsMouse ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.24) : Qt.rgba(1, 1, 1, 0.10)

                                                    Text {
                                                        anchors.centerIn: parent
                                                        text: "›"
                                                        color: audioBtnMa.containsMouse ? root.accentCol : Bridge.textColor
                                                        font.pixelSize: 14 * root.s
                                                        font.bold: true
                                                    }

                                                    MouseArea {
                                                        id: audioBtnMa
                                                        anchors.fill: parent
                                                        hoverEnabled: true
                                                        enabled: !root.ccEditMode
                                                        cursorShape: Qt.PointingHandCursor
                                                        onClicked: Bridge.openSubMenu("audio")
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    // 3. Interactive Brightness Slider + Display & Theme Submenu Button
                                    Loader {
                                        width: parent.width
                                        visible: active
                                        asynchronous: false
                                        active: (ctrlSecCol.secVis || root.ccEditMode) && ctrlSecCol.secId === "brightness"
                                        sourceComponent: Rectangle {
                                            height: 30 * root.s
                                            radius: 10 * root.s
                                            color: Qt.rgba(1, 1, 1, 0.07)

                                            Row {
                                                anchors.fill: parent
                                                anchors.leftMargin: 10 * root.s
                                                anchors.rightMargin: 10 * root.s
                                                spacing: 8 * root.s

                                                Item {
                                                    width: 22 * root.s
                                                    height: 22 * root.s
                                                    anchors.verticalCenter: parent.verticalCenter

                                                    SysIcon {
                                                        anchors.centerIn: parent
                                                        kind: Bridge.nightLightOn ? "nightlight" : "brightness"
                                                        iconColor: Bridge.nightLightOn ? "#f59e0b" : "#fbbf24"
                                                        width: 14 * root.s
                                                        height: 14 * root.s
                                                    }

                                                    MouseArea {
                                                        anchors.fill: parent
                                                        enabled: !root.ccEditMode
                                                        cursorShape: Qt.PointingHandCursor
                                                        onClicked: Bridge.toggleNightLight()
                                                    }
                                                }

                                                Item {
                                                    width: parent.width - 96 * root.s
                                                    height: parent.height
                                                    anchors.verticalCenter: parent.verticalCenter

                                                    Rectangle {
                                                        anchors.verticalCenter: parent.verticalCenter
                                                        width: parent.width
                                                        height: 6 * root.s
                                                        radius: 3 * root.s
                                                        color: Qt.rgba(1, 1, 1, 0.16)

                                                        Rectangle {
                                                            width: parent.width * (Bridge.briPct / 100.0)
                                                            height: parent.height
                                                            radius: parent.radius
                                                            color: "#fbbf24"
                                                        }
                                                    }

                                                    MouseArea {
                                                        anchors.fill: parent
                                                        enabled: !root.ccEditMode
                                                        onPressed: function(mouse) {
                                                            Bridge.setSystemBrightness(Math.round((mouse.x / width) * 100));
                                                        }
                                                        onPositionChanged: function(mouse) {
                                                            if (pressed) {
                                                                Bridge.setSystemBrightness(Math.round((mouse.x / width) * 100));
                                                            }
                                                        }
                                                    }
                                                }

                                                Text {
                                                    text: Bridge.briPct + "%"
                                                    color: Bridge.textColor
                                                    font.pixelSize: 10.5 * root.s
                                                    font.bold: true
                                                    width: 30 * root.s
                                                    horizontalAlignment: Text.AlignRight
                                                    anchors.verticalCenter: parent.verticalCenter
                                                }

                                                Rectangle {
                                                    width: 22 * root.s
                                                    height: 22 * root.s
                                                    radius: 7 * root.s
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    color: dispBtnMa.containsMouse ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.24) : Qt.rgba(1, 1, 1, 0.10)

                                                    Text {
                                                        anchors.centerIn: parent
                                                        text: "›"
                                                        color: dispBtnMa.containsMouse ? root.accentCol : Bridge.textColor
                                                        font.pixelSize: 14 * root.s
                                                        font.bold: true
                                                    }

                                                    MouseArea {
                                                        id: dispBtnMa
                                                        anchors.fill: parent
                                                        hoverEnabled: true
                                                        enabled: !root.ccEditMode
                                                        cursorShape: Qt.PointingHandCursor
                                                        onClicked: Bridge.openSubMenu("display")
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    // 4. Media Player Card (With Integrated MediaSeekBar Inside!)
                                    Loader {
                                        width: parent.width
                                        visible: active
                                        asynchronous: false
                                        active: (ctrlSecCol.secVis || root.ccEditMode) && ctrlSecCol.secId === "media" && (Bridge.hasMedia || root.ccEditMode)
                                        sourceComponent: Rectangle {
                                            height: Bridge.hasMedia ? ((Bridge.trackLenSec > 0 ? 68 : 48) * root.s) : (32 * root.s)
                                            radius: 11 * root.s
                                            color: Qt.rgba(1, 1, 1, 0.07)
                                            clip: true

                                            MediaBgEffect {
                                                cornerRadius: 11 * root.s
                                                visible: Bridge.hasMedia
                                            }

                                            Text {
                                                anchors.centerIn: parent
                                                text: Bridge.tr.media_edit_placeholder || "Medya Oynatıcı (Müzik çaldığında görünür)"
                                                color: "#94a3b8"
                                                font.pixelSize: 9 * root.s
                                                visible: !Bridge.hasMedia && root.ccEditMode
                                            }

                                            Item {
                                                anchors.left: parent.left
                                                anchors.right: parent.right
                                                anchors.top: parent.top
                                                anchors.topMargin: Bridge.trackLenSec > 0 ? (7 * root.s) : (9 * root.s)
                                                anchors.leftMargin: 10 * root.s
                                                anchors.rightMargin: 10 * root.s
                                                height: 30 * root.s
                                                visible: Bridge.hasMedia

                                                MediaCover {
                                                    id: ccMusicIcon
                                                    width: 30 * root.s
                                                    height: width
                                                    anchors.left: parent.left
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    fallbackIconSize: 14 * root.s
                                                }

                                                Row {
                                                    id: ccMediaBtns
                                                    spacing: 5 * root.s
                                                    anchors.right: parent.right
                                                    anchors.verticalCenter: parent.verticalCenter

                                                    Rectangle {
                                                        width: 24 * root.s; height: 24 * root.s; radius: 12 * root.s
                                                        color: Qt.rgba(0, 0, 0, 0.35)
                                                        border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.15)
                                                        MediaIcon { kind: "prev"; iconColor: Bridge.textColor; width: 10.5 * root.s; height: 10.5 * root.s }
                                                        MouseArea { anchors.fill: parent; enabled: !root.ccEditMode; onClicked: Bridge.mediaPrev() }
                                                    }
                                                    Rectangle {
                                                        width: 26 * root.s; height: 26 * root.s; radius: 13 * root.s
                                                        color: root.mediaColor1
                                                        MediaIcon { kind: Bridge.isPlaying ? "pause" : "play"; iconColor: "#0d0e13"; width: 11.5 * root.s; height: 11.5 * root.s }
                                                        MouseArea { anchors.fill: parent; enabled: !root.ccEditMode; onClicked: Bridge.mediaPlayPause() }
                                                    }
                                                    Rectangle {
                                                        width: 24 * root.s; height: 24 * root.s; radius: 12 * root.s
                                                        color: Qt.rgba(0, 0, 0, 0.35)
                                                        border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.15)
                                                        MediaIcon { kind: "next"; iconColor: Bridge.textColor; width: 10.5 * root.s; height: 10.5 * root.s }
                                                        MouseArea { anchors.fill: parent; enabled: !root.ccEditMode; onClicked: Bridge.mediaNext() }
                                                    }
                                                }

                                                Column {
                                                    anchors.left: ccMusicIcon.right
                                                    anchors.right: ccMediaBtns.left
                                                    anchors.leftMargin: 8 * root.s
                                                    anchors.rightMargin: 8 * root.s
                                                    anchors.verticalCenter: parent.verticalCenter

                                                    MarqueeText {
                                                        text: Bridge.trackTitle || "Medya"
                                                        color: Bridge.textColor
                                                        fontPixelSize: 11 * root.s
                                                        fontBold: true
                                                        width: parent.width
                                                    }
                                                    MarqueeText {
                                                        text: Bridge.trackArtist
                                                        color: "#cbd5e1"
                                                        fontPixelSize: 9.5 * root.s
                                                        width: parent.width
                                                    }
                                                }
                                            }

                                            Item {
                                                anchors.left: parent.left
                                                anchors.right: parent.right
                                                anchors.bottom: parent.bottom
                                                anchors.leftMargin: 5 * root.s
                                                anchors.rightMargin: 5 * root.s
                                                anchors.bottomMargin: 6 * root.s
                                                height: 14 * root.s
                                                visible: Bridge.hasMedia && Bridge.trackLenSec > 0
                                                MediaSeekBar {}
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // EXTRA TOGGLES + APP SHORTCUTS PAGE (CUSTOMIZABLE ORDER & SIZES!)
                    Loader {
                        id: ccPage2
                        width: parent.width
                        x: (root.idxApps - root.ccPage) * (width + 24 * root.s)
                        opacity: root.ccPage === root.idxApps ? 1.0 : 0.0
                        visible: opacity > 0.01
                        enabled: root.ccPage === root.idxApps
                        Behavior on x { enabled: root.animateTabSwitch && !Bridge.reduceMotion; NumberAnimation { duration: Bridge.animDuration; easing.type: Easing.OutCubic } }
                        Behavior on opacity { enabled: root.animateTabSwitch; NumberAnimation { duration: Math.round(Bridge.animDuration * 0.8) } }
                        asynchronous: false
                        active: root.ccPage === root.idxApps || opacity > 0.01
                        focus: true
                        sourceComponent: Column {
                            spacing: 8 * root.s

                            Repeater {
                                model: Bridge.ccAppsSections
                                Column {
                                    id: appsSecCol
                                    readonly property string secId: modelData.id
                                    readonly property bool secVis: Boolean(modelData.visible)
                                    width: ccPage2.width
                                    spacing: 4 * root.s
                                    opacity: (!secVis && root.ccEditMode) ? 0.48 : 1.0
                                    visible: root.ccEditMode || secVis

                                    SectionEditHeader {
                                        pageKey: "apps"
                                        secId: appsSecCol.secId
                                        secLabel: modelData.label || ""
                                        secVisible: appsSecCol.secVis
                                        secIndex: index
                                        secCount: Bridge.ccAppsSections.length
                                    }

                                    // Extra Quick Toggles Grid
                                    Loader {
                                        width: parent.width
                                        visible: active
                                        asynchronous: false
                                        active: (appsSecCol.secVis || root.ccEditMode) && appsSecCol.secId === "tiles" && Bridge.ccAppsTiles.length > 0
                                        sourceComponent: Grid {
                                            id: appsTilesGrid
                                            readonly property int tCount: Math.max(1, Bridge.ccAppsTiles.length)
                                            columns: Bridge.ccAppsTileStyle === "large" ? Math.min(2, tCount) : Math.min(4, tCount)
                                            columnSpacing: 8 * root.s
                                            rowSpacing: 8 * root.s

                                            Repeater {
                                                model: Bridge.ccAppsTiles
                                                DynamicQuickTile {
                                                    tileId: modelData
                                                    tileStyle: Bridge.ccAppsTileStyle
                                                    pageKey: "apps"
                                                    tileIndex: index
                                                    tileCount: Bridge.ccAppsTiles.length
                                                    gridCols: appsTilesGrid.columns
                                                    cellW: (appsTilesGrid.width - (appsTilesGrid.columns - 1) * 8 * root.s) / Math.max(1, appsTilesGrid.columns)
                                                }
                                            }
                                        }
                                    }

                                    // Customizable Quick Application Shortcuts Row
                                    Loader {
                                        width: parent.width
                                        visible: active
                                        asynchronous: false
                                        active: (appsSecCol.secVis || root.ccEditMode) && appsSecCol.secId === "shortcuts" && Bridge.shortcuts.length > 0
                                        sourceComponent: Row {
                                            readonly property real baseScH: Bridge.ccShortcutSize === "compact"
                                                ? (Bridge.showShortcutLabels ? 36 : 30)
                                                : (Bridge.ccShortcutSize === "large" ? (Bridge.showShortcutLabels ? 54 : 46) : (Bridge.showShortcutLabels ? 44 : 38))
                                            height: (baseScH + (root.ccEditMode ? 14 : 0)) * root.s
                                            spacing: 6 * root.s

                                            Repeater {
                                                model: Bridge.shortcuts
                                                Rectangle {
                                                    id: scItemRect
                                                    property int count: Math.max(1, Bridge.shortcuts.length)
                                                    property bool isCtxOpen: root.ctxAppIdx === index
                                                    readonly property real icSz: Bridge.ccShortcutSize === "compact"
                                                        ? (Bridge.showShortcutLabels ? 16 : 18)
                                                        : (Bridge.ccShortcutSize === "large" ? (Bridge.showShortcutLabels ? 25 : 28) : (Bridge.showShortcutLabels ? 20 : 23))
                                                    width: (parent.width - (count - 1) * 6 * root.s) / count
                                                    height: parent.height
                                                    radius: 10 * root.s
                                                    color: isCtxOpen ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.24) : Qt.rgba(1, 1, 1, 0.08)
                                                    border.width: 1
                                                    border.color: root.ccEditMode
                                                        ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.45)
                                                        : (isCtxOpen ? root.accentCol : Qt.rgba(1, 1, 1, 0.08))

                                                    Column {
                                                        anchors.horizontalCenter: parent.horizontalCenter
                                                        anchors.verticalCenter: parent.verticalCenter
                                                        anchors.verticalCenterOffset: root.ccEditMode ? (-7 * root.s) : 0
                                                        spacing: 2 * root.s

                                                        Image {
                                                            anchors.horizontalCenter: parent.horizontalCenter
                                                            source: modelData.iconUrl || ""
                                                            width: scItemRect.icSz * root.s
                                                            height: scItemRect.icSz * root.s
                                                            asynchronous: true
                                                            sourceSize: Qt.size(Math.max(1, Math.ceil(width * Screen.devicePixelRatio)),
                                                                                Math.max(1, Math.ceil(height * Screen.devicePixelRatio)))
                                                            fillMode: Image.PreserveAspectFit
                                                            smooth: true
                                                        }

                                                        MarqueeText {
                                                            anchors.horizontalCenter: parent.horizontalCenter
                                                            text: modelData.name || "Uygulama"
                                                            color: Bridge.textColor
                                                            fontPixelSize: (Bridge.ccShortcutSize === "compact" ? 8.2 : 9) * root.s
                                                            fontBold: true
                                                            width: scItemRect.width - 6 * root.s
                                                            horizontalAlignment: Text.AlignHCenter
                                                            visible: Bridge.showShortcutLabels
                                                        }
                                                    }

                                                    MouseArea {
                                                        anchors.fill: parent
                                                        enabled: !root.ccEditMode
                                                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                                                        pressAndHoldInterval: 320
                                                        onClicked: function(mouse) {
                                                            if (mouse.button === Qt.RightButton) {
                                                                if (root.ctxAppIdx === index) {
                                                                    root.ctxAppIdx = -1;
                                                                } else {
                                                                    root.ctxAppIdx = index;
                                                                    root.ctxAppActions = modelData.actions || [];
                                                                    root.ctxAppName = modelData.name || "Uygulama";
                                                                    root.ctxAppIconUrl = modelData.iconUrl || "";
                                                                }
                                                            } else {
                                                                root.ctxAppIdx = -1;
                                                                Bridge.launchShortcut(modelData.cmd);
                                                            }
                                                        }
                                                        onPressAndHold: {
                                                            root.ctxAppIdx = index;
                                                            root.ctxAppActions = modelData.actions || [];
                                                            root.ctxAppName = modelData.name || "Uygulama";
                                                            root.ctxAppIconUrl = modelData.iconUrl || "";
                                                        }
                                                    }

                                                    // Reorder App Shortcuts ‹ › in Edit Mode
                                                    Rectangle {
                                                        anchors.left: parent.left
                                                        anchors.right: parent.right
                                                        anchors.bottom: parent.bottom
                                                        height: 14 * root.s
                                                        radius: 6 * root.s
                                                        color: Qt.rgba(0, 0, 0, 0.55)
                                                        visible: root.ccEditMode

                                                        Row {
                                                            anchors.centerIn: parent
                                                            spacing: 8 * root.s
                                                            Text {
                                                                text: "‹"
                                                                color: index > 0 ? "#ffffff" : "#64748b"
                                                                font.pixelSize: 10.5 * root.s
                                                                font.bold: true
                                                                MouseArea {
                                                                    anchors.fill: parent
                                                                    anchors.margins: -4
                                                                    onClicked: if (index > 0) Bridge.moveAppShortcut(index, -1)
                                                                }
                                                            }
                                                            Text {
                                                                text: "›"
                                                                color: index < scItemRect.count - 1 ? "#ffffff" : "#64748b"
                                                                font.pixelSize: 10.5 * root.s
                                                                font.bold: true
                                                                MouseArea {
                                                                    anchors.fill: parent
                                                                    anchors.margins: -4
                                                                    onClicked: if (index < scItemRect.count - 1) Bridge.moveAppShortcut(index, 1)
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // In-Island Right-Click Application Context Menu (e.g. Chrome: Yeni Sekme Aç, Yeni Pencere Aç, Yeni Gizli Pencere Aç)
                            Loader {
                                width: parent.width
                                visible: active
                                asynchronous: false
                                active: root.ctxAppIdx >= 0 && root.ctxAppActions.length > 0
                                sourceComponent: Rectangle {
                                    height: (root.ctxAppActions.length * 30 + 30) * root.s
                                    radius: 11 * root.s
                                    color: Qt.rgba(1, 1, 1, 0.08)
                                    border.width: 1
                                    border.color: Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.38)
                                    clip: true

                                    Column {
                                        anchors.fill: parent
                                        anchors.margins: 6 * root.s
                                        spacing: 4 * root.s

                                        // Context Menu Header
                                        Item {
                                            width: parent.width
                                            height: 20 * root.s

                                            Row {
                                                anchors.left: parent.left
                                                anchors.leftMargin: 4 * root.s
                                                anchors.verticalCenter: parent.verticalCenter
                                                spacing: 6 * root.s

                                                Image {
                                                    width: 14 * root.s
                                                    height: 14 * root.s
                                                    source: root.ctxAppIconUrl
                                                    asynchronous: true
                                                    sourceSize: Qt.size(Math.max(1, Math.ceil(width * Screen.devicePixelRatio)),
                                                                        Math.max(1, Math.ceil(height * Screen.devicePixelRatio)))
                                                    fillMode: Image.PreserveAspectFit
                                                    smooth: true
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    visible: status === Image.Ready && root.ctxAppIconUrl !== ""
                                                }

                                                Text {
                                                    text: root.ctxAppName + " Seçenekleri"
                                                    color: root.accentCol
                                                    font.pixelSize: 9.5 * root.s
                                                    font.bold: true
                                                    anchors.verticalCenter: parent.verticalCenter
                                                }
                                            }

                                            Rectangle {
                                                width: 18 * root.s
                                                height: 18 * root.s
                                                radius: 9 * root.s
                                                color: Qt.rgba(1, 1, 1, 0.12)
                                                anchors.right: parent.right
                                                anchors.verticalCenter: parent.verticalCenter
                                                SysIcon {
                                                    anchors.centerIn: parent
                                                    kind: "close"
                                                    iconColor: Bridge.textColor
                                                    width: 9 * root.s
                                                    height: 9 * root.s
                                                }
                                                MouseArea {
                                                    anchors.fill: parent
                                                    onClicked: root.ctxAppIdx = -1
                                                }
                                            }
                                        }

                                        // Context Action Items
                                        Repeater {
                                            model: root.ctxAppActions
                                            Rectangle {
                                                width: parent.width
                                                height: 26 * root.s
                                                radius: 7 * root.s
                                                color: actHover.containsMouse
                                                    ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.24)
                                                    : Qt.rgba(1, 1, 1, 0.05)

                                                MarqueeText {
                                                    anchors.left: parent.left
                                                    anchors.right: parent.right
                                                    anchors.leftMargin: 10 * root.s
                                                    anchors.rightMargin: 10 * root.s
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    text: modelData.label
                                                    color: Bridge.textColor
                                                    fontPixelSize: 10 * root.s
                                                    fontBold: actHover.containsMouse
                                                }

                                                MouseArea {
                                                    id: actHover
                                                    anchors.fill: parent
                                                    hoverEnabled: true
                                                    onClicked: {
                                                        var targetCmd = modelData.cmd;
                                                        root.ctxAppIdx = -1;
                                                        Bridge.launchShortcut(targetCmd);
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // NOTIFICATIONS PANEL PAGE
                    Loader {
                        id: ccPage3
                        width: parent.width
                        x: (root.idxNotifications - root.ccPage) * (width + 24 * root.s)
                        opacity: root.ccPage === root.idxNotifications ? 1.0 : 0.0
                        visible: opacity > 0.01
                        enabled: root.ccPage === root.idxNotifications
                        Behavior on x {
                            enabled: root.animateTabSwitch && !Bridge.reduceMotion
                            NumberAnimation { duration: Math.max(120, Bridge.animDuration); easing.type: Easing.OutCubic }
                        }
                        Behavior on opacity {
                            enabled: root.animateTabSwitch && !Bridge.reduceMotion
                            NumberAnimation { duration: 150 }
                        }
                        asynchronous: false
                        active: root.ccPage === root.idxNotifications || opacity > 0.01
                        focus: true
                        sourceComponent: Column {
                            spacing: 8 * root.s


                            Item {
                                width: parent.width
                                height: 24 * root.s

                                Row {
                                    anchors.left: parent.left
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 6 * root.s

                                    SysIcon {
                                        kind: "bell"
                                        iconColor: root.accentCol
                                        width: 13 * root.s
                                        height: 13 * root.s
                                        anchors.verticalCenter: parent.verticalCenter
                                    }

                                    Text {
                                        text: (Bridge.tr.notifications_title || "Bildirimler") + " (" + Bridge.notifHistory.length + ")"
                                        color: Bridge.textColor
                                        font.pixelSize: 11 * root.s
                                        font.bold: true
                                        anchors.verticalCenter: parent.verticalCenter
                                    }
                                }

                                Row {
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 5 * root.s

                                    Rectangle {
                                        width: 22 * root.s
                                        height: 22 * root.s
                                        radius: 11 * root.s
                                        color: root.notifMutedOpen
                                            ? root.accentCol
                                            : (mutedBtnMouse.containsMouse ? Qt.rgba(1, 1, 1, 0.18) : Qt.rgba(1, 1, 1, 0.10))
                                        visible: Bridge.mutedNotifApps.length > 0 || root.notifMutedOpen

                                        SysIcon {
                                            anchors.centerIn: parent
                                            kind: "mute"
                                            iconColor: root.notifMutedOpen ? "#0d0e13" : root.accentCol
                                            width: 11 * root.s
                                            height: 11 * root.s
                                        }

                                        MouseArea {
                                            id: mutedBtnMouse
                                            anchors.fill: parent
                                            hoverEnabled: true
                                            onClicked: {
                                                root.ctxNotifId = -1;
                                                root.notifMutedOpen = !root.notifMutedOpen;
                                            }
                                        }
                                    }

                                    Rectangle {
                                        width: 60 * root.s
                                        height: 22 * root.s
                                        radius: 11 * root.s
                                        color: clearAllMouse.containsMouse ? Qt.rgba(239/255, 68/255, 68/255, 0.28) : Qt.rgba(1, 1, 1, 0.10)
                                        visible: Bridge.notifHistory.length > 0

                                        Text {
                                            anchors.centerIn: parent
                                            text: Bridge.tr.clear_all || "Temizle"
                                            color: clearAllMouse.containsMouse ? "#f87171" : Bridge.textColor
                                            font.pixelSize: 9.5 * root.s
                                            font.bold: true
                                        }

                                        MouseArea {
                                            id: clearAllMouse
                                            anchors.fill: parent
                                            hoverEnabled: true
                                            onClicked: {
                                                root.ctxNotifId = -1;
                                                Bridge.clearNotifications();
                                            }
                                        }
                                    }
                                }
                            }

                            // Muted / Blocked Apps Management Drawer
                            Loader {
                                width: parent.width
                                visible: active
                                asynchronous: false
                                active: root.notifMutedOpen && Bridge.mutedNotifApps.length > 0
                                sourceComponent: Rectangle {
                                    height: Math.min(130, Bridge.mutedNotifApps.length * 28 + 30) * root.s
                                    radius: 10 * root.s
                                    color: Qt.rgba(1, 1, 1, 0.08)
                                    border.width: 1
                                    border.color: Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.38)
                                    clip: true

                                    Column {
                                        anchors.fill: parent
                                        anchors.margins: 6 * root.s
                                        spacing: 4 * root.s

                                        Item {
                                            width: parent.width
                                            height: 18 * root.s

                                            Text {
                                                anchors.left: parent.left
                                                anchors.leftMargin: 4 * root.s
                                                anchors.verticalCenter: parent.verticalCenter
                                                text: Bridge.tr.notif_muted_apps || "Susturulan / Kapatılan Uygulamalar"
                                                color: root.accentCol
                                                font.pixelSize: 9.2 * root.s
                                                font.bold: true
                                            }

                                            Rectangle {
                                                width: 16 * root.s
                                                height: 16 * root.s
                                                radius: 8 * root.s
                                                color: Qt.rgba(1, 1, 1, 0.12)
                                                anchors.right: parent.right
                                                anchors.verticalCenter: parent.verticalCenter
                                                SysIcon {
                                                    anchors.centerIn: parent
                                                    kind: "close"
                                                    iconColor: Bridge.textColor
                                                    width: 8.5 * root.s
                                                    height: 8.5 * root.s
                                                }
                                                MouseArea {
                                                    anchors.fill: parent
                                                    onClicked: root.notifMutedOpen = false
                                                }
                                            }
                                        }

                                        PageListView {
                                            scrollKey: "muted"
                                            width: parent.width
                                            height: parent.height - 22 * root.s
                                            clip: true
                                            spacing: 3 * root.s
                                            model: Bridge.mutedNotifApps

                                            delegate: Rectangle {
                                                width: ListView.view.width
                                                height: 24 * root.s
                                                radius: 6 * root.s
                                                color: Qt.rgba(1, 1, 1, 0.05)

                                                Text {
                                                    anchors.left: parent.left
                                                    anchors.right: unmuteBtn.left
                                                    anchors.leftMargin: 8 * root.s
                                                    anchors.rightMargin: 6 * root.s
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    text: modelData.name + "  •  " + (modelData.mode === "blocked" ? (Bridge.tr.notif_status_blocked || "Kapalı") : (Bridge.tr.notif_status_silent || "Sessiz"))
                                                    color: Bridge.textColor
                                                    font.pixelSize: 9 * root.s
                                                    elide: Text.ElideRight
                                                }

                                                Rectangle {
                                                    id: unmuteBtn
                                                    width: unmuteTxt.implicitWidth + 12 * root.s
                                                    height: 18 * root.s
                                                    radius: 9 * root.s
                                                    anchors.right: parent.right
                                                    anchors.rightMargin: 5 * root.s
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    color: unmuteMouse.containsMouse
                                                        ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.32)
                                                        : Qt.rgba(1, 1, 1, 0.12)

                                                    Text {
                                                        id: unmuteTxt
                                                        anchors.centerIn: parent
                                                        text: Bridge.tr.notif_unmute_app || "Bildirimleri Yeniden Aç"
                                                        color: root.accentCol
                                                        font.pixelSize: 8.2 * root.s
                                                        font.bold: true
                                                    }

                                                    MouseArea {
                                                        id: unmuteMouse
                                                        anchors.fill: parent
                                                        hoverEnabled: true
                                                        onClicked: {
                                                            Bridge.setAppNotifRule(modelData.key, modelData.name, modelData.iconUrl, "normal");
                                                            if (Bridge.mutedNotifApps.length === 0) {
                                                                root.notifMutedOpen = false;
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // Android-style Long-Press / Right-Click Notification App Mute / Block Menu
                            Loader {
                                width: parent.width
                                visible: active
                                asynchronous: false
                                active: root.ctxNotifId >= 0
                                sourceComponent: Rectangle {
                                    height: 86 * root.s
                                    radius: 10 * root.s
                                    color: Qt.rgba(1, 1, 1, 0.09)
                                    border.width: 1
                                    border.color: Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.42)
                                    clip: true

                                    Column {
                                        anchors.fill: parent
                                        anchors.margins: 6 * root.s
                                        spacing: 4 * root.s

                                        Item {
                                            width: parent.width
                                            height: 18 * root.s

                                            Row {
                                                anchors.left: parent.left
                                                anchors.leftMargin: 4 * root.s
                                                anchors.verticalCenter: parent.verticalCenter
                                                spacing: 6 * root.s

                                                Image {
                                                    width: 13 * root.s
                                                    height: 13 * root.s
                                                    source: root.ctxNotifIconUrl
                                                    asynchronous: true
                                                    sourceSize: Qt.size(Math.max(1, Math.ceil(width * Screen.devicePixelRatio)),
                                                                        Math.max(1, Math.ceil(height * Screen.devicePixelRatio)))
                                                    cache: false
                                                    fillMode: Image.PreserveAspectFit
                                                    smooth: true
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    visible: status === Image.Ready && root.ctxNotifIconUrl !== ""
                                                }

                                                Text {
                                                    text: root.ctxNotifAppName + " — " + (Bridge.tr.notifications_title || "Bildirimler")
                                                    color: root.accentCol
                                                    font.pixelSize: 9.5 * root.s
                                                    font.bold: true
                                                    anchors.verticalCenter: parent.verticalCenter
                                                }
                                            }

                                            Rectangle {
                                                width: 16 * root.s
                                                height: 16 * root.s
                                                radius: 8 * root.s
                                                color: Qt.rgba(1, 1, 1, 0.14)
                                                anchors.right: parent.right
                                                anchors.verticalCenter: parent.verticalCenter
                                                SysIcon {
                                                    anchors.centerIn: parent
                                                    kind: "close"
                                                    iconColor: Bridge.textColor
                                                    width: 8.5 * root.s
                                                    height: 8.5 * root.s
                                                }
                                                MouseArea {
                                                    anchors.fill: parent
                                                    onClicked: root.ctxNotifId = -1
                                                }
                                            }
                                        }

                                        Rectangle {
                                            width: parent.width
                                            height: 24 * root.s
                                            radius: 7 * root.s
                                            color: muteSilentMouse.containsMouse
                                                ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.26)
                                                : Qt.rgba(1, 1, 1, 0.06)

                                            Text {
                                                anchors.left: parent.left
                                                anchors.right: parent.right
                                                anchors.leftMargin: 9 * root.s
                                                anchors.rightMargin: 9 * root.s
                                                anchors.verticalCenter: parent.verticalCenter
                                                text: Bridge.tr.notif_mute_silent || "Sessize Al (Adada Gösterme)"
                                                color: Bridge.textColor
                                                font.pixelSize: 9.3 * root.s
                                                font.bold: muteSilentMouse.containsMouse
                                                elide: Text.ElideRight
                                            }

                                            MouseArea {
                                                id: muteSilentMouse
                                                anchors.fill: parent
                                                hoverEnabled: true
                                                onClicked: {
                                                    Bridge.setAppNotifRule(root.ctxNotifAppKey, root.ctxNotifAppName, root.ctxNotifIconUrl, "silent");
                                                    root.ctxNotifId = -1;
                                                }
                                            }
                                        }

                                        Rectangle {
                                            width: parent.width
                                            height: 24 * root.s
                                            radius: 7 * root.s
                                            color: muteBlockMouse.containsMouse
                                                ? Qt.rgba(239/255, 68/255, 68/255, 0.28)
                                                : Qt.rgba(1, 1, 1, 0.06)

                                            Text {
                                                anchors.left: parent.left
                                                anchors.right: parent.right
                                                anchors.leftMargin: 9 * root.s
                                                anchors.rightMargin: 9 * root.s
                                                anchors.verticalCenter: parent.verticalCenter
                                                text: Bridge.tr.notif_mute_block || "Uygulama Bildirimlerini Kapat"
                                                color: muteBlockMouse.containsMouse ? "#f87171" : Bridge.textColor
                                                font.pixelSize: 9.3 * root.s
                                                font.bold: muteBlockMouse.containsMouse
                                                elide: Text.ElideRight
                                            }

                                            MouseArea {
                                                id: muteBlockMouse
                                                anchors.fill: parent
                                                hoverEnabled: true
                                                onClicked: {
                                                    Bridge.setAppNotifRule(root.ctxNotifAppKey, root.ctxNotifAppName, root.ctxNotifIconUrl, "blocked");
                                                    root.ctxNotifId = -1;
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            Item {
                                width: parent.width
                                height: 162 * root.s
                                visible: Bridge.notifHistory.length === 0

                                Column {
                                    anchors.centerIn: parent
                                    spacing: 6 * root.s

                                    SysIcon {
                                        kind: "bell"
                                        iconColor: Qt.rgba(1, 1, 1, 0.28)
                                        width: 22 * root.s
                                        height: 22 * root.s
                                        anchors.horizontalCenter: parent.horizontalCenter
                                    }

                                    Text {
                                        text: Bridge.tr.no_notifications || "Bildirim yok"
                                        color: "#94a3b8"
                                        font.pixelSize: 10.5 * root.s
                                        anchors.horizontalCenter: parent.horizontalCenter
                                    }
                                }
                            }

                            PageListView {
                                scrollKey: "notifications"
                                id: notifListView
                                width: parent.width
                                height: 162 * root.s
                                clip: true
                                spacing: 5 * root.s
                                boundsBehavior: Flickable.StopAtBounds
                                interactive: contentHeight > height && !root.wheelPagingActive
                                visible: Bridge.notifHistory.length > 0
                                model: Bridge.notifHistory

                                WheelHandler {
                                    target: null
                                    acceptedDevices: PointerDevice.AllDevices
                                    orientation: Qt.Vertical
                                    onWheel: function(event) {
                                        root.handleListWheel(notifListView, event);
                                    }
                                }
                                WheelHandler {
                                    target: null
                                    acceptedDevices: PointerDevice.AllDevices
                                    orientation: Qt.Horizontal
                                    onWheel: function(event) {
                                        root.handleListWheel(notifListView, event);
                                    }
                                }

                                delegate: Rectangle {
                                    id: nCardRect
                                    property int histId: modelData.id || 0
                                    property var itemActions: modelData.actions || []
                                    property bool isCtxTarget: root.ctxNotifId === histId
                                    width: notifListView.width
                                    height: (itemActions.length > 0 ? 64 : 40) * root.s
                                    radius: 9 * root.s
                                    color: isCtxTarget
                                        ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.22)
                                        : (nCardClickMouse.containsMouse ? Qt.rgba(1, 1, 1, 0.11) : Qt.rgba(1, 1, 1, 0.07))
                                    border.width: isCtxTarget ? 1 : 0
                                    border.color: root.accentCol

                                    MouseArea {
                                        id: nCardClickMouse
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                                        pressAndHoldInterval: 340
                                        onClicked: function(mouse) {
                                            if (mouse.button === Qt.RightButton) {
                                                if (root.ctxNotifId === nCardRect.histId) {
                                                    root.ctxNotifId = -1;
                                                } else {
                                                    root.notifMutedOpen = false;
                                                    root.ctxNotifId = nCardRect.histId;
                                                    root.ctxNotifAppKey = String(modelData.appKey || modelData.desktopEntry || modelData.appName || modelData.title || "");
                                                    root.ctxNotifAppName = String(modelData.appName || modelData.title || "Uygulama");
                                                    root.ctxNotifIconUrl = String(modelData.iconUrl || "");
                                                }
                                            } else {
                                                root.ctxNotifId = -1;
                                                Bridge.activateHistoryNotification(modelData.id);
                                            }
                                        }
                                        onPressAndHold: {
                                            root.notifMutedOpen = false;
                                            root.ctxNotifId = nCardRect.histId;
                                            root.ctxNotifAppKey = String(modelData.appKey || modelData.desktopEntry || modelData.appName || modelData.title || "");
                                            root.ctxNotifAppName = String(modelData.appName || modelData.title || "Uygulama");
                                            root.ctxNotifIconUrl = String(modelData.iconUrl || "");
                                        }
                                    }

                                    Item {
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.top: parent.top
                                        anchors.leftMargin: 9 * root.s
                                        anchors.rightMargin: 8 * root.s
                                        height: 40 * root.s

                                        Rectangle {
                                            id: nHistBadge
                                            width: 24 * root.s
                                            height: 24 * root.s
                                            radius: 12 * root.s
                                            color: Qt.rgba(1, 1, 1, 0.10)
                                            anchors.left: parent.left
                                            anchors.verticalCenter: parent.verticalCenter
                                            clip: true

                                            Image {
                                                id: nHistImg
                                                anchors.fill: parent
                                                anchors.margins: 3 * root.s
                                                source: modelData.iconUrl || ""
                                                asynchronous: true
                                                sourceSize: Qt.size(Math.max(1, Math.ceil(width * Screen.devicePixelRatio)),
                                                                    Math.max(1, Math.ceil(height * Screen.devicePixelRatio)))
                                                cache: false
                                                fillMode: Image.PreserveAspectFit
                                                smooth: true
                                                visible: (modelData.iconUrl || "") !== "" && status === Image.Ready
                                            }

                                            SysIcon {
                                                anchors.centerIn: parent
                                                kind: "bell"
                                                iconColor: root.accentCol
                                                width: 12 * root.s
                                                height: 12 * root.s
                                                visible: (modelData.iconUrl || "") === "" || nHistImg.status !== Image.Ready
                                            }
                                        }

                                        Column {
                                            anchors.left: nHistBadge.right
                                            anchors.right: nHistDelBtn.left
                                            anchors.leftMargin: 8 * root.s
                                            anchors.rightMargin: 6 * root.s
                                            anchors.verticalCenter: parent.verticalCenter
                                            spacing: 1

                                            Row {
                                                width: parent.width
                                                spacing: 5 * root.s
                                                MarqueeText {
                                                    text: modelData.title || ""
                                                    color: Bridge.textColor
                                                    fontPixelSize: 10 * root.s
                                                    fontBold: true
                                                    width: Math.max(20, parent.width - nTimeTxt.implicitWidth - 5 * root.s)
                                                }
                                                Text {
                                                    id: nTimeTxt
                                                    text: modelData.time || ""
                                                    color: "#94a3b8"
                                                    font.pixelSize: 8.5 * root.s
                                                    anchors.verticalCenter: parent.verticalCenter
                                                }
                                            }

                                            MarqueeText {
                                                width: parent.width
                                                text: modelData.body || ""
                                                color: "#cbd5e1"
                                                fontPixelSize: 9 * root.s
                                            }
                                        }

                                        Rectangle {
                                            id: nHistDelBtn
                                            width: 18 * root.s
                                            height: 18 * root.s
                                            radius: 9 * root.s
                                            anchors.right: parent.right
                                            anchors.verticalCenter: parent.verticalCenter
                                            color: nDelMouse.containsMouse ? Qt.rgba(239/255, 68/255, 68/255, 0.30) : Qt.rgba(1, 1, 1, 0.10)

                                            Text {
                                                anchors.centerIn: parent
                                                text: "✕"
                                                color: nDelMouse.containsMouse ? "#f87171" : Bridge.textColor
                                                font.pixelSize: 9 * root.s
                                                font.bold: true
                                            }

                                            MouseArea {
                                                id: nDelMouse
                                                anchors.fill: parent
                                                hoverEnabled: true
                                                onClicked: Bridge.removeNotification(modelData.id)
                                            }
                                        }
                                    }

                                    Row {
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.bottom: parent.bottom
                                        anchors.leftMargin: 9 * root.s
                                        anchors.rightMargin: 8 * root.s
                                        anchors.bottomMargin: 5 * root.s
                                        height: 19 * root.s
                                        spacing: 5 * root.s
                                        visible: nCardRect.itemActions.length > 0

                                        Repeater {
                                            model: nCardRect.itemActions
                                            Rectangle {
                                                property int hcnt: Math.max(1, nCardRect.itemActions.length)
                                                width: (parent.width - (hcnt - 1) * 5 * root.s) / hcnt
                                                height: 19 * root.s
                                                radius: 9.5 * root.s
                                                color: hActMouse.containsMouse
                                                    ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.32)
                                                    : Qt.rgba(1, 1, 1, 0.12)
                                                border.width: 1
                                                border.color: Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.42)

                                                MarqueeText {
                                                    anchors.centerIn: parent
                                                    width: parent.width - 8 * root.s
                                                    text: modelData.label || ""
                                                    color: Bridge.textColor
                                                    fontPixelSize: 8.8 * root.s
                                                    fontBold: true
                                                    horizontalAlignment: Text.AlignHCenter
                                                }

                                                MouseArea {
                                                    id: hActMouse
                                                    anchors.fill: parent
                                                    hoverEnabled: true
                                                    onClicked: Bridge.invokeHistoryNotificationAction(nCardRect.histId, modelData.key)
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Bottom Footer: System Stats (Left) + Center/Right Arrows & Dots (Supports Wheel Page Switching across bottom strip!)
                Item {
                    id: ccFooterBar
                    width: parent.width
                    height: 20 * root.s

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
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 4 * root.s
                        visible: Bridge.hasSystemStats

                        SysIcon {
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
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.right: Bridge.hasSystemStats ? parent.right : undefined
                        anchors.horizontalCenter: Bridge.hasSystemStats ? undefined : parent.horizontalCenter
                        spacing: 7 * root.s

                        Text {
                            text: "‹"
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
                                    Behavior on width { NumberAnimation { duration: 140 } }
                                    MouseArea { anchors.fill: parent; anchors.margins: -5; onClicked: root.ccPage = index }
                                }
                            }
                        }

                        Text {
                            text: "›"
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
        Loader {
            id: wifiMenuLoader
            anchors.fill: parent
            anchors.margins: 12 * root.s
            active: root.mode === "control_center" && root.subMenu === "wifi"
            visible: active
            sourceComponent: Column {
            width: wifiMenuLoader.width
            spacing: 8 * root.s

            Item {
                width: parent.width
                height: 26 * root.s

                Rectangle {
                    id: wifiBackBtn
                    width: 58 * root.s; height: 24 * root.s; radius: 12 * root.s
                    color: Qt.rgba(1, 1, 1, 0.10)
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    Row {
                        anchors.centerIn: parent
                        spacing: 3 * root.s
                        SysIcon { kind: "back"; iconColor: Bridge.textColor; width: 11 * root.s; height: 11 * root.s; anchors.verticalCenter: parent.verticalCenter }
                        Text { text: Bridge.tr.back || "Geri"; color: Bridge.textColor; font.pixelSize: 10 * root.s; font.bold: true; anchors.verticalCenter: parent.verticalCenter }
                    }
                    MouseArea { anchors.fill: parent; onClicked: Bridge.closeSubMenu() }
                }

                Text {
                    anchors.centerIn: parent
                    text: Bridge.wifiScanning ? (Bridge.tr.wifi_scanning || "Wi-Fi Taranıyor...") : (Bridge.tr.wifi_networks || "Wi-Fi Ağları")
                    color: Bridge.textColor
                    font.pixelSize: 11.5 * root.s
                    font.bold: true
                }

                Row {
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 5 * root.s

                    Rectangle {
                        width: 48 * root.s; height: 24 * root.s; radius: 12 * root.s
                        color: Qt.rgba(1, 1, 1, 0.10)
                        Text { anchors.centerIn: parent; text: Bridge.tr.scan || "Tara"; color: root.accentCol; font.pixelSize: 10 * root.s; font.bold: true }
                        MouseArea { anchors.fill: parent; onClicked: Bridge.scanWifi(true) }
                    }

                    Rectangle {
                        width: 48 * root.s; height: 24 * root.s; radius: 12 * root.s
                        color: Bridge.wifiOn ? root.accentCol : Qt.rgba(1, 1, 1, 0.12)
                        Text {
                            anchors.centerIn: parent
                            text: Bridge.wifiOn ? (Bridge.tr.on || "Açık") : (Bridge.tr.off || "Kapalı")
                            color: Bridge.wifiOn ? "#0d0e13" : Bridge.textColor
                            font.pixelSize: 10 * root.s
                            font.bold: true
                        }
                        MouseArea { anchors.fill: parent; onClicked: Bridge.toggleWifi() }
                    }
                }
            }

            Rectangle {
                width: parent.width
                height: 30 * root.s
                radius: 9 * root.s
                color: Qt.rgba(1, 1, 1, 0.10)
                border.width: 1
                border.color: root.accentCol
                visible: Bridge.wifiPasswordSsid !== ""

                Item {
                    anchors.fill: parent
                    anchors.leftMargin: 8 * root.s
                    anchors.rightMargin: 6 * root.s

                    TextInput {
                        id: wifiPassInput
                        anchors.left: parent.left
                        anchors.right: wifiConnBtn.left
                        anchors.rightMargin: 6 * root.s
                        anchors.verticalCenter: parent.verticalCenter
                        color: Bridge.textColor
                        font.pixelSize: 10.5 * root.s
                        echoMode: TextInput.Password
                        clip: true
                        focus: Bridge.wifiPasswordSsid !== ""
                        onAccepted: {
                            Bridge.connectWifiWithPassword(Bridge.wifiPasswordSsid, text);
                            text = "";
                        }

                        Text {
                            text: Bridge.wifiPasswordSsid + " " + (Bridge.tr.wifi_pass_hint || "şifresi...")
                            color: "#94a3b8"
                            font.pixelSize: 10 * root.s
                            visible: !wifiPassInput.text
                        }
                    }

                    Rectangle {
                        id: wifiConnBtn
                        width: 54 * root.s; height: 22 * root.s; radius: 8 * root.s
                        color: root.accentCol
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        Text { anchors.centerIn: parent; text: Bridge.tr.connect || "Bağlan"; color: "#0d0e13"; font.pixelSize: 9.5 * root.s; font.bold: true }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: {
                                Bridge.connectWifiWithPassword(Bridge.wifiPasswordSsid, wifiPassInput.text);
                                wifiPassInput.text = "";
                            }
                        }
                    }
                }
            }

            ListView {
                width: parent.width
                height: (Bridge.wifiPasswordSsid !== "" ? 168 : 172) * root.s
                clip: true
                spacing: 5 * root.s
                model: Bridge.wifiNetworks

                delegate: Rectangle {
                    width: ListView.view.width
                    height: 32 * root.s
                    radius: 9 * root.s
                    color: modelData.connected ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.22) : Qt.rgba(1, 1, 1, 0.07)
                    border.width: modelData.connected ? 1 : 0
                    border.color: root.accentCol

                    Item {
                        anchors.fill: parent
                        anchors.leftMargin: 10 * root.s
                        anchors.rightMargin: 10 * root.s

                        SysIcon {
                            id: wnIcon
                            kind: "wifi"
                            iconColor: modelData.connected ? root.accentCol : Bridge.textColor
                            width: 13 * root.s
                            height: 13 * root.s
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                        }

                        MarqueeText {
                            anchors.left: wnIcon.right
                            anchors.right: wnStatus.left
                            anchors.leftMargin: 8 * root.s
                            anchors.rightMargin: 8 * root.s
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData.ssid
                            color: Bridge.textColor
                            fontPixelSize: 10.5 * root.s
                            fontBold: Boolean(modelData.connected)
                        }

                        Text {
                            id: wnStatus
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData.connected ? ((Bridge.tr.connected || "Bağlı") + " • " + modelData.signal + "%") : (modelData.signal + "% • " + (modelData.saved ? (Bridge.tr.saved || "Kayıtlı") : modelData.security))
                            color: modelData.connected ? "#4ade80" : "#94a3b8"
                            font.pixelSize: 9.5 * root.s
                            font.bold: true
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: {
                            var needsPass = Boolean(modelData.secured && !modelData.saved && !modelData.connected);
                            Bridge.clickWifiNetwork(modelData.ssid, Boolean(modelData.connected), needsPass);
                        }
                    }
                }
            }
            }
        }

        // 8. IN-ISLAND BLUETOOTH MENU (Lazy-loaded)
        Loader {
            id: btMenuLoader
            anchors.fill: parent
            anchors.margins: 12 * root.s
            active: root.mode === "control_center" && root.subMenu === "bluetooth"
            visible: active
            sourceComponent: Column {
            width: btMenuLoader.width
            spacing: 8 * root.s

            Item {
                width: parent.width
                height: 26 * root.s

                Rectangle {
                    width: 58 * root.s; height: 24 * root.s; radius: 12 * root.s
                    color: Qt.rgba(1, 1, 1, 0.10)
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    Row {
                        anchors.centerIn: parent
                        spacing: 3 * root.s
                        SysIcon { kind: "back"; iconColor: Bridge.textColor; width: 11 * root.s; height: 11 * root.s; anchors.verticalCenter: parent.verticalCenter }
                        Text { text: Bridge.tr.back || "Geri"; color: Bridge.textColor; font.pixelSize: 10 * root.s; font.bold: true; anchors.verticalCenter: parent.verticalCenter }
                    }
                    MouseArea { anchors.fill: parent; onClicked: Bridge.closeSubMenu() }
                }

                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.horizontalCenterOffset: -20 * root.s
                    anchors.verticalCenter: parent.verticalCenter
                    text: Bridge.btScanning ? (Bridge.tr.bt_scanning || "Taranıyor...") : (Bridge.tr.bt_title || "Bluetooth")
                    color: Bridge.textColor
                    font.pixelSize: 11.5 * root.s
                    font.bold: true
                }

                Row {
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 4 * root.s

                    // In-Island Bluetooth Settings Gear Button
                    Rectangle {
                        width: 24 * root.s; height: 24 * root.s; radius: 12 * root.s
                        color: root.btSettingsOpen ? root.accentCol : Qt.rgba(1, 1, 1, 0.10)
                        SysIcon {
                            anchors.centerIn: parent
                            kind: "settings"
                            iconColor: root.btSettingsOpen ? "#0d0e13" : Bridge.textColor
                            width: 12 * root.s
                            height: 12 * root.s
                        }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: root.btSettingsOpen = !root.btSettingsOpen
                        }
                    }

                    Rectangle {
                        width: 44 * root.s; height: 24 * root.s; radius: 12 * root.s
                        color: Qt.rgba(1, 1, 1, 0.10)
                        Text { anchors.centerIn: parent; text: Bridge.tr.scan || "Tara"; color: root.accentCol; font.pixelSize: 10 * root.s; font.bold: true }
                        MouseArea { anchors.fill: parent; onClicked: Bridge.scanBluetooth(true) }
                    }

                    Rectangle {
                        width: 46 * root.s; height: 24 * root.s; radius: 12 * root.s
                        color: Bridge.btOn ? root.accentCol : Qt.rgba(1, 1, 1, 0.12)
                        Text {
                            anchors.centerIn: parent
                            text: Bridge.btOn ? (Bridge.tr.on || "Açık") : (Bridge.tr.off || "Kapalı")
                            color: Bridge.btOn ? "#0d0e13" : Bridge.textColor
                            font.pixelSize: 10 * root.s
                            font.bold: true
                        }
                        MouseArea { anchors.fill: parent; onClicked: Bridge.toggleBluetooth() }
                    }
                }
            }

            // Expandable Bluetooth Settings Panel inside the Bluetooth Menu
            Rectangle {
                width: parent.width
                height: 30 * root.s
                radius: 9 * root.s
                color: Qt.rgba(1, 1, 1, 0.10)
                border.width: 1
                border.color: Qt.rgba(1, 1, 1, 0.16)
                visible: root.btSettingsOpen

                Item {
                    anchors.fill: parent
                    anchors.leftMargin: 10 * root.s
                    anchors.rightMargin: 10 * root.s

                    Text {
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        text: Bridge.tr.bt_hide_unnamed || "İsmi görünmeyen cihazları gizle"
                        color: Bridge.textColor
                        font.pixelSize: 10 * root.s
                        font.bold: true
                    }

                    MiniSwitch {
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        checked: Bridge.btHideUnnamed
                        onToggled: Bridge.toggleBtHideUnnamed()
                    }
                }
            }

            ListView {
                width: parent.width
                height: 170 * root.s
                clip: true
                spacing: 5 * root.s
                model: Bridge.btDevices

                delegate: Rectangle {
                    width: ListView.view.width
                    height: 34 * root.s
                    radius: 9 * root.s
                    color: modelData.connected ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.22) : Qt.rgba(1, 1, 1, 0.07)
                    border.width: modelData.connected ? 1 : 0
                    border.color: root.accentCol

                    Item {
                        anchors.fill: parent
                        anchors.leftMargin: 10 * root.s
                        anchors.rightMargin: 10 * root.s

                        SysIcon {
                            id: btdIcon
                            kind: "bluetooth"
                            iconColor: modelData.connected ? root.accentCol : Bridge.textColor
                            width: 13 * root.s
                            height: 13 * root.s
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                        }

                        MarqueeText {
                            anchors.left: btdIcon.right
                            anchors.right: btdStatus.left
                            anchors.leftMargin: 8 * root.s
                            anchors.rightMargin: 8 * root.s
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData.name
                            color: Bridge.textColor
                            fontPixelSize: 10.5 * root.s
                            fontBold: Boolean(modelData.connected)
                        }

                        Text {
                            id: btdStatus
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData.connected
                                ? (((modelData.battery !== undefined && modelData.battery >= 0) ? (modelData.battery + "% • ") : "") + "Bağlı • Kes")
                                : "Bağlan"
                            color: modelData.connected ? "#4ade80" : root.accentCol
                            font.pixelSize: 9.5 * root.s
                            font.bold: true
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: Bridge.toggleBtDevice(modelData.mac, Boolean(modelData.connected))
                    }
                }
            }
            }
        }

        // 9. IN-ISLAND AUDIO INPUT & OUTPUT DEVICES MENU (Lazy-loaded)
        Loader {
            id: audioMenuLoader
            anchors.fill: parent
            anchors.margins: 12 * root.s
            active: root.mode === "control_center" && root.subMenu === "audio"
            visible: active
            sourceComponent: Column {
            width: audioMenuLoader.width
            spacing: 7 * root.s

            // Header Bar
            Item {
                width: parent.width
                height: 24 * root.s

                Rectangle {
                    width: 58 * root.s; height: 24 * root.s; radius: 12 * root.s
                    color: Qt.rgba(1, 1, 1, 0.10)
                    anchors.left: parent.left
                    Text {
                        anchors.centerIn: parent
                        text: "‹ " + (Bridge.tr.back || "Geri")
                        color: Bridge.textColor
                        font.pixelSize: 10 * root.s
                        font.bold: true
                    }
                    MouseArea { anchors.fill: parent; onClicked: Bridge.closeSubMenu() }
                }

                Text {
                    anchors.centerIn: parent
                    text: Bridge.audioScanning ? (Bridge.tr.scanning || "Taranıyor...") : (Bridge.tr.audio_devices_title || "Ses Cihazları")
                    color: Bridge.textColor
                    font.pixelSize: 11.5 * root.s
                    font.bold: true
                }

                Rectangle {
                    width: 48 * root.s; height: 24 * root.s; radius: 12 * root.s
                    color: Qt.rgba(1, 1, 1, 0.10)
                    anchors.right: parent.right
                    Text {
                        anchors.centerIn: parent
                        text: Bridge.tr.scan || "Yenile"
                        color: root.accentCol
                        font.pixelSize: 10 * root.s
                        font.bold: true
                    }
                    MouseArea { anchors.fill: parent; onClicked: Bridge.refreshAudioDevices() }
                }
            }

            // Scrollable Output & Input Devices Lists
            Flickable {
                width: parent.width
                height: 184 * root.s
                contentWidth: width
                contentHeight: audioListsCol.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                Column {
                    id: audioListsCol
                    width: parent.width
                    spacing: 6 * root.s

                    // OUTPUT DEVICES SECTION
                    Text {
                        text: Bridge.tr.audio_outputs || "Çıkış Cihazları (Hoparlör / Kulaklık)"
                        color: Qt.rgba(1, 1, 1, 0.62)
                        font.pixelSize: 9.5 * root.s
                        font.bold: true
                    }

                    Repeater {
                        model: Bridge.audioOutputs
                        delegate: Rectangle {
                            width: audioListsCol.width
                            height: 30 * root.s
                            radius: 8 * root.s
                            color: modelData.active ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.22) : Qt.rgba(1, 1, 1, 0.07)
                            border.width: modelData.active ? 1 : 0
                            border.color: root.accentCol

                            Item {
                                anchors.fill: parent
                                anchors.leftMargin: 9 * root.s
                                anchors.rightMargin: 9 * root.s

                                SysIcon {
                                    id: outDevIcon
                                    kind: modelData.muted ? "mute" : "volume"
                                    iconColor: modelData.active ? root.accentCol : Bridge.textColor
                                    width: 13 * root.s
                                    height: 13 * root.s
                                    anchors.left: parent.left
                                    anchors.verticalCenter: parent.verticalCenter
                                }

                                MarqueeText {
                                    anchors.left: outDevIcon.right
                                    anchors.right: outDevBadge.left
                                    anchors.leftMargin: 7 * root.s
                                    anchors.rightMargin: 6 * root.s
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: modelData.desc
                                    color: Bridge.textColor
                                    fontPixelSize: 10 * root.s
                                    fontBold: Boolean(modelData.active)
                                }

                                Text {
                                    id: outDevBadge
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: modelData.active ? "●" : (modelData.volPct + "%")
                                    color: modelData.active ? "#4ade80" : Qt.rgba(1, 1, 1, 0.55)
                                    font.pixelSize: 9.5 * root.s
                                    font.bold: true
                                }
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: Bridge.setDefaultAudioOutput(modelData.name)
                            }
                        }
                    }

                    Text {
                        visible: Bridge.audioOutputs.length === 0
                        text: Bridge.tr.audio_no_devices || "Ses cihazı bulunamadı"
                        color: Qt.rgba(1, 1, 1, 0.45)
                        font.pixelSize: 9.5 * root.s
                    }

                    // INPUT DEVICES SECTION
                    Text {
                        text: Bridge.tr.audio_inputs || "Giriş Cihazları (Mikrofon)"
                        color: Qt.rgba(1, 1, 1, 0.62)
                        font.pixelSize: 9.5 * root.s
                        font.bold: true
                        topPadding: 3 * root.s
                    }

                    Repeater {
                        model: Bridge.audioInputs
                        delegate: Rectangle {
                            width: audioListsCol.width
                            height: 30 * root.s
                            radius: 8 * root.s
                            color: modelData.active ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.22) : Qt.rgba(1, 1, 1, 0.07)
                            border.width: modelData.active ? 1 : 0
                            border.color: root.accentCol

                            Item {
                                anchors.fill: parent
                                anchors.leftMargin: 9 * root.s
                                anchors.rightMargin: 9 * root.s

                                Rectangle {
                                    id: inDevDot
                                    width: 7 * root.s
                                    height: 7 * root.s
                                    radius: 3.5 * root.s
                                    color: modelData.active ? "#4ade80" : Qt.rgba(1, 1, 1, 0.35)
                                    anchors.left: parent.left
                                    anchors.verticalCenter: parent.verticalCenter
                                }

                                MarqueeText {
                                    anchors.left: inDevDot.right
                                    anchors.right: inDevBadge.left
                                    anchors.leftMargin: 7 * root.s
                                    anchors.rightMargin: 6 * root.s
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: modelData.desc
                                    color: Bridge.textColor
                                    fontPixelSize: 10 * root.s
                                    fontBold: Boolean(modelData.active)
                                }

                                Text {
                                    id: inDevBadge
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: modelData.active ? "●" : (modelData.volPct + "%")
                                    color: modelData.active ? "#4ade80" : Qt.rgba(1, 1, 1, 0.55)
                                    font.pixelSize: 9.5 * root.s
                                    font.bold: true
                                }
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: Bridge.setDefaultAudioInput(modelData.name)
                            }
                        }
                    }

                    Text {
                        visible: Bridge.audioInputs.length === 0
                        text: Bridge.tr.audio_no_devices || "Ses cihazı bulunamadı"
                        color: Qt.rgba(1, 1, 1, 0.45)
                        font.pixelSize: 9.5 * root.s
                    }
                }
            }

            // Bottom Microphone Gain & Mute Bar
            Rectangle {
                width: parent.width
                height: 28 * root.s
                radius: 9 * root.s
                color: Qt.rgba(1, 1, 1, 0.08)

                Row {
                    anchors.fill: parent
                    anchors.leftMargin: 9 * root.s
                    anchors.rightMargin: 9 * root.s
                    spacing: 7 * root.s

                    Rectangle {
                        width: 48 * root.s
                        height: 20 * root.s
                        radius: 6 * root.s
                        anchors.verticalCenter: parent.verticalCenter
                        color: Bridge.micMuted ? Qt.rgba(0.96, 0.25, 0.37, 0.28) : Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.20)

                        Text {
                            anchors.centerIn: parent
                            text: Bridge.micMuted ? (Bridge.tr.silent || "Sessiz") : (Bridge.tr.audio_mic || "Mik.")
                            color: Bridge.micMuted ? "#f43f5e" : root.accentCol
                            font.pixelSize: 9 * root.s
                            font.bold: true
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Bridge.toggleMicMute()
                        }
                    }

                    Item {
                        width: parent.width - 96 * root.s
                        height: parent.height
                        anchors.verticalCenter: parent.verticalCenter

                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width
                            height: 5 * root.s
                            radius: 2.5 * root.s
                            color: Qt.rgba(1, 1, 1, 0.16)

                            Rectangle {
                                width: parent.width * (Bridge.micMuted ? 0 : (Bridge.micPct / 100.0))
                                height: parent.height
                                radius: parent.radius
                                color: Bridge.micMuted ? "#f43f5e" : root.accentCol
                            }
                        }

                        MouseArea {
                            anchors.fill: parent
                            onPressed: function(mouse) {
                                Bridge.setMicVolume(Math.round((mouse.x / width) * 100));
                            }
                            onPositionChanged: function(mouse) {
                                if (pressed) {
                                    Bridge.setMicVolume(Math.round((mouse.x / width) * 100));
                                }
                            }
                        }
                    }

                    Text {
                        text: Bridge.micMuted ? "0%" : (Bridge.micPct + "%")
                        color: Bridge.textColor
                        font.pixelSize: 9.5 * root.s
                        font.bold: true
                        width: 30 * root.s
                        horizontalAlignment: Text.AlignRight
                        anchors.verticalCenter: parent.verticalCenter
                    }
                }
            }
            }
        }

        // 10. IN-ISLAND DISPLAY, BRIGHTNESS, NIGHT LIGHT & THEME MENU (Lazy-loaded)
        Loader {
            id: displayMenuLoader
            anchors.fill: parent
            anchors.margins: 12 * root.s
            active: root.mode === "control_center" && root.subMenu === "display"
            visible: active
            sourceComponent: Column {
                id: dispMenuCol
                width: displayMenuLoader.width
                spacing: 7 * root.s

                readonly property int safeIdx: Math.max(0, Math.min(root.selectedDisplayIdx, Math.max(0, Bridge.displayOutputs.length - 1)))
                readonly property var curOut: Bridge.displayOutputs.length > 0 ? Bridge.displayOutputs[safeIdx] : null

                readonly property var resEntries: (curOut && curOut.resolutions) ? curOut.resolutions : []

                readonly property var hzModesForCurrentRes: {
                    if (!curOut || !curOut.resolutions) return [];
                    var targetRes = String(curOut.curRes || "");
                    for (var i = 0; i < curOut.resolutions.length; i++) {
                        if (String(curOut.resolutions[i].res || "") === targetRes) {
                            return curOut.resolutions[i].rates || [];
                        }
                    }
                    return curOut.resolutions.length > 0 ? (curOut.resolutions[0].rates || []) : [];
                }

                readonly property var curRateObj: {
                    var rates = hzModesForCurrentRes;
                    if (!curOut || rates.length === 0) return null;
                    var curLbl = String(curOut.curHz || "");
                    for (var i = 0; i < rates.length; i++) {
                        if (String(rates[i].label || "") === curLbl) return rates[i];
                    }
                    return rates[0];
                }

                function applyRes(resEntry) {
                    if (!curOut || !resEntry || !resEntry.rates || resEntry.rates.length === 0) return;
                    var best = resEntry.rates[0];
                    var curLbl = String(curOut.curHz || "");
                    for (var i = 0; i < resEntry.rates.length; i++) {
                        if (String(resEntry.rates[i].label || "") === curLbl) {
                            best = resEntry.rates[i];
                            break;
                        }
                    }
                    Bridge.applyDisplayConfig(
                        String(curOut.backend || ""),
                        String(curOut.name || ""),
                        String(resEntry.res || ""),
                        Number(best.hz || 60),
                        String(best.modeId || ""),
                        String(curOut.curRot || "normal")
                    );
                }

                function applyHzMode(rate) {
                    if (!curOut || !rate) return;
                    Bridge.applyDisplayConfig(
                        String(curOut.backend || ""),
                        String(curOut.name || ""),
                        String(curOut.curRes || ""),
                        Number(rate.hz || 60),
                        String(rate.modeId || ""),
                        String(curOut.curRot || "normal")
                    );
                }

                function applyRot(rotStr) {
                    if (!curOut) return;
                    var r = curRateObj;
                    Bridge.applyDisplayConfig(
                        String(curOut.backend || ""),
                        String(curOut.name || ""),
                        String(curOut.curRes || ""),
                        r ? Number(r.hz || 60) : 60.0,
                        r ? String(r.modeId || "") : "",
                        rotStr
                    );
                }

                // Header Bar
                Item {
                    width: parent.width
                    height: 24 * root.s

                    Rectangle {
                        width: 58 * root.s; height: 24 * root.s; radius: 12 * root.s
                        color: Qt.rgba(1, 1, 1, 0.10)
                        anchors.left: parent.left
                        Text {
                            anchors.centerIn: parent
                            text: "‹ " + (Bridge.tr.back || "Geri")
                            color: Bridge.textColor
                            font.pixelSize: 10 * root.s
                            font.bold: true
                        }
                        MouseArea { anchors.fill: parent; onClicked: Bridge.closeSubMenu() }
                    }

                    Text {
                        anchors.centerIn: parent
                        text: Bridge.displayScanning
                            ? (Bridge.tr.scanning || "Taranıyor...")
                            : (Bridge.tr.display_menu_title || "Ekran & Parlaklık")
                        color: Bridge.textColor
                        font.pixelSize: 11.5 * root.s
                        font.bold: true
                    }

                    Rectangle {
                        width: 50 * root.s; height: 24 * root.s; radius: 12 * root.s
                        color: Qt.rgba(1, 1, 1, 0.10)
                        anchors.right: parent.right
                        Text {
                            anchors.centerIn: parent
                            text: Bridge.tr.scan || "Tara"
                            color: root.accentCol
                            font.pixelSize: 10 * root.s
                            font.bold: true
                        }
                        MouseArea { anchors.fill: parent; onClicked: Bridge.refreshDisplays() }
                    }
                }

                // NVIDIA-Style 10-Second Display Change Confirmation & Auto-Revert Banner
                Rectangle {
                    width: parent.width
                    height: 48 * root.s
                    radius: 10 * root.s
                    visible: Bridge.displayConfirmSec > 0
                    color: Qt.rgba(245/255, 158/255, 11/255, 0.16)
                    border.width: 1
                    border.color: "#f59e0b"
                    clip: true

                    Rectangle {
                        anchors.left: parent.left
                        anchors.bottom: parent.bottom
                        height: 3 * root.s
                        width: parent.width * Math.max(0.0, Math.min(1.0, Bridge.displayConfirmSec / 10.0))
                        color: "#f59e0b"
                        Behavior on width { NumberAnimation { duration: 950; easing.type: Easing.Linear } }
                    }

                    Item {
                        anchors.fill: parent
                        anchors.leftMargin: 10 * root.s
                        anchors.rightMargin: 8 * root.s
                        anchors.bottomMargin: 3 * root.s

                        MarqueeText {
                            anchors.left: parent.left
                            anchors.right: dispConfirmBtns.left
                            anchors.rightMargin: 6 * root.s
                            anchors.verticalCenter: parent.verticalCenter
                            text: (Bridge.tr.display_confirm_q || "Değişiklikler kaydedilsin mi?") + " (" + Bridge.displayConfirmSec + " sn)"
                            color: Bridge.textColor
                            fontPixelSize: 9.8 * root.s
                            fontBold: true
                        }

                        Row {
                            id: dispConfirmBtns
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 5 * root.s

                            Rectangle {
                                width: revDispTxt.implicitWidth + 14 * root.s
                                height: 24 * root.s
                                radius: 8 * root.s
                                color: Qt.rgba(239/255, 68/255, 68/255, 0.25)
                                border.width: 1
                                border.color: "#ef4444"

                                Text {
                                    id: revDispTxt
                                    anchors.centerIn: parent
                                    text: Bridge.tr.display_revert || "Geri Al"
                                    color: "#fca5a5"
                                    font.pixelSize: 9.2 * root.s
                                    font.bold: true
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: Bridge.revertDisplayChange()
                                }
                            }

                            Rectangle {
                                width: keepDispTxt.implicitWidth + 14 * root.s
                                height: 24 * root.s
                                radius: 8 * root.s
                                color: "#10b981"

                                Text {
                                    id: keepDispTxt
                                    anchors.centerIn: parent
                                    text: Bridge.tr.display_keep || "Kaydet"
                                    color: "#0d0e13"
                                    font.pixelSize: 9.2 * root.s
                                    font.bold: true
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: Bridge.confirmDisplayChange()
                                }
                            }
                        }
                    }
                }

                // Top 2-Column Row: Dark/Light Theme + Night Light (Moved here per User Item #3!)
                Row {
                    width: parent.width
                    height: 32 * root.s
                    spacing: 6 * root.s

                    Rectangle {
                        width: (parent.width - 6 * root.s) / 2
                        height: 32 * root.s
                        radius: 10 * root.s
                        color: Bridge.darkTheme
                            ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.22)
                            : Qt.rgba(251/255, 191/255, 36/255, 0.22)
                        border.width: 1
                        border.color: Bridge.darkTheme ? root.accentCol : "#fbbf24"

                        Row {
                            anchors.centerIn: parent
                            spacing: 6 * root.s
                            SysIcon {
                                kind: Bridge.darkTheme ? "moon" : "brightness"
                                iconColor: Bridge.darkTheme ? root.accentCol : "#fbbf24"
                                width: 13.5 * root.s
                                height: 13.5 * root.s
                                anchors.verticalCenter: parent.verticalCenter
                            }
                            Text {
                                text: Bridge.darkTheme ? (Bridge.tr.dark || "Koyu") : (Bridge.tr.light || "Açık")
                                color: Bridge.textColor
                                font.pixelSize: 10 * root.s
                                font.bold: true
                                anchors.verticalCenter: parent.verticalCenter
                            }
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Bridge.toggleDarkTheme()
                        }
                    }

                    Rectangle {
                        width: (parent.width - 6 * root.s) / 2
                        height: 32 * root.s
                        radius: 10 * root.s
                        color: Bridge.nightLightOn ? "#f59e0b" : Qt.rgba(1, 1, 1, 0.08)
                        Behavior on color { ColorAnimation { duration: 150 } }

                        Row {
                            anchors.centerIn: parent
                            spacing: 6 * root.s
                            SysIcon {
                                kind: "nightlight"
                                iconColor: Bridge.nightLightOn ? "#0d0e13" : "#fbbf24"
                                width: 13.5 * root.s
                                height: 13.5 * root.s
                                anchors.verticalCenter: parent.verticalCenter
                            }
                            Text {
                                text: Bridge.tr.night_light || "Gece Işığı"
                                color: Bridge.nightLightOn ? "#0d0e13" : Bridge.textColor
                                font.pixelSize: 10 * root.s
                                font.bold: true
                                anchors.verticalCenter: parent.verticalCenter
                            }
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Bridge.toggleNightLight()
                        }
                    }
                }

                // Brightness Slider inside Display Menu
                Rectangle {
                    width: parent.width
                    height: 28 * root.s
                    radius: 9 * root.s
                    color: Qt.rgba(1, 1, 1, 0.08)

                    Row {
                        anchors.fill: parent
                        anchors.leftMargin: 10 * root.s
                        anchors.rightMargin: 10 * root.s
                        spacing: 8 * root.s

                        SysIcon {
                            kind: "brightness"
                            iconColor: "#fbbf24"
                            width: 13.5 * root.s
                            height: 13.5 * root.s
                            anchors.verticalCenter: parent.verticalCenter
                        }

                        Item {
                            width: parent.width - 68 * root.s
                            height: parent.height
                            anchors.verticalCenter: parent.verticalCenter

                            Rectangle {
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width
                                height: 5.5 * root.s
                                radius: 2.75 * root.s
                                color: Qt.rgba(1, 1, 1, 0.16)

                                Rectangle {
                                    width: parent.width * (Bridge.briPct / 100.0)
                                    height: parent.height
                                    radius: parent.radius
                                    color: "#fbbf24"
                                }
                            }

                            MouseArea {
                                anchors.fill: parent
                                onPressed: function(mouse) {
                                    Bridge.setSystemBrightness(Math.round((mouse.x / width) * 100));
                                }
                                onPositionChanged: function(mouse) {
                                    if (pressed) {
                                        Bridge.setSystemBrightness(Math.round((mouse.x / width) * 100));
                                    }
                                }
                            }
                        }

                        Text {
                            text: Bridge.briPct + "%"
                            color: Bridge.textColor
                            font.pixelSize: 10 * root.s
                            font.bold: true
                            width: 32 * root.s
                            horizontalAlignment: Text.AlignRight
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }
                }

                // Scrollable Resolution, Refresh Rate & Orientation Controls
                Flickable {
                    id: dispFlick
                    width: parent.width
                    height: 186 * root.s
                    contentWidth: width
                    contentHeight: dispCfgCol.implicitHeight
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds

                    WheelHandler {
                        target: null
                        acceptedDevices: PointerDevice.AllDevices
                        orientation: Qt.Vertical
                        onWheel: function(event) {
                            var dy = event.pixelDelta && event.pixelDelta.y !== 0 ? -event.pixelDelta.y : -(event.angleDelta.y * 0.45);
                            var maxY = Math.max(0, dispFlick.contentHeight - dispFlick.height);
                            dispFlick.contentY = Math.max(0, Math.min(maxY, dispFlick.contentY + dy));
                            event.accepted = true;
                        }
                    }

                    Column {
                        id: dispCfgCol
                        width: parent.width
                        spacing: 6 * root.s

                        // Monitor Selector (shown when multi-monitor)
                        Row {
                            width: parent.width
                            spacing: 5 * root.s
                            visible: Bridge.displayOutputs.length > 1

                            Repeater {
                                model: Bridge.displayOutputs
                                Rectangle {
                                    readonly property bool sel: index === dispMenuCol.safeIdx
                                    width: monTxt.implicitWidth + 14 * root.s
                                    height: 22 * root.s
                                    radius: 8 * root.s
                                    color: sel ? root.accentCol : Qt.rgba(1, 1, 1, 0.09)
                                    Text {
                                        id: monTxt
                                        anchors.centerIn: parent
                                        text: modelData.name || ("Ekran " + (index + 1))
                                        color: sel ? "#0d0e13" : Bridge.textColor
                                        font.pixelSize: 9.2 * root.s
                                        font.bold: true
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: root.selectedDisplayIdx = index
                                    }
                                }
                            }
                        }

                        // 1. Resolution (Screen Size)
                        Text {
                            visible: dispMenuCol.curOut !== null
                            text: (Bridge.tr.display_res || "Çözünürlük (Boyut)") + (dispMenuCol.curOut ? (" • " + dispMenuCol.curOut.name) : "")
                            color: Qt.rgba(1, 1, 1, 0.65)
                            font.pixelSize: 9.2 * root.s
                            font.bold: true
                        }

                        Flow {
                            width: parent.width
                            spacing: 5 * root.s
                            visible: dispMenuCol.curOut !== null

                            Repeater {
                                model: dispMenuCol.resEntries
                                Rectangle {
                                    readonly property bool sel: dispMenuCol.curOut && String(dispMenuCol.curOut.curRes) === String(modelData.res)
                                    width: resPillTxt.implicitWidth + 14 * root.s
                                    height: 23 * root.s
                                    radius: 8 * root.s
                                    color: sel ? root.accentCol : Qt.rgba(1, 1, 1, 0.08)
                                    border.width: sel ? 0 : 1
                                    border.color: Qt.rgba(1, 1, 1, 0.12)

                                    Text {
                                        id: resPillTxt
                                        anchors.centerIn: parent
                                        text: String(modelData.res)
                                        color: sel ? "#0d0e13" : Bridge.textColor
                                        font.pixelSize: 9.2 * root.s
                                        font.bold: true
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: dispMenuCol.applyRes(modelData)
                                    }
                                }
                            }
                        }

                        // 2. Refresh Rate (Hz)
                        Text {
                            visible: dispMenuCol.hzModesForCurrentRes.length > 0
                            text: Bridge.tr.display_hz || "Tazeleme Oranı"
                            color: Qt.rgba(1, 1, 1, 0.65)
                            font.pixelSize: 9.2 * root.s
                            font.bold: true
                            topPadding: 2 * root.s
                        }

                        Flow {
                            width: parent.width
                            spacing: 5 * root.s
                            visible: dispMenuCol.hzModesForCurrentRes.length > 0

                            Repeater {
                                model: dispMenuCol.hzModesForCurrentRes
                                Rectangle {
                                    readonly property bool sel: dispMenuCol.curOut && String(dispMenuCol.curOut.curHz) === String(modelData.label)
                                    width: hzPillTxt.implicitWidth + 16 * root.s
                                    height: 23 * root.s
                                    radius: 8 * root.s
                                    color: sel ? root.accentCol : Qt.rgba(1, 1, 1, 0.08)
                                    border.width: sel ? 0 : 1
                                    border.color: Qt.rgba(1, 1, 1, 0.12)

                                    Text {
                                        id: hzPillTxt
                                        anchors.centerIn: parent
                                        text: String(modelData.label)
                                        color: sel ? "#0d0e13" : Bridge.textColor
                                        font.pixelSize: 9.2 * root.s
                                        font.bold: true
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: dispMenuCol.applyHzMode(modelData)
                                    }
                                }
                            }
                        }

                        // 3. Screen Orientation (Rotation)
                        Text {
                            visible: dispMenuCol.curOut !== null
                            text: Bridge.tr.display_rot || "Ekran Yönü"
                            color: Qt.rgba(1, 1, 1, 0.65)
                            font.pixelSize: 9.2 * root.s
                            font.bold: true
                            topPadding: 2 * root.s
                        }

                        Row {
                            width: parent.width
                            spacing: 5 * root.s
                            visible: dispMenuCol.curOut !== null

                            Repeater {
                                model: [
                                    { k: "normal", lbl: Bridge.tr.rot_normal || "Normal" },
                                    { k: "left", lbl: Bridge.tr.rot_left || "90° Sol" },
                                    { k: "right", lbl: Bridge.tr.rot_right || "90° Sağ" },
                                    { k: "inverted", lbl: Bridge.tr.rot_inverted || "180° Ters" }
                                ]
                                Rectangle {
                                    readonly property bool sel: dispMenuCol.curOut && String(dispMenuCol.curOut.curRot || "normal") === modelData.k
                                    width: (parent.width - 15 * root.s) / 4
                                    height: 24 * root.s
                                    radius: 8 * root.s
                                    color: sel ? root.accentCol : Qt.rgba(1, 1, 1, 0.08)
                                    border.width: sel ? 0 : 1
                                    border.color: Qt.rgba(1, 1, 1, 0.12)

                                    Text {
                                        anchors.centerIn: parent
                                        text: modelData.lbl
                                        color: sel ? "#0d0e13" : Bridge.textColor
                                        font.pixelSize: 8.8 * root.s
                                        font.bold: true
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: dispMenuCol.applyRot(modelData.k)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // FLOATING SECONDARY OSD PILL (Shown below pill when Notification or Expanded Media Player is active -> zero overlap!)
    Loader {
        id: floatingOsdPill
        z: 30
        anchors.horizontalCenter: pill.horizontalCenter
        y: pill.y + pill.height + (root.expBackCount > 0 ? root.expBackCount * 12 * root.s + 6 : 0) + (root.showFloatingOsd ? 6 * root.s : 0)
        width: 188 * root.s
        height: 30 * root.s
        opacity: root.showFloatingOsd ? 1.0 : 0.0
        visible: opacity > 0.01
        Behavior on opacity {
            enabled: !Bridge.reduceMotion
            NumberAnimation { duration: 150; easing.type: Easing.OutCubic }
        }
        Behavior on y {
            enabled: !Bridge.reduceMotion
            NumberAnimation { duration: 150; easing.type: Easing.OutCubic }
        }
        asynchronous: false
        active: root.showFloatingOsd || opacity > 0.01
        sourceComponent: Rectangle {
            radius: height / 2
            color: Qt.rgba(Bridge.bgColor.r, Bridge.bgColor.g, Bridge.bgColor.b, Bridge.bgOpacity)
            border.width: 1
            border.color: Qt.rgba(1, 1, 1, 0.15)


            Row {
                anchors.fill: parent
                anchors.leftMargin: 12 * root.s
                anchors.rightMargin: 12 * root.s
                spacing: 8 * root.s

                SysIcon {
                    kind: Bridge.sliderIcon
                    iconColor: Bridge.sliderIcon === "mute" ? "#f43f5e" : root.accentCol
                    width: 14 * root.s
                    height: 14 * root.s
                    anchors.verticalCenter: parent.verticalCenter
                }

                Rectangle {
                    width: parent.width - 66 * root.s
                    height: 5 * root.s
                    radius: 2.5 * root.s
                    color: Qt.rgba(1, 1, 1, 0.18)
                    anchors.verticalCenter: parent.verticalCenter

                    Rectangle {
                        width: parent.width * Math.max(0, Math.min(1, Bridge.sliderPct / 100.0))
                        height: parent.height
                        radius: parent.radius
                        color: Bridge.sliderIcon === "mute" ? "#f43f5e" : root.accentCol
                        Behavior on width {
                            enabled: !Bridge.reduceMotion
                            NumberAnimation { duration: 90; easing.type: Easing.OutCubic }
                        }
                    }
                }

                Text {
                    text: Bridge.sliderText
                    color: Bridge.textColor
                    font.pixelSize: 10.5 * root.s
                    font.bold: true
                    width: 34 * root.s
                    horizontalAlignment: Text.AlignRight
                    anchors.verticalCenter: parent.verticalCenter
                }
            }
        }
    }

    // NOTIFICATION LIGHT — EDGE EFFECTS OVERLAY (Lazy-loaded only while glowing -> 0 Canvas objects in idle!)
    Loader {
        z: 25
        active: root.edgeGlowActive
        sourceComponent: Item {
        id: dndEdgeGlowOverlay
        enabled: false
        property string fx: root.effectiveGlowFx
        property bool isEdgeFx: true
        visible: true
        property real thick: Math.max(1, Math.min(10, Bridge.dndGlowThickness || 3))
        property real padPx: (10 + thick * 1.4) * root.s
        x: pill.x - padPx
        y: pill.y - padPx
        width: pill.width + padPx * 2
        height: pill.height + padPx * 2
        property color c1: Bridge.dndGlowColor1
        property color c2: Bridge.dndGlowColor2

        // Effect 1: BREATHE (EDGE) — Smooth breathing luminous dual-halo around the pill perimeter
        Rectangle {
            visible: dndEdgeGlowOverlay.fx === "breathe_edge"
            anchors.centerIn: parent
            property real breath: 0.5 - 0.5 * Math.cos(root.dndGlowProg * Math.PI * 2)
            width: pill.width + dndEdgeGlowOverlay.thick * (1.0 + 0.8 * breath) * root.s
            height: pill.height + dndEdgeGlowOverlay.thick * (1.0 + 0.8 * breath) * root.s
            radius: pill.radius + dndEdgeGlowOverlay.thick * (0.5 + 0.4 * breath) * root.s
            color: "transparent"
            border.width: dndEdgeGlowOverlay.thick * (0.55 + 0.55 * breath) * root.s
            border.color: Qt.rgba(dndEdgeGlowOverlay.c1.r, dndEdgeGlowOverlay.c1.g, dndEdgeGlowOverlay.c1.b, (0.45 + 0.50 * breath) * root.dndGlowAlpha)
        }
        Rectangle {
            visible: dndEdgeGlowOverlay.fx === "breathe_edge"
            anchors.centerIn: parent
            property real breath: 0.5 - 0.5 * Math.cos(root.dndGlowProg * Math.PI * 2)
            width: pill.width + (dndEdgeGlowOverlay.thick * (2.2 + 1.0 * breath) + 3) * root.s
            height: pill.height + (dndEdgeGlowOverlay.thick * (2.2 + 1.0 * breath) + 3) * root.s
            radius: pill.radius + (dndEdgeGlowOverlay.thick * (1.1 + 0.5 * breath) + 1.5) * root.s
            color: "transparent"
            border.width: dndEdgeGlowOverlay.thick * (0.45 + 0.45 * breath) * root.s
            border.color: Qt.rgba(dndEdgeGlowOverlay.c2.r, dndEdgeGlowOverlay.c2.g, dndEdgeGlowOverlay.c2.b, (0.20 + 0.30 * breath) * root.dndGlowAlpha)
        }

        // Effect 2: ORBIT — Glowing colored comet racing around the rounded island border
        Canvas {
            id: dndOrbitCanvas
            width: visible ? parent.width : 0
            height: visible ? parent.height : 0
            visible: dndEdgeGlowOverlay.visible && dndEdgeGlowOverlay.fx === "orbit"
            property real prog: root.dndGlowProg
            property real alp: root.dndGlowAlpha
            onProgChanged: if (visible) requestPaint()
            onAlpChanged: if (visible) requestPaint()
            onPaint: {
                var ctx = getContext("2d");
                ctx.clearRect(0, 0, width, height);
                if (alp <= 0.01) return;
                var pad = dndEdgeGlowOverlay.padPx - 1.0 * root.s;
                var th = dndEdgeGlowOverlay.thick * root.s;
                var w = Math.max(8, width - pad * 2);
                var h = Math.max(8, height - pad * 2);
                var r = Math.min(pill.radius + 1 * root.s, h / 2);
                var perim = 2 * (w - 2 * r) + 2 * (h - 2 * r) + 2 * Math.PI * r;
                ctx.save();
                ctx.beginPath();
                ctx.moveTo(pad + r, pad);
                ctx.lineTo(pad + w - r, pad);
                ctx.arcTo(pad + w, pad, pad + w, pad + r, r);
                ctx.lineTo(pad + w, pad + h - r);
                ctx.arcTo(pad + w, pad + h, pad + w - r, pad + h, r);
                ctx.lineTo(pad + r, pad + h);
                ctx.arcTo(pad, pad + h, pad, pad + h - r, r);
                ctx.lineTo(pad, pad + r);
                ctx.arcTo(pad, pad, pad + r, pad, r);
                ctx.closePath();

                var c1 = dndEdgeGlowOverlay.c1;
                var c2 = dndEdgeGlowOverlay.c2;
                ctx.strokeStyle = Qt.rgba(c1.r, c1.g, c1.b, 0.22 * alp);
                ctx.lineWidth = Math.max(1.0, th * 0.65);
                ctx.stroke();

                var arcLen = Math.max(24 * root.s, perim * 0.28);
                ctx.setLineDash([arcLen, perim]);
                ctx.lineDashOffset = -prog * perim * 2.0;
                ctx.strokeStyle = Qt.rgba(c1.r, c1.g, c1.b, 0.96 * alp);
                ctx.lineWidth = th;
                ctx.lineCap = "round";
                ctx.stroke();

                ctx.lineDashOffset = -(prog * perim * 2.0 + perim * 0.5);
                ctx.strokeStyle = Qt.rgba(c2.r, c2.g, c2.b, 0.78 * alp);
                ctx.lineWidth = Math.max(1.0, th * 0.82);
                ctx.stroke();
                ctx.restore();
            }
        }

        // Effect 3: SHIMMER (EDGE) — Dual-color gradient flow sweeping across the pill border
        Canvas {
            id: dndShimmerCanvas
            width: visible ? parent.width : 0
            height: visible ? parent.height : 0
            visible: dndEdgeGlowOverlay.visible && dndEdgeGlowOverlay.fx === "shimmer_edge"
            property real prog: root.dndGlowProg
            property real alp: root.dndGlowAlpha
            onProgChanged: if (visible) requestPaint()
            onAlpChanged: if (visible) requestPaint()
            onPaint: {
                var ctx = getContext("2d");
                ctx.clearRect(0, 0, width, height);
                if (alp <= 0.01) return;
                var pad = dndEdgeGlowOverlay.padPx - 1.0 * root.s;
                var th = dndEdgeGlowOverlay.thick * root.s;
                var w = Math.max(8, width - pad * 2);
                var h = Math.max(8, height - pad * 2);
                var r = Math.min(pill.radius + 1 * root.s, h / 2);
                var c1 = dndEdgeGlowOverlay.c1;
                var c2 = dndEdgeGlowOverlay.c2;
                var shift = (prog * 2.4 - 0.7) * w;
                var grad = ctx.createLinearGradient(pad + shift - w * 0.5, pad, pad + shift + w * 0.5, pad + h);
                grad.addColorStop(0.0, Qt.rgba(c1.r, c1.g, c1.b, 0.25 * alp));
                grad.addColorStop(0.35, Qt.rgba(c1.r, c1.g, c1.b, 0.96 * alp));
                grad.addColorStop(0.55, Qt.rgba(1.0, 1.0, 1.0, 0.85 * alp));
                grad.addColorStop(0.75, Qt.rgba(c2.r, c2.g, c2.b, 0.96 * alp));
                grad.addColorStop(1.0, Qt.rgba(c2.r, c2.g, c2.b, 0.25 * alp));
                ctx.save();
                ctx.beginPath();
                ctx.moveTo(pad + r, pad);
                ctx.lineTo(pad + w - r, pad);
                ctx.arcTo(pad + w, pad, pad + w, pad + r, r);
                ctx.lineTo(pad + w, pad + h - r);
                ctx.arcTo(pad + w, pad + h, pad + w - r, pad + h, r);
                ctx.lineTo(pad + r, pad + h);
                ctx.arcTo(pad, pad + h, pad, pad + h - r, r);
                ctx.lineTo(pad, pad + r);
                ctx.arcTo(pad, pad, pad + r, pad, r);
                ctx.closePath();
                ctx.strokeStyle = grad;
                ctx.lineWidth = th;
                ctx.stroke();
                ctx.restore();
            }
        }
        }
    }
}
