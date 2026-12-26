import QtQuick
import QtQuick.Window

Column {
    required property var hostWindow
    id: viewRoot
    spacing: hostWindow.look.sectionGap * hostWindow.s

    Repeater {
        model: viewRoot.hostWindow.look.sections(Bridge.ccControlsSections, viewRoot.hostWindow.ccEditMode)
        Column {
            id: ctrlSecCol
            readonly property string secId: modelData.id
            readonly property var entries: modelData.items
            readonly property bool customSliders: modelData.sliders && !hostWindow.look.classic
            readonly property bool secVis: customSliders || entries[0].visible
            width: viewRoot.parent.width
            spacing: 4 * hostWindow.s
            opacity: (!secVis && hostWindow.ccEditMode) ? 0.48 : 1.0
            visible: hostWindow.ccEditMode || (secVis && (secId !== "media" || Bridge.hasMedia))

            SectionEditHeader {
                hostWindow: viewRoot.hostWindow
                pageKey: "controls"
                secId: ctrlSecCol.secId
                visible: hostWindow.ccEditMode && !ctrlSecCol.customSliders
                secLabel: ctrlSecCol.entries[0].label || ""
                secVisible: ctrlSecCol.secVis
                secIndex: ctrlSecCol.entries[0].pos
                secCount: Bridge.ccControlsSections.length
            }

            // 1. Quick Toggle Tiles Grid
            Loader {
                width: parent.width
                visible: active
                asynchronous: false
                active: (ctrlSecCol.secVis || hostWindow.ccEditMode) && ctrlSecCol.secId === "tiles" && hostWindow.visibleControlsTiles.length > 0
                sourceComponent: QuickGrid {
                    look: viewRoot.hostWindow.look
                    unit: viewRoot.hostWindow.s
                    tiles: viewRoot.hostWindow.visibleControlsTiles
                    density: Bridge.ccControlsTileStyle
                    cell: DynamicQuickTile {
                        hostWindow: viewRoot.hostWindow
                        index: parent.slotIndex
                        modelData: parent.entry || ""
                        hero: parent.hero
                        tileStyle: Bridge.ccControlsTileStyle
                        pageKey: "controls"
                        tileCount: Bridge.ccControlsTiles.length
                        gridCols: parent.cols
                        cellW: parent.width
                    }
                }
            }

            Loader {
                width: parent.width
                visible: active
                active: ctrlSecCol.customSliders
                sourceComponent: Rectangle {
                    id: sliderGroup
                    objectName: "slider-group"
                    readonly property real pad: hostWindow.look.one ? 12 * hostWindow.s : 0
                    height: levels.implicitHeight + pad * 2
                    color: hostWindow.look.one ? hostWindow.look.card : "transparent"
                    radius: hostWindow.look.cardRadius * hostWindow.s
                    border.width: hostWindow.look.one && hostWindow.look.glass ? hostWindow.s : 0
                    border.color: hostWindow.look.glassRim
                    Rectangle {
                        anchors.fill: parent
                        visible: hostWindow.look.one && hostWindow.look.glass
                        radius: parent.radius
                        gradient: Gradient {
                            GradientStop { position: 0.0; color: hostWindow.look.glassTopSheen }
                            GradientStop { position: 0.36; color: hostWindow.look.glassMidSheen }
                            GradientStop { position: 0.68; color: "transparent" }
                            GradientStop { position: 1.0; color: hostWindow.look.glassBottomSheen }
                        }
                    }
                    Column {
                        id: levels
                        anchors.centerIn: parent
                        width: parent.width - 2*sliderGroup.pad
                        spacing: 10 * hostWindow.s
                        Repeater {
                            model: ctrlSecCol.entries
                            Column {
                                required property var modelData
                                width: levels.width
                                spacing: 4 * hostWindow.s
                                SectionEditHeader {
                                    hostWindow: viewRoot.hostWindow
                                    pageKey: "controls"
                                    secId: modelData.id
                                    secLabel: modelData.label
                                    secVisible: modelData.visible
                                    secIndex: modelData.pos
                                    secCount: Bridge.ccControlsSections.length
                                }
                                PanelSlider {
                                    hostWindow: viewRoot.hostWindow
                                    width: parent.width
                                    volume: modelData.id === "volume"
                                    opacity: modelData.visible ? 1 : 0.5
                                }
                            }
                        }
                    }
                }
            }

            // Preserve the classic fill and thin-track options.
            Loader {
                width: parent.width
                visible: active
                asynchronous: false
                active: (ctrlSecCol.secVis || hostWindow.ccEditMode) && hostWindow.look.classic && ctrlSecCol.secId === "volume"
                sourceComponent: Rectangle {
                    id: ccVolCard
                    height: 30 * hostWindow.s
                    radius: hostWindow.look.corner(10) * hostWindow.s
                    color: hostWindow.look.glass ? hostWindow.look.glassFill : Qt.rgba(1, 1, 1, 0.07)
                    border.width: hostWindow.look.glass ? hostWindow.s : 0
                    border.color: hostWindow.look.glassRim
                    Rectangle {
                        anchors.fill: parent
                        visible: hostWindow.look.glass
                        radius: parent.radius
                        gradient: Gradient {
                            GradientStop { position: 0.0; color: hostWindow.look.glassTopSheen }
                            GradientStop { position: 0.40; color: hostWindow.look.glassMidSheen }
                            GradientStop { position: 0.68; color: "transparent" }
                            GradientStop { position: 1.0; color: hostWindow.look.glassBottomSheen }
                        }
                    }
                    readonly property bool isFill: Bridge.osdStyle === "fill"
                    property bool dragging: false
                    property real animFrac: Bridge.volMuted ? 0.0 : Math.max(0.0, Math.min(1.0, Bridge.volPct / 100.0))
                    Behavior on animFrac {
                        enabled: !Bridge.reduceMotion && !ccVolCard.dragging
                        NumberAnimation { duration: 100; easing.type: Easing.OutCubic }
                    }

                    FillGaugeCanvas {
                        hostWindow: viewRoot.hostWindow
                        anchors.fill: parent
                        visible: ccVolCard.isFill
                        frac: ccVolCard.animFrac
                        fillColor: Bridge.volMuted ? "#f43f5e" : hostWindow.accentCol
                        cornerRadius: ccVolCard.radius
                    }

                    MouseArea {
                        anchors.fill: parent
                        enabled: !hostWindow.ccEditMode && ccVolCard.isFill
                        preventStealing: true
                        cursorShape: Qt.PointingHandCursor
                        function applyVol(mx) {
                            var pct = hostWindow.sliderPercent(mx / Math.max(1, width));
                            Bridge.setSystemVolume(pct);
                        }
                        onPressed: function(mouse) { ccVolCard.dragging = true; applyVol(mouse.x); }
                        onPositionChanged: function(mouse) { if (pressed) applyVol(mouse.x); }
                        onReleased: ccVolCard.dragging = false
                        onCanceled: ccVolCard.dragging = false
                        onWheel: function(wheel) {
                            Bridge.setSystemVolume(Math.max(0, Math.min(100, Bridge.volPct + (wheel.angleDelta.y > 0 ? 4 : -4))));
                            wheel.accepted = true;
                        }
                    }

                    Row {
                        anchors.fill: parent
                        anchors.leftMargin: 8 * hostWindow.s
                        anchors.rightMargin: 6 * hostWindow.s
                        spacing: 6 * hostWindow.s

                        Item {
                            width: 22 * hostWindow.s
                            height: 22 * hostWindow.s
                            anchors.verticalCenter: parent.verticalCenter

                            SysIcon {
                                hostWindow: viewRoot.hostWindow
                                anchors.centerIn: parent
                                kind: Bridge.volMuted ? "mute" : "volume"
                                iconColor: Bridge.volMuted
                                    ? "#f43f5e"
                                    : (ccVolCard.isFill && ccVolCard.animFrac > 0.08 ? hostWindow.look.inkOn(hostWindow.accentCol) : hostWindow.accentCol)
                                Behavior on iconColor { enabled: !Bridge.reduceMotion; ColorAnimation { duration: 90 } }
                                width: 14 * hostWindow.s
                                height: 14 * hostWindow.s
                            }

                            MouseArea {
                                anchors.fill: parent
                                enabled: !hostWindow.ccEditMode
                                cursorShape: Qt.PointingHandCursor
                                onClicked: Bridge.toggleMute()
                            }
                        }

                        Item {
                            width: Math.max(0, ccVolCard.width - (hostWindow.look.classicTrackStart + hostWindow.look.classicTrackEnd) * hostWindow.s)
                            height: parent.height
                            anchors.verticalCenter: parent.verticalCenter

                            Rectangle {
                                visible: !ccVolCard.isFill
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width
                                height: (hostWindow.look.one ? 10 : hostWindow.look.win11 ? 4 : 6) * hostWindow.s
                                radius: (hostWindow.look.win10 ? 0 : 3) * hostWindow.s
                                color: hostWindow.look.glass ? hostWindow.look.glassTrack : Qt.rgba(1, 1, 1, 0.16)
                                border.width: hostWindow.look.glass ? Math.max(0.75, 0.75 * hostWindow.s) : 0
                                border.color: hostWindow.look.glassRim

                                Rectangle {
                                    anchors.left: parent.left
                                    width: parent.width * ccVolCard.animFrac
                                    height: parent.height
                                    radius: parent.radius
                                    color: hostWindow.look.glassTint(hostWindow.accentCol, 0.88)
                                }
                            }

                            MouseArea {
                                anchors.fill: parent
                                enabled: !hostWindow.ccEditMode && !ccVolCard.isFill
                                preventStealing: true
                                cursorShape: Qt.PointingHandCursor
                                onPressed: function(mouse) {
                                    ccVolCard.dragging = true;
                                    Bridge.setSystemVolume(hostWindow.sliderPercent(mouse.x / Math.max(1, width)));
                                }
                                onPositionChanged: function(mouse) {
                                    if (pressed) {
                                        Bridge.setSystemVolume(hostWindow.sliderPercent(mouse.x / Math.max(1, width)));
                                    }
                                }
                                onReleased: ccVolCard.dragging = false
                                onCanceled: ccVolCard.dragging = false
                                onWheel: function(wheel) {
                                    Bridge.setSystemVolume(Math.max(0, Math.min(100, Bridge.volPct + (wheel.angleDelta.y > 0 ? 4 : -4))));
                                    wheel.accepted = true;
                                }
                            }
                        }

                        Text {
                            textFormat: Text.PlainText
                            text: Bridge.volMuted ? hostWindow.percent(0) : (hostWindow.percent(Bridge.volPct))
                            color: (ccVolCard.isFill && ccVolCard.animFrac > 0.80) ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                            Behavior on color { enabled: !Bridge.reduceMotion; ColorAnimation { duration: 90 } }
                            font.pixelSize: 10.5 * hostWindow.s
                            font.bold: true
                            width: 30 * hostWindow.s
                            horizontalAlignment: Text.AlignRight
                            anchors.verticalCenter: parent.verticalCenter
                        }

                        Rectangle {
                            width: 22 * hostWindow.s
                            height: 22 * hostWindow.s
                            radius: 7 * hostWindow.s
                            anchors.verticalCenter: parent.verticalCenter
                            color: audioBtnMa.containsMouse
                                ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.24)
                                : ((ccVolCard.isFill && ccVolCard.animFrac > 0.90) ? Qt.rgba(0, 0, 0, 0.22) : Qt.rgba(1, 1, 1, 0.10))

                            Text {
                                textFormat: Text.PlainText
                                anchors.centerIn: parent
                                text: Bridge.rtl ? "‹" : "›"
                                color: audioBtnMa.containsMouse
                                    ? hostWindow.accentCol
                                    : ((ccVolCard.isFill && ccVolCard.animFrac > 0.90) ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor)
                                font.pixelSize: 14 * hostWindow.s
                                font.bold: true
                            }

                            MouseArea {
                                id: audioBtnMa
                                anchors.fill: parent
                                hoverEnabled: true
                                enabled: !hostWindow.ccEditMode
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
                active: (ctrlSecCol.secVis || hostWindow.ccEditMode) && hostWindow.look.classic && ctrlSecCol.secId === "brightness"
                sourceComponent: Rectangle {
                    id: ccBriCard
                    readonly property color fillTint: (Bridge.autoLight ? "#885400" : "#fbbf24")
                    height: 30 * hostWindow.s
                    radius: hostWindow.look.corner(10) * hostWindow.s
                    color: hostWindow.look.glass ? hostWindow.look.glassFill : Qt.rgba(1, 1, 1, 0.07)
                    border.width: hostWindow.look.glass ? hostWindow.s : 0
                    border.color: hostWindow.look.glassRim
                    Rectangle {
                        anchors.fill: parent
                        visible: hostWindow.look.glass
                        radius: parent.radius
                        gradient: Gradient {
                            GradientStop { position: 0.0; color: hostWindow.look.glassTopSheen }
                            GradientStop { position: 0.40; color: hostWindow.look.glassMidSheen }
                            GradientStop { position: 0.68; color: "transparent" }
                            GradientStop { position: 1.0; color: hostWindow.look.glassBottomSheen }
                        }
                    }
                    readonly property bool isFill: Bridge.osdStyle === "fill"
                    property bool dragging: false
                    property real animFrac: Math.max(0.0, Math.min(1.0, Bridge.briPct / 100.0))
                    Behavior on animFrac {
                        enabled: !Bridge.reduceMotion && !ccBriCard.dragging
                        NumberAnimation { duration: 100; easing.type: Easing.OutCubic }
                    }

                    FillGaugeCanvas {
                        hostWindow: viewRoot.hostWindow
                        anchors.fill: parent
                        visible: ccBriCard.isFill
                        frac: ccBriCard.animFrac
                        fillColor: ccBriCard.fillTint
                        cornerRadius: ccBriCard.radius
                    }

                    MouseArea {
                        anchors.fill: parent
                        enabled: !hostWindow.ccEditMode && ccBriCard.isFill
                        preventStealing: true
                        cursorShape: Qt.PointingHandCursor
                        function applyBri(mx) {
                            var pct = hostWindow.sliderPercent(mx / Math.max(1, width));
                            Bridge.setSystemBrightness(pct);
                        }
                        onPressed: function(mouse) { ccBriCard.dragging = true; applyBri(mouse.x); }
                        onPositionChanged: function(mouse) { if (pressed) applyBri(mouse.x); }
                        onReleased: ccBriCard.dragging = false
                        onCanceled: ccBriCard.dragging = false
                        onWheel: function(wheel) {
                            Bridge.setSystemBrightness(Math.max(5, Math.min(100, Bridge.briPct + (wheel.angleDelta.y > 0 ? 4 : -4))));
                            wheel.accepted = true;
                        }
                    }

                    Row {
                        anchors.fill: parent
                        anchors.leftMargin: 8 * hostWindow.s
                        anchors.rightMargin: 6 * hostWindow.s
                        spacing: 6 * hostWindow.s

                        Item {
                            width: 22 * hostWindow.s
                            height: 22 * hostWindow.s
                            anchors.verticalCenter: parent.verticalCenter

                            SysIcon {
                                hostWindow: viewRoot.hostWindow
                                anchors.centerIn: parent
                                kind: Bridge.nightLightOn ? "nightlight" : "brightness"
                                iconColor: (ccBriCard.isFill && ccBriCard.animFrac > 0.08)
                                    ? hostWindow.look.inkOn(ccBriCard.fillTint)
                                    : (Bridge.nightLightOn ? "#f59e0b" : (Bridge.autoLight ? "#885400" : "#fbbf24"))
                                Behavior on iconColor { enabled: !Bridge.reduceMotion; ColorAnimation { duration: 90 } }
                                width: 14 * hostWindow.s
                                height: 14 * hostWindow.s
                            }

                            MouseArea {
                                anchors.fill: parent
                                enabled: !hostWindow.ccEditMode
                                cursorShape: Qt.PointingHandCursor
                                onClicked: Bridge.toggleNightLight()
                            }
                        }

                        Item {
                            width: Math.max(0, ccBriCard.width - (hostWindow.look.classicTrackStart + hostWindow.look.classicTrackEnd) * hostWindow.s)
                            height: parent.height
                            anchors.verticalCenter: parent.verticalCenter

                            Rectangle {
                                visible: !ccBriCard.isFill
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width
                                height: (hostWindow.look.one ? 10 : hostWindow.look.win11 ? 4 : 6) * hostWindow.s
                                radius: (hostWindow.look.win10 ? 0 : 3) * hostWindow.s
                                color: hostWindow.look.glass ? hostWindow.look.glassTrack : Qt.rgba(1, 1, 1, 0.16)
                                border.width: hostWindow.look.glass ? Math.max(0.75, 0.75 * hostWindow.s) : 0
                                border.color: hostWindow.look.glassRim

                                Rectangle {
                                    anchors.left: parent.left
                                    width: parent.width * ccBriCard.animFrac
                                    height: parent.height
                                    radius: parent.radius
                                    color: hostWindow.look.glassTint(Bridge.autoLight ? "#885400" : "#fbbf24", 0.88)
                                }
                            }

                            MouseArea {
                                anchors.fill: parent
                                enabled: !hostWindow.ccEditMode && !ccBriCard.isFill
                                preventStealing: true
                                cursorShape: Qt.PointingHandCursor
                                onPressed: function(mouse) {
                                    ccBriCard.dragging = true;
                                    Bridge.setSystemBrightness(hostWindow.sliderPercent(mouse.x / Math.max(1, width)));
                                }
                                onPositionChanged: function(mouse) {
                                    if (pressed) {
                                        Bridge.setSystemBrightness(hostWindow.sliderPercent(mouse.x / Math.max(1, width)));
                                    }
                                }
                                onReleased: ccBriCard.dragging = false
                                onCanceled: ccBriCard.dragging = false
                                onWheel: function(wheel) {
                                    Bridge.setSystemBrightness(Math.max(5, Math.min(100, Bridge.briPct + (wheel.angleDelta.y > 0 ? 4 : -4))));
                                    wheel.accepted = true;
                                }
                            }
                        }

                        Text {
                            textFormat: Text.PlainText
                            text: hostWindow.percent(Bridge.briPct)
                            color: (ccBriCard.isFill && ccBriCard.animFrac > 0.80) ? hostWindow.look.inkOn(ccBriCard.fillTint) : Bridge.textColor
                            Behavior on color { enabled: !Bridge.reduceMotion; ColorAnimation { duration: 90 } }
                            font.pixelSize: 10.5 * hostWindow.s
                            font.bold: true
                            width: 30 * hostWindow.s
                            horizontalAlignment: Text.AlignRight
                            anchors.verticalCenter: parent.verticalCenter
                        }

                        Rectangle {
                            width: 22 * hostWindow.s
                            height: 22 * hostWindow.s
                            radius: 7 * hostWindow.s
                            anchors.verticalCenter: parent.verticalCenter
                            color: dispBtnMa.containsMouse
                                ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.24)
                                : ((ccBriCard.isFill && ccBriCard.animFrac > 0.90) ? Qt.rgba(0, 0, 0, 0.22) : Qt.rgba(1, 1, 1, 0.10))

                            Text {
                                textFormat: Text.PlainText
                                anchors.centerIn: parent
                                text: Bridge.rtl ? "‹" : "›"
                                color: dispBtnMa.containsMouse
                                    ? hostWindow.accentCol
                                    : ((ccBriCard.isFill && ccBriCard.animFrac > 0.90) ? hostWindow.look.inkOn(ccBriCard.fillTint) : Bridge.textColor)
                                font.pixelSize: 14 * hostWindow.s
                                font.bold: true
                            }

                            MouseArea {
                                id: dispBtnMa
                                anchors.fill: parent
                                hoverEnabled: true
                                enabled: !hostWindow.ccEditMode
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
                active: (ctrlSecCol.secVis || hostWindow.ccEditMode) && ctrlSecCol.secId === "media" && (Bridge.hasMedia || hostWindow.ccEditMode)
                sourceComponent: Rectangle {
                    id: mediaCard
                    objectName: "panel-media"
                    readonly property real art: (hostWindow.look.hyper ? 42 : hostWindow.look.one ? 36 : 30) * hostWindow.s
                    height: Bridge.hasMedia ? art + (Bridge.trackLenSec > 0 ? 38 : 18) * hostWindow.s : 32 * hostWindow.s
                    radius: hostWindow.look.cardRadius * hostWindow.s
                    border.width: hostWindow.look.glass || hostWindow.look.hyper || hostWindow.look.win11 ? hostWindow.s : 0
                    border.color: hostWindow.look.glass ? hostWindow.look.glassRim : hostWindow.look.hairline
                    color: hostWindow.look.glass ? hostWindow.look.card : (hostWindow.look.classic ? Qt.rgba(1,1,1,0.07) : hostWindow.look.card)
                    clip: true

                    Rectangle {
                        anchors.fill: parent
                        visible: hostWindow.look.glass
                        radius: parent.radius
                        gradient: Gradient {
                            GradientStop { position: 0.0; color: hostWindow.look.glassTopSheen }
                            GradientStop { position: 0.36; color: hostWindow.look.glassMidSheen }
                            GradientStop { position: 0.68; color: "transparent" }
                            GradientStop { position: 1.0; color: hostWindow.look.glassBottomSheen }
                        }
                    }

                    MediaBgEffect {
                        hostWindow: viewRoot.hostWindow
                        cornerRadius: mediaCard.radius
                        visible: Bridge.hasMedia
                    }

                    Text {
                        textFormat: Text.PlainText
                        anchors.centerIn: parent
                        text: Bridge.tr.media_edit_placeholder || "Medya Oynatıcı (Müzik çaldığında görünür)"
                        color: (Bridge.autoLight ? "#43546a" : "#94a3b8")
                        font.pixelSize: 9 * hostWindow.s
                        visible: !Bridge.hasMedia && hostWindow.ccEditMode
                    }

                    Item {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.topMargin: Bridge.trackLenSec > 0 ? (7 * hostWindow.s) : (9 * hostWindow.s)
                        anchors.leftMargin: 10 * hostWindow.s
                        anchors.rightMargin: 10 * hostWindow.s
                        height: mediaCard.art
                        visible: Bridge.hasMedia

                        MediaCover {
                            hostWindow: viewRoot.hostWindow
                            id: ccMusicIcon
                            width: mediaCard.art
                            height: width
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                            fallbackIconSize: 14 * hostWindow.s
                        }

                        Row {
                            id: ccMediaBtns
                            spacing: 5 * hostWindow.s
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter

                            Rectangle {
                                width: 24 * hostWindow.s; height: 24 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 12 * hostWindow.s
                                color: Qt.rgba(0, 0, 0, 0.35)
                                border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.15)
                                MediaIcon {  hostWindow: viewRoot.hostWindow; kind: "prev"; iconColor: Bridge.textColor; width: 10.5 * hostWindow.s; height: 10.5 * hostWindow.s }
                                MouseArea { anchors.fill: parent; enabled: !hostWindow.ccEditMode; onClicked: Bridge.mediaPrev() }
                            }
                            Rectangle {
                                width: 26 * hostWindow.s; height: 26 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 13 * hostWindow.s
                                color: hostWindow.look.hyper ? Qt.rgba(1,1,1,0.18) : hostWindow.mediaColor1
                                MediaIcon {  hostWindow: viewRoot.hostWindow; kind: Bridge.isPlaying ? "pause" : "play"; iconColor: hostWindow.look.hyper ? "#ffffff" : hostWindow.look.inkOn(hostWindow.mediaColor1); width: 11.5 * hostWindow.s; height: 11.5 * hostWindow.s }
                                MouseArea { anchors.fill: parent; enabled: !hostWindow.ccEditMode; onClicked: Bridge.mediaPlayPause() }
                            }
                            Rectangle {
                                width: 24 * hostWindow.s; height: 24 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 12 * hostWindow.s
                                color: Qt.rgba(0, 0, 0, 0.35)
                                border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.15)
                                MediaIcon {  hostWindow: viewRoot.hostWindow; kind: "next"; iconColor: Bridge.textColor; width: 10.5 * hostWindow.s; height: 10.5 * hostWindow.s }
                                MouseArea { anchors.fill: parent; enabled: !hostWindow.ccEditMode; onClicked: Bridge.mediaNext() }
                            }
                        }

                        Column {
                            anchors.left: ccMusicIcon.right
                            anchors.right: ccMediaBtns.left
                            anchors.leftMargin: 8 * hostWindow.s
                            anchors.rightMargin: 8 * hostWindow.s
                            anchors.verticalCenter: parent.verticalCenter

                            MarqueeText {
                                hostWindow: viewRoot.hostWindow
                                text: Bridge.trackTitle || "Medya"
                                color: Bridge.textColor
                                fontPixelSize: 11 * hostWindow.s
                                fontBold: !hostWindow.look.win11
                                width: parent.width
                            }
                            MarqueeText {
                                hostWindow: viewRoot.hostWindow
                                text: Bridge.trackArtist
                                color: (Bridge.autoLight ? "#43546a" : "#cbd5e1")
                                fontPixelSize: 9.5 * hostWindow.s
                                width: parent.width
                            }
                        }
                    }

                    Item {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        anchors.leftMargin: 5 * hostWindow.s
                        anchors.rightMargin: 5 * hostWindow.s
                        anchors.bottomMargin: 6 * hostWindow.s
                        height: 14 * hostWindow.s
                        visible: Bridge.hasMedia && Bridge.trackLenSec > 0
                        MediaSeekBar { hostWindow: viewRoot.hostWindow; }
                    }
                }
            }
        }
    }
}
