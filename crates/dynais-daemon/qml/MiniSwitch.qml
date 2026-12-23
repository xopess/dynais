import QtQuick
import QtQuick.Window

Rectangle {
    required property var hostWindow
    id: msw
    property bool checked: false
    signal toggled()
    width: 34 * hostWindow.s
    height: 18 * hostWindow.s
    radius: 9 * hostWindow.s
    color: checked ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.16)
    Behavior on color { enabled: !Bridge.reduceMotion; ColorAnimation { duration: 140; easing.type: Easing.OutCubic } }

    Rectangle {
        width: 14 * hostWindow.s
        height: 14 * hostWindow.s
        radius: 7 * hostWindow.s
        y: 2 * hostWindow.s
        x: msw.checked ? (msw.width - width - 2 * hostWindow.s) : (2 * hostWindow.s)
        color: msw.checked ? "#0d0e13" : "#cbd5e1"
        Behavior on x { enabled: !Bridge.reduceMotion; NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
    }

    MouseArea {
        anchors.fill: parent
        onClicked: msw.toggled()
    }
}
