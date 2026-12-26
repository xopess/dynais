import QtQuick

Row {
    id: header
    required property var hostWindow
    required property string title
    property string action: ""
    property string backMenu: ""
    property bool highlighted: false
    property bool busy: false
    signal clicked()
    readonly property real u: hostWindow.s
    spacing: 6 * u
    LiveButton {
        hostWindow: header.hostWindow
        label: Bridge.rtl ? "›" : "‹"
        Accessible.name: Bridge.tr.back
        width: 26 * header.u
        onClicked: header.backMenu ? Bridge.openSubMenu(header.backMenu) : Bridge.closeSubMenu()
    }
    Text {
        text: header.title
        textFormat: Text.PlainText
        color: Bridge.textColor
        font.pixelSize: 13 * header.u
        font.bold: true
        elide: Text.ElideRight
        width: header.width - (header.action ? 128 : 34) * header.u
        anchors.verticalCenter: parent.verticalCenter
    }
    LiveButton {
        visible: !!header.action
        hostWindow: header.hostWindow
        width: 90 * header.u
        label: header.busy ? "" : header.action
        enabled: !header.busy
        Accessible.name: header.action
        Text {
            anchors.centerIn: parent
            visible: header.busy
            text: "↻"
            color: Bridge.textColor
            font.pixelSize: 16 * header.u
            RotationAnimation on rotation {
                running: header.busy && header.visible && header.hostWindow.effectsVisible && !Bridge.reduceMotion
                duration: 900
                loops: Animation.Infinite
                from: 0
                to: 360
            }
        }
        highlighted: header.highlighted
        onClicked: header.clicked()
    }
}
