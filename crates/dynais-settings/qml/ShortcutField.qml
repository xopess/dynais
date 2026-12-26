import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

ColumnLayout {
    required property var hostWindow
    id: field
    property alias label: fieldLabel.text
    property alias value: input.text
    property alias hint: input.placeholderText
    property alias limit: input.maximumLength
    signal edited(string value)

    Layout.fillWidth: true
    Layout.minimumWidth: 0
    Layout.preferredWidth: 1
    spacing: 4 * hostWindow.s

    Label {
        id: fieldLabel
        Layout.fillWidth: true
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
        color: hostWindow.mutedColor
        font.pixelSize: hostWindow.design.body
    }

    TextField {
        id: input
        Layout.fillWidth: true
        implicitHeight: hostWindow.design.controlHeight
        padding: 8 * hostWindow.s
        color: hostWindow.textColor
        placeholderTextColor: hostWindow.mutedColor
        Accessible.name: field.label
        onTextEdited: field.edited(text)

        background: Rectangle {
            radius: Math.min(height / 2, hostWindow.design.controlRadius)
            color: hostWindow.fieldColor
            border.width: 1 * hostWindow.s
            border.color: input.activeFocus ? hostWindow.accentColor : hostWindow.lineColor
        }
    }
}
