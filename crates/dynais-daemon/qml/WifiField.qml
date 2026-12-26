import QtQuick
import QtQuick.Window

Rectangle {
    required property var hostWindow
    id: field
    property string label
    property alias value: input.text
    readonly property alias inputFocused: input.activeFocus
    property bool secret: false
    property bool revealed: false
    property bool filePath: false
    function focusInput() { input.forceActiveFocus(); }
    signal submit()
    width: parent.width
    height: 26 * hostWindow.s
    radius: hostWindow.look.win10 ? 0 : 6 * hostWindow.s
    color: Qt.rgba(1, 1, 1, 0.08)
    Text {
        textFormat: Text.PlainText
        id: caption
        x: 6 * hostWindow.s
        width: 98 * hostWindow.s
        anchors.verticalCenter: parent.verticalCenter
        text: field.label
        color: Bridge.textColor
        font.pixelSize: 10 * hostWindow.s
    }
    TextInput {
        id: input
        anchors.left: caption.right
        anchors.right: field.secret ? eyeToggle.left : browse.left
        anchors.rightMargin: 5 * hostWindow.s
        anchors.verticalCenter: parent.verticalCenter
        color: Bridge.textColor
        clip: true
        selectByMouse: true
        activeFocusOnTab: true
        echoMode: (field.secret && !field.revealed) ? TextInput.Password : TextInput.Normal
        font.pixelSize: 11 * hostWindow.s
        onAccepted: field.submit()
    }
    Rectangle {
        id: eyeToggle
        visible: field.secret
        width: visible ? 24 * hostWindow.s : 0
        height: 22 * hostWindow.s
        radius: hostWindow.look.win10 ? 0 : 5 * hostWindow.s
        anchors.right: browse.left
        anchors.rightMargin: visible ? 2 * hostWindow.s : 0
        anchors.verticalCenter: parent.verticalCenter
        color: eyeMouse.containsMouse ? Qt.rgba(1, 1, 1, 0.14) : "transparent"
        SysIcon {
            hostWindow: field.hostWindow
            anchors.centerIn: parent
            kind: field.revealed ? "eye-off" : "eye"
            iconColor: field.revealed ? hostWindow.accentCol : Bridge.textColor
            opacity: field.revealed ? 1.0 : 0.72
            width: 13 * hostWindow.s
            height: 13 * hostWindow.s
        }
        MouseArea {
            id: eyeMouse
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: {
                field.revealed = !field.revealed;
                input.forceActiveFocus();
            }
        }
    }
    FormChip {
        hostWindow: field.hostWindow
        id: browse
        visible: field.filePath
        width: visible ? implicitWidth : 0
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        label: "…"
        onClicked: localFile.pick("",false)
    }
    LocalFileLoader {
        id: localFile
        onChosen: function(url) {
            if (url.toString().startsWith("file:///"))
                field.value = decodeURIComponent(url.toString().slice(7))
        }
        onFailed: input.forceActiveFocus()
    }
}
