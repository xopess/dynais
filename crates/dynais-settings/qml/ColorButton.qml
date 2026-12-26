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
        spacing: 10 * hostWindow.s

        Rectangle {
            implicitWidth: 18 * hostWindow.s
            implicitHeight: 18 * hostWindow.s
            radius: Math.min(height / 2, hostWindow.design.controlRadius)
            color: colorButton.colorValue
            border.width: 1 * hostWindow.s
            border.color: hostWindow.mutedColor
        }

        Text {
            textFormat: Text.PlainText
            Layout.fillWidth: true
            text: colorButton.text
            color: hostWindow.textColor
            font.pixelSize: hostWindow.design.body
            wrapMode: Text.WordWrap
        }

        Text {
            textFormat: Text.PlainText
            text: colorButton.colorValue
            color: hostWindow.mutedColor
            font.pixelSize: 12 * hostWindow.s
            font.family: "monospace"
        }
    }
}
