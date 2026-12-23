import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

Rectangle {
    required property var hostWindow
    id: viewRoot
    property string cardTitle: ""
    property string cardSub: ""
    default property alias content: innerCol.data

    Layout.fillWidth: true
    implicitHeight: outerCol.implicitHeight + 36
    radius: 16
    color: hostWindow.surfaceColor
    border.width: 1
    border.color: hostWindow.lineColor

    ColumnLayout {
        id: outerCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: 18
        spacing: 14

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 3
            Label {
                Layout.fillWidth: true
                text: cardTitle
                color: hostWindow.textColor
                font.pixelSize: 15
                font.weight: Font.DemiBold
                wrapMode: Text.WordWrap
                Accessible.role: Accessible.Heading
            }
            Text {
                Layout.fillWidth: true
                text: cardSub
                color: hostWindow.mutedColor
                font.pixelSize: 12
                wrapMode: Text.WordWrap
                visible: cardSub !== ""
            }
        }

        ColumnLayout {
            id: innerCol
            Layout.fillWidth: true
            spacing: 6
        }
    }
}
