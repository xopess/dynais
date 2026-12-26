import QtQuick
import QtQuick.Window

Item {
    required property var hostWindow
    readonly property var root: hostWindow

    MediaBgEffect {
        hostWindow: root
        cornerRadius: root.islandPill.radius
        visible: !Bridge.expandedShowClock && !root.progressBackgroundActive
    }

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
        onDoubleClicked: function(mouse) {
            if (mouse.button === Qt.LeftButton && !Bridge.hoverExpand && Bridge.mediaCcClickMode === "double") {
                Bridge.onPillClicked();
            }
        }
        onClicked: function(mouse) {
            if (mouse.button === Qt.RightButton) {
                Bridge.openGuiSettings();
            } else if (mouse.button === Qt.MiddleButton) {
                Bridge.mediaPlayPause();
            } else if (Bridge.hoverExpand || Bridge.mediaCcClickMode !== "double") {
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

        // The primary clock and its indicators are shared with the idle view.
        Text {
            textFormat: Text.PlainText
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            anchors.margins: 8 * root.s
            text: Bridge.compactStatusText
            color: "#94a3b8"
            font.pixelSize: 8.8 * root.s
            font.bold: true
            visible: Bridge.expandedShowClock && Bridge.hasSystemStats
        }

        Item {
            anchors.fill: parent
            anchors.margins: root.expandedPadding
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
                        width: 24 * root.s; height: 24 * root.s; radius: root.look.win10 ? 0 : 12 * root.s
                        color: Qt.rgba(0, 0, 0, 0.35)
                        border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.16)
                        MediaIcon {  hostWindow: root; kind: "prev"; iconColor: Bridge.textColor; width: 11 * root.s; height: 11 * root.s }
                        MouseArea { anchors.fill: parent; onClicked: Bridge.mediaPrev() }
                    }
                    Rectangle {
                        width: 26 * root.s; height: 26 * root.s; radius: root.look.win10 ? 0 : 13 * root.s
                        color: root.mediaColor1
                        MediaIcon {  hostWindow: root; kind: Bridge.isPlaying ? "pause" : "play"; iconColor: root.look.inkOn(parent.color); width: 12 * root.s; height: 12 * root.s }
                        MouseArea { anchors.fill: parent; onClicked: Bridge.mediaPlayPause() }
                    }
                    Rectangle {
                        width: 24 * root.s; height: 24 * root.s; radius: root.look.win10 ? 0 : 12 * root.s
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
                        text: Bridge.trackTitle || Bridge.tr.media
                        color: Bridge.textColor
                        fontPixelSize: root.mediaTitlePixelSize
                        fontBold: true
                        width: parent.width
                    }

                    MarqueeText {
                        hostWindow: root
                        text: Bridge.trackArtist
                        color: "#cbd5e1"
                        fontPixelSize: Math.min(13, Math.max(9, Bridge.fontSize - 1)) * root.s
                        width: parent.width
                    }
                }
            }

            Text {
                anchors.top: expTop.bottom
                anchors.topMargin: 3 * root.s
                width: parent.width
                height: 18 * root.s
                visible: root.lyricRow
                text: Lyrics.line
                textFormat: Text.PlainText
                elide: Text.ElideRight
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                color: Bridge.textColor
                font.pixelSize: 11 * root.s
            }

            MediaSeekBar {
                hostWindow: root
                anchors.bottom: parent.bottom
                visible: Bridge.trackLenSec > 0
            }
        }
    }
}
