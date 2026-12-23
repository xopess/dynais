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
            radius: 2.25 * hostWindow.s
            anchors.verticalCenter: parent.verticalCenter
            color: Qt.rgba(1, 1, 1, 0.18)

            property real ratio: Math.max(0.0, Math.min(1.0, Bridge.trackProgressRatio))

            Rectangle {
                width: parent.width * parent.ratio
                height: parent.height
                radius: parent.radius
                color: hostWindow.mediaColor1
            }

            Rectangle {
                width: (msbMouse.containsMouse || msbMouse.pressed ? 10 : 7) * hostWindow.s
                height: width
                radius: width / 2
                x: Math.max(0, Math.min(parent.width - width, parent.width * parent.ratio - width / 2))
                anchors.verticalCenter: parent.verticalCenter
                color: "#ffffff"
                border.width: 1
                border.color: hostWindow.mediaColor1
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
