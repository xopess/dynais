import QtQuick
Rectangle {
    id: field
    required property var hostWindow
    property alias input: editor
    property alias text: editor.text
    property color hintColor: Bridge.autoLight ? "#43546a" : "#b6c2d4"
    property string hint: Bridge.tr.desk_search
    signal edited(string value)
    signal submitted()
    height: 27 * hostWindow.s
    radius: hostWindow.look.win10 ? 0 : 8 * hostWindow.s
    color: hostWindow.look.glass ? hostWindow.look.glassFill : Qt.rgba(1,1,1,0.09)
    border.width: hostWindow.s
    border.color: editor.activeFocus ? hostWindow.accentCol : (hostWindow.look.glass ? hostWindow.look.glassRim : "#8695ab")
    Rectangle {
        anchors.fill: parent
        visible: field.hostWindow.look.glass
        radius: parent.radius
        gradient: Gradient {
            GradientStop { position: 0.0; color: field.hostWindow.look.glassTopSheen }
            GradientStop { position: 0.40; color: field.hostWindow.look.glassMidSheen }
            GradientStop { position: 0.68; color: "transparent" }
            GradientStop { position: 1.0; color: field.hostWindow.look.glassBottomSheen }
        }
    }
    TextInput {
        id: editor
        objectName: field.objectName + "Input"
        anchors.fill: parent
        anchors.leftMargin: 9 * field.hostWindow.s
        anchors.rightMargin: 26 * field.hostWindow.s
        verticalAlignment: TextInput.AlignVCenter
        font.pixelSize: 11 * field.hostWindow.s
        color: Bridge.textColor
        clip: true
        selectByMouse: true
        maximumLength: 128
        Accessible.name: field.hint
        onTextEdited: field.edited(text)
        onAccepted: field.submitted()
        onActiveFocusChanged: Bridge.setHotspotInputActive(activeFocus)
        Component.onDestruction: if (activeFocus) Bridge.setHotspotInputActive(false)
        Text {
            anchors.fill: parent
            textFormat: Text.PlainText
            visible: !editor.text
            text: field.hint
            color: field.hintColor
            font: editor.font
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
    }
    LiveButton {
        hostWindow: field.hostWindow
        anchors.right: parent.right
        visible: editor.text.length > 0
        width: parent.height
        label: "×"
        Accessible.name: Bridge.tr.desk_clear
        color: "transparent"
        onClicked: { editor.clear(); field.edited(""); editor.forceActiveFocus() }
    }
}
