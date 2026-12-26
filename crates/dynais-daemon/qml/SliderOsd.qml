import QtQuick
import QtQuick.Window

Item {
    id: mainOsdSlider
    required property var hostWindow
    readonly property var root: hostWindow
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
        if (visible && isCharging && root.glowAllowed) {
            chargeFillAnim.from = Math.max(0.0, targetFrac - 0.42);
            chargeFillAnim.to = targetFrac;
            chargeFillAnim.start();
        } else {
            chargeSweepFrac = targetFrac;
        }
    }

    Component.onCompleted: {
        startChargeEntrance()
        Qt.callLater(markSettled)
    }
    function markSettled() { settled = true }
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
        running: mainOsdSlider.visible && mainOsdSlider.isCharging && root.glowAllowed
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
        property real rad: Math.max(1, root.islandPill.radius - 1)
        property real wave: mainOsdSlider.chargeWaveProg
        property bool charging: mainOsdSlider.isCharging
        readonly property bool glassMode: !!root.look.glass
        onFracChanged: if (visible) requestPaint()
        onColChanged: if (visible) requestPaint()
        onRadChanged: if (visible) requestPaint()
        onWaveChanged: if (visible && charging) requestPaint()
        onChargingChanged: if (visible) requestPaint()
        onGlassModeChanged: if (visible) requestPaint()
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

            ctx.globalAlpha = glassMode ? 0.80 : 1.0;
            var grad = ctx.createLinearGradient(0, 0, width, 0);
            grad.addColorStop(0.0, Qt.darker(col, 1.14));
            grad.addColorStop(1.0, col);
            ctx.fillStyle = grad;
            ctx.fillRect(0, 0, fillW, height);

            if (glassMode) {
                ctx.globalAlpha = 1.0;
                var sheen = ctx.createLinearGradient(0, 0, 0, height);
                sheen.addColorStop(0.0, "rgba(255, 255, 255, 0.34)");
                sheen.addColorStop(0.42, "rgba(255, 255, 255, 0.04)");
                sheen.addColorStop(0.65, "rgba(0, 0, 0, 0.0)");
                sheen.addColorStop(1.0, "rgba(140, 210, 255, 0.16)");
                ctx.fillStyle = sheen;
                ctx.fillRect(0, 0, fillW, height);
            }
            ctx.globalAlpha = 1.0;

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
                ? (Bridge.sliderIcon === "mute" ? "#ffffff" : (mainOsdSlider.animFrac > 0.14 ? root.look.inkOn(mainOsdSlider.barCol) : mainOsdSlider.barCol))
                : mainOsdSlider.barCol
            Behavior on iconColor { enabled: !Bridge.reduceMotion; ColorAnimation { duration: 90 } }
            width: 15 * root.s
            height: 15 * root.s
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            scale: 1.0
            SequentialAnimation on scale {
                running: mainOsdSlider.visible && mainOsdSlider.isCharging && root.glowAllowed
                loops: Animation.Infinite
                NumberAnimation { to: 1.18; duration: 480; easing.type: Easing.InOutSine }
                NumberAnimation { to: 1.0; duration: 480; easing.type: Easing.InOutSine }
            }
        }

        Text {
            textFormat: Text.PlainText
            id: sldText
            text: Bridge.sliderIcon === "mute" ? Bridge.sliderText : root.percent(Bridge.sliderPct)
            color: mainOsdSlider.isFill
                ? (Bridge.sliderIcon === "mute" ? "#ffffff" : (mainOsdSlider.animFrac > 0.78 ? root.look.inkOn(mainOsdSlider.barCol) : Bridge.textColor))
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
            radius: root.look.win10 ? 0 : height / 2
            color: root.look.glass ? root.look.glassTrack : Qt.rgba(1, 1, 1, 0.15)
            border.width: root.look.glass ? Math.max(0.75, 0.75 * root.s) : 0
            border.color: root.look.glassRim
            clip: true

            Rectangle {
                id: sldClassicFill
                anchors.left: parent.left
                width: parent.width * mainOsdSlider.animFrac
                height: parent.height
                radius: parent.radius
                color: root.look.glassTint(mainOsdSlider.barCol, 0.86)
                clip: true

                Rectangle {
                    anchors.fill: parent
                    visible: root.look.glass
                    radius: parent.radius
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, 0.40) }
                        GradientStop { position: 0.55; color: "transparent" }
                        GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, 0.12) }
                    }
                }

                Rectangle {
                    visible: !root.look.win10 && mainOsdSlider.isCharging && !Bridge.reduceMotion && parent.width > 8
                    width: Math.max(14 * root.s, parent.width * 0.36)
                    height: parent.height
                    x: (mainOsdSlider.chargeWaveProg * 1.4 - 0.2) * parent.width - width * 0.5
                    radius: root.look.win10 ? 0 : height / 2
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
