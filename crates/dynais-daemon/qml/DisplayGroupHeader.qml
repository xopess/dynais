import QtQuick
import QtQuick.Window

Rectangle {
    required property var hostWindow
    id: groupHeader
    required property string title
    property bool expanded: false
    width: parent.width
    height: 25 * hostWindow.s
    radius: 6 * hostWindow.s
    color: Qt.rgba(1, 1, 1, 0.07)
    Text {
        anchors.left: parent.left
        anchors.leftMargin: 8 * hostWindow.s
        anchors.verticalCenter: parent.verticalCenter
        text: groupHeader.title
        color: Bridge.textColor
        font.bold: true
        font.pixelSize: 10.5 * hostWindow.s
    }
    Text {
        anchors.right: parent.right
        anchors.rightMargin: 8 * hostWindow.s
        anchors.verticalCenter: parent.verticalCenter
        text: groupHeader.expanded ? "▴" : "▾"
        color: hostWindow.accentCol
        font.pixelSize: 10 * hostWindow.s
    }
    MouseArea { anchors.fill: parent; onClicked: groupHeader.expanded = !groupHeader.expanded }
}
