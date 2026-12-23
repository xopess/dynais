import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

M3Btn {
    id: colorButton
    property string colorValue: ""
    Layout.fillWidth: true
    kind: "outline"

    contentItem: RowLayout {
        spacing: 10

        Rectangle {
            implicitWidth: 18
            implicitHeight: 18
            radius: 5
            color: colorButton.colorValue
            border.width: 1
            border.color: hostWindow.mutedColor
        }

        Text {
            Layout.fillWidth: true
            text: colorButton.text
            color: hostWindow.textColor
            font.pixelSize: 13
            wrapMode: Text.WordWrap
        }

        Text {
            text: colorButton.colorValue
            color: hostWindow.mutedColor
            font.pixelSize: 12
            font.family: "monospace"
        }
    }
}
