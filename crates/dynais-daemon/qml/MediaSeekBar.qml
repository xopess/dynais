import QtQuick
import QtQuick.Window

Item {
    required property var hostWindow
    id: msb
    // Keep elapsed time, seek direction and duration together in playback order.
    LayoutMirroring.enabled: false
    LayoutMirroring.childrenInherit: true
    readonly property real timeLabelInset: 10 * hostWindow.s
    width: parent.width
    height: 14 * hostWindow.s

    Text {
        textFormat: Text.PlainText
        id: msbPosTxt
        anchors.left: parent.left
        anchors.leftMargin: msb.timeLabelInset
        anchors.verticalCenter: parent.verticalCenter
        text: Bridge.trackPosText
        color: "#cbd5e1"
        font.pixelSize: 8.8 * hostWindow.s
        font.bold: true
        width: 28 * hostWindow.s
    }

    Text {
        textFormat: Text.PlainText
        id: msbLenTxt
        anchors.right: parent.right
        anchors.rightMargin: msb.timeLabelInset
        anchors.verticalCenter: parent.verticalCenter
        text: Bridge.trackLenText
        color: "#94a3b8"
        font.pixelSize: 8.8 * hostWindow.s
        font.bold: true
        width: 28 * hostWindow.s
        horizontalAlignment: Text.AlignRight
    }

    Item {
        id: msbTrackWrap
        anchors.left: msbPosTxt.right
        anchors.right: msbLenTxt.left
        anchors.leftMargin: 6 * hostWindow.s
        anchors.rightMargin: 6 * hostWindow.s
        height: parent.height
        anchors.verticalCenter: parent.verticalCenter

        Rectangle {
            id: msbTrack
            width: parent.width
            height: 4.5 * hostWindow.s
            radius: hostWindow.look.win10 ? 0 : 2.25 * hostWindow.s
            anchors.verticalCenter: parent.verticalCenter
            color: hostWindow.look.glass ? hostWindow.look.glassTrack : Qt.rgba(1, 1, 1, 0.18)
            border.width: hostWindow.look.glass ? Math.max(0.75, 0.75 * hostWindow.s) : 0
            border.color: hostWindow.look.glassRim

            property real ratio: Math.max(0.0, Math.min(1.0, Bridge.trackProgressRatio))

            Rectangle {
                width: parent.width * parent.ratio
                height: parent.height
                radius: parent.radius
                color: hostWindow.look.glassTint(hostWindow.mediaColor1, 0.88)
                Rectangle {
                    anchors.fill: parent
                    visible: msb.hostWindow.look.glass
                    radius: parent.radius
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, 0.42) }
                        GradientStop { position: 0.55; color: "transparent" }
                        GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, 0.14) }
                    }
                }
            }

            Rectangle {
                width: (msbMouse.containsMouse || msbMouse.pressed ? 10 : 7) * hostWindow.s
                height: width
                radius: hostWindow.look.win10 ? 0 : width / 2
                x: Math.max(0, Math.min(parent.width - width, parent.width * parent.ratio - width / 2))
                anchors.verticalCenter: parent.verticalCenter
                color: hostWindow.look.glass ? Qt.rgba(1, 1, 1, 0.86) : "#ffffff"
                border.width: 1
                border.color: hostWindow.look.glass ? hostWindow.look.glassRim : hostWindow.mediaColor1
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
