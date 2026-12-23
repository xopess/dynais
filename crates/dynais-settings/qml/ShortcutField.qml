import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

ColumnLayout {
    required property var hostWindow
    id: field
    property alias label: fieldLabel.text
    property alias value: input.text
    signal edited(string value)

    Layout.fillWidth: true
    Layout.minimumWidth: 0
    Layout.preferredWidth: 1
    spacing: 4

    Label {
        id: fieldLabel
        color: hostWindow.mutedColor
        font.pixelSize: 13
    }

    TextField {
        id: input
        Layout.fillWidth: true
        implicitHeight: 36
        padding: 8
        color: hostWindow.textColor
        Accessible.name: field.label
        onTextEdited: field.edited(text)

        background: Rectangle {
            radius: 8
            color: hostWindow.fieldColor
            border.width: 1
            border.color: input.activeFocus ? hostWindow.accentColor : hostWindow.lineColor
        }
    }
}
