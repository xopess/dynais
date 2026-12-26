import QtQuick
import QtQuick.Window

Item {
    required property var hostWindow
    id: seh
    property string pageKey: "controls"
    property string secId: ""
    property string secLabel: ""
    property bool secVisible: true
    property int secIndex: 0
    property int secCount: 4
    width: parent.width
    height: 18 * hostWindow.s
    visible: hostWindow.ccEditMode

    Text {
        textFormat: Text.PlainText
        anchors.left: parent.left
        anchors.leftMargin: 2 * hostWindow.s
        anchors.verticalCenter: parent.verticalCenter
        text: seh.secLabel
        color: hostWindow.editInk
        font.pixelSize: 8.8 * hostWindow.s
        font.bold: true
    }

    Row {
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        spacing: 4 * hostWindow.s

        Rectangle {
            width: 18 * hostWindow.s; height: 16 * hostWindow.s; radius: hostWindow.look.corner(5) * hostWindow.s
            color: Qt.rgba(1, 1, 1, 0.12)
            Text { anchors.centerIn: parent; text: "▲"; color: seh.secIndex > 0 ? Bridge.textColor : "#64748b"; font.pixelSize: 7.5 * hostWindow.s }
            MouseArea { anchors.fill: parent; onClicked: if (seh.secIndex > 0) Bridge.moveCcSection(seh.pageKey, seh.secIndex, -1) }
        }
        Rectangle {
            width: 18 * hostWindow.s; height: 16 * hostWindow.s; radius: hostWindow.look.corner(5) * hostWindow.s
            color: Qt.rgba(1, 1, 1, 0.12)
            Text { anchors.centerIn: parent; text: "▼"; color: seh.secIndex < seh.secCount - 1 ? Bridge.textColor : "#64748b"; font.pixelSize: 7.5 * hostWindow.s }
            MouseArea { anchors.fill: parent; onClicked: if (seh.secIndex < seh.secCount - 1) Bridge.moveCcSection(seh.pageKey, seh.secIndex, 1) }
        }
        Rectangle {
            width: visToggleTxt.implicitWidth + 10 * hostWindow.s
            height: 16 * hostWindow.s
            radius: hostWindow.look.corner(5) * hostWindow.s
            color: seh.secVisible
                ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.25)
                : Qt.rgba(239/255, 68/255, 68/255, 0.25)
            Text {
                textFormat: Text.PlainText
                id: visToggleTxt
                anchors.centerIn: parent
                text: seh.secVisible ? (Bridge.tr.sec_show || "Görünür") : (Bridge.tr.sec_hide || "Gizli")
                color: seh.secVisible ? hostWindow.editInk : "#ffaaaa"
                font.pixelSize: 8 * hostWindow.s
                font.bold: true
            }
            MouseArea { anchors.fill: parent; onClicked: Bridge.toggleCcSection(seh.pageKey, seh.secId) }
        }
    }
}
