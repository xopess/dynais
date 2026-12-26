import QtQuick
import QtQuick.Window

Item {
    id: cmpTaskStage
    required property var hostWindow
    readonly property var root: hostWindow
    readonly property bool showPlayer: Bridge.primaryTaskKind === "media"
    anchors.fill: parent
    opacity: root.taskSwitchOpacity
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
        visible: !root.compactClock
        text: Bridge.trackTitle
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
        readonly property bool live: visible && Live.exposed && root.effectsVisible && !Bridge.reduceMotion && Bridge.isPlaying && root.mode === "media_compact" && !root.isSearching && (!root.fsHidden || root.fsPeek || Bridge.cursorPeek)
        readonly property bool realBands: live && Live.spectrum.length === Bridge.visualizerBars
        onLiveChanged: Live.requestSpectrum(cmpEqBars, live)
        Component.onCompleted: Live.requestSpectrum(cmpEqBars, live)
        property real phase: 0
        NumberAnimation on phase {
            running: cmpEqBars.live && (!cmpEqBars.realBands || compactPainter.mix < 1)
            from: 0; to: Math.PI * 2; duration: 1200
            loops: Animation.Infinite
        }
        SpectrumPainter {
            id: compactPainter
            live: cmpEqBars.realBands
            smooth: cmpEqBars.live
            onMixChanged: if (cmpEqBars.live) compactCanvas.requestPaint()
        }
        Canvas {
            id: compactCanvas
            anchors.fill: parent
            readonly property var options: Bridge.spectrumOptions
            readonly property int bands: Bridge.visualizerBars
            readonly property color ink: root.accentCol
            readonly property real time: cmpEqBars.phase
            onOptionsChanged: if (visible) requestPaint()
            onBandsChanged: if (visible) requestPaint()
            onInkChanged: if (visible) requestPaint()
            onTimeChanged: if (visible) requestPaint()
            onVisibleChanged: if (visible) requestPaint()
            Connections {
                target: Live
                enabled: cmpEqBars.live
                function onSpectrumChanged() { compactCanvas.requestPaint() }
            }
            onPaint: {
                const ctx = getContext("2d")
                ctx.clearRect(0,0,width,height)
                compactPainter.draw(ctx, width, height, bands, options,
                    cmpEqBars.realBands ? Live.spectrum : null, time, ink)
            }
        }
    }
}
