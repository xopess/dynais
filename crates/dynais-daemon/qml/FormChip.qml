import QtQuick
import QtQuick.Window

Rectangle {
    required property var hostWindow
    id: chip
    property string label
    property bool selected: false
    signal clicked()
    implicitWidth: chipText.implicitWidth + 16 * hostWindow.s
    implicitHeight: 24 * hostWindow.s
    radius: 7 * hostWindow.s
    color: selected ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.10)
    Text {
        id: chipText
        anchors.centerIn: parent
        text: chip.label
        font.pixelSize: 10 * hostWindow.s
        color: chip.selected ? "#0d0e13" : Bridge.textColor
    }
    MouseArea { anchors.fill: parent; onClicked: chip.clicked() }
}
