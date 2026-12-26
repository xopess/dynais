import QtQuick

Item {
    id: card
    required property var hostWindow
    readonly property bool expanded: hostWindow.mode === "media_expanded"
    SysIcon {
        hostWindow: card.hostWindow
        anchors.left: parent.left
        anchors.leftMargin: 12 * hostWindow.s
        anchors.verticalCenter: parent.verticalCenter
        width: 15 * hostWindow.s
        height: width
        kind: "clock"
        iconColor: hostWindow.accentCol
    }
    TimeReadout {
        hostWindow: card.hostWindow
        modeIndex: Math.max(0, hostWindow.timerIndex)
        anchors.centerIn: parent
        anchors.verticalCenterOffset: parent.expanded ? 9 * hostWindow.s : 0
        width: parent.width - 56 * hostWindow.s
        height: parent.height * 0.83
        font.pixelSize: (parent.expanded ? 27 : 14) * hostWindow.s
    }
    Text {
        textFormat: Text.PlainText
        visible: parent.expanded
        anchors.top: parent.top
        anchors.topMargin: 11 * hostWindow.s
        anchors.horizontalCenter: parent.horizontalCenter
        text: Bridge.tr[Bridge.primaryTaskKind] || ""
        color: hostWindow.accentCol
        font.pixelSize: 11 * hostWindow.s
    }
    MouseArea {
        anchors.fill: parent
        onClicked: Bridge.timerAction("open",0)
    }
}
