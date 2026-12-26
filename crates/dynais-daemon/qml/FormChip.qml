import QtQuick
import QtQuick.Window

Rectangle {
    required property var hostWindow
    id: chip
    property string label
    property bool selected: false
    signal clicked()
    activeFocusOnTab: visible && enabled
    Accessible.role: Accessible.Button
    Accessible.name: label
    Accessible.onPressAction: clicked()
    Keys.onReturnPressed: clicked()
    Keys.onSpacePressed: clicked()
    border.width: activeFocus ? hostWindow.s : 0
    border.color: selected ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
    implicitWidth: chipText.implicitWidth + 16 * hostWindow.s
    implicitHeight: 24 * hostWindow.s
    radius: hostWindow.look.win10 ? 0 : 7 * hostWindow.s
    color: selected ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.10)
    Text {
        textFormat: Text.PlainText
        id: chipText
        anchors.centerIn: parent
        text: chip.label
        font.pixelSize: 10 * hostWindow.s
        color: chip.selected ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
    }
    MouseArea { anchors.fill: parent; onClicked: chip.clicked() }
}
