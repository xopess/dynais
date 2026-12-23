import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

Switch {
    required property var hostWindow
    id: toggle
    property string label: ""

    Layout.fillWidth: true
    text: label
    hoverEnabled: true
    focusPolicy: Qt.StrongFocus
    verticalPadding: 8
    leftPadding: 12
    rightPadding: 12
    spacing: 12
    implicitHeight: Math.max(44, implicitContentHeight + topPadding + bottomPadding)

    HoverHandler { cursorShape: Qt.PointingHandCursor }

    contentItem: Text {
        rightPadding: toggle.indicator.width + toggle.spacing
        text: toggle.text
        color: hostWindow.textColor
        font.pixelSize: 13
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.WordWrap
    }

    indicator: Rectangle {
        width: 40
        height: 22
        x: toggle.width - width - toggle.rightPadding
        y: (toggle.height - height) / 2
        radius: height / 2
        color: toggle.checked ? hostWindow.accentColor : hostWindow.fieldColor
        Behavior on color { enabled: !Settings.cfg.reduce_motion; ColorAnimation { duration: 140; easing.type: Easing.OutCubic } }
        border.width: 1
        border.color: toggle.checked ? hostWindow.accentColor : "#3a4659"

        Rectangle {
            width: 16
            height: 16
            x: toggle.checked ? parent.width - width - 3 : 3
            anchors.verticalCenter: parent.verticalCenter
            radius: width / 2
            color: toggle.checked ? "#0d1320" : "#cbd5e1"
            Behavior on x { enabled: !Settings.cfg.reduce_motion; NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
        }
    }

    background: Rectangle {
        radius: 10
        color: toggle.hovered ? hostWindow.hoverColor : "transparent"
        Behavior on color { enabled: !Settings.cfg.reduce_motion; ColorAnimation { duration: 100 } }
        border.width: toggle.visualFocus ? 1 : 0
        border.color: hostWindow.accentColor
    }
}
