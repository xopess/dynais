import QtQuick

Column {
    id: cards
    required property var hostWindow
    readonly property real u: hostWindow.s
    readonly property var device: Live.device
    property bool privacyOpen: false
    property bool overDots: false
    // Allow crossing the gap between the island and the details without latching the card.
    Timer {
        interval: 450
        running: cards.visible && Live.exposed && cards.privacyOpen && !cards.overDots &&
            !cards.hostWindow.isHovered && !panelHover.hovered
        repeat: false
        onTriggered: cards.privacyOpen = false
    }
    readonly property bool showPrivacy: Live.streams.length > 0 && privacyOpen
    function updatePrivacy() {
        if (!Live.streams.length) privacyOpen = false
        else if (hostWindow.isHovered || overDots) privacyOpen = true
    }
    Component.onCompleted: updatePrivacy()
    Connections {
        target: cards.hostWindow
        function onIsHoveredChanged() { cards.updatePrivacy() }
    }
    readonly property bool showDevice: !!device.id && !Bridge.dndOn
    readonly property bool showMute: Live.streams.some(c => c.kind === "mic" && !c.muted)
    spacing: 5 * u
    width: 292 * u
    height: implicitHeight
    HoverHandler { id: panelHover }
    Connections {
        target: Live
        function onStreamsChanged() { cards.updatePrivacy() }
    }

    PanelLoader {
        width: cards.width
        active: cards.hostWindow.hasLocalCards && cards.hostWindow.mode !== "control_center"
        visible: active
        panel: "LocalCards.qml"
        hostWindow: cards.hostWindow
        onHeightChanged: cards.hostWindow.updateMask()
    }
    PanelLoader {
        width: cards.width
        active: Live.commands.length > 0
        visible: active
        panel: "CommandCards.qml"
        hostWindow: cards.hostWindow
        onHeightChanged: cards.hostWindow.updateMask()
    }
    Timer {
        interval: 4500
        running: cards.visible && Live.exposed && !!Links.notice
        onTriggered: Links.dismissNotice()
    }
    Rectangle {
        visible: Links.showing || !!Links.notice
        width: cards.width
        height: 40 * cards.u
        radius: cards.hostWindow.look.win10 ? 0 : 14 * cards.u
        color: Bridge.bgColor
        border.color: Qt.rgba(1,1,1,0.18)
        Text {
            anchors.centerIn: parent
            width: parent.width - 28 * cards.u
            text: Links.notice ? Bridge.tr[Links.notice] : (Links.phone.name || "") + "   ·   " +
                (Links.phone.online ? Bridge.tr.connected : Bridge.tr.off) +
                (Links.phone.level >= 0 ? "   " + hostWindow.percent(Links.phone.level) : "")
            textFormat: Text.PlainText
            horizontalAlignment: Text.AlignHCenter
            elide: Text.ElideRight
            color: Bridge.textColor
            font.pixelSize: 12 * cards.u
        }
        MouseArea {
            anchors.fill: parent
            onClicked: Links.notice ? Links.dismissNotice() : Links.toggleCard()
        }
    }

    Timer {
        interval: cards.device.disk ? 9000 : 4500
        running: cards.visible && cards.showDevice && Live.exposed && !panelHover.hovered && !cards.device.busy
        repeat: false
        onTriggered: Live.deviceAction("close", cards.device.id)
        property string cardId: cards.device.id || ""
        onCardIdChanged: if (running) restart()
    }
    Rectangle {
        visible: cards.showPrivacy
        width: cards.width
        height: streams.height + 16 * cards.u
        color: Bridge.bgColor
        radius: cards.hostWindow.look.win10 ? 0 : 14 * cards.u
        border.color: Qt.rgba(1,1,1,0.18)
        ListView {
            id: streams
            anchors.centerIn: parent
            width: parent.width - 20 * cards.u
            height: Math.min(count, 4) * 30 * cards.u
            clip: true
            model: Live.streams
            delegate: Row {
                required property var modelData
                spacing: 6 * cards.u
                height: 30 * cards.u
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    color: cards.hostWindow.dotColor(parent.modelData.kind)
                    width: 7 * cards.u
                    height: width
                    radius: cards.hostWindow.look.win10 ? 0 : width / 2
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    color: Bridge.textColor
                    font.pixelSize: 11 * cards.u
                    width: streams.width - (parent.modelData.kind === "mic" ? 96 : 16) * cards.u
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: Bridge.tr["live_" + parent.modelData.kind] + "  ·  " + (parent.modelData.app || Bridge.tr.live_unknown)
                }
                LiveButton {
                    visible: parent.modelData.kind === "mic"
                    enabled: cards.showMute && !parent.modelData.muted
                    hostWindow: cards.hostWindow
                    anchors.verticalCenter: parent.verticalCenter
                    width: 72 * cards.u
                    height: 23 * cards.u
                    label: parent.modelData.muted ? Bridge.tr.silent : Bridge.tr.live_mute
                    onClicked: Live.mute(parent.modelData.token)
                }
            }
        }
    }
    Rectangle {
        id: accessory
        visible: cards.showDevice
        width: cards.width
        height: (cards.device.disk ? 80 : 46)*cards.u
        radius: cards.hostWindow.look.win10 ? 0 : 15 * cards.u
        color: Bridge.bgColor
        border.color: Qt.rgba(1,1,1,0.18)
        Component.onCompleted: if (!Bridge.reduceMotion && visible) enter.start()
        onVisibleChanged: if (visible && !Bridge.reduceMotion) enter.restart()
        NumberAnimation { id: enter; target: accessory; property: "scale"; from: 0.9; to: 1; duration: 175; easing.type: Easing.OutCubic }
        Row {
            anchors.left: parent.left
            anchors.leftMargin: 12 * cards.u
            y: 10 * cards.u
            height: 26 * cards.u
            spacing: 8 * cards.u
            SysIcon {
                hostWindow: cards.hostWindow
                anchors.verticalCenter: parent.verticalCenter
                kind: cards.device.icon || "transfer"
                iconColor: cards.hostWindow.accentCol
                width: 19 * cards.u
                height: width
            }
            Text {
                width: 196 * cards.u
                anchors.verticalCenter: parent.verticalCenter
                color: Bridge.textColor
                font.pixelSize: 12 * cards.u
                font.bold: true
                textFormat: Text.PlainText
                elide: Text.ElideMiddle
                text: cards.device.status ? Bridge.tr[cards.device.status] :
                    (cards.device.title || Bridge.tr.connected) + (cards.device.percent >= 0 ? "  ·  " + hostWindow.percent(cards.device.percent) : "")
            }
            LiveButton {
                hostWindow: cards.hostWindow
                label: "×"
                width: 27 * cards.u
                enabled: !cards.device.busy
                onClicked: Live.deviceAction("close", cards.device.id)
            }
        }
        Row {
            visible: !!cards.device.disk
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 9 * cards.u
            spacing: 6 * cards.u
            enabled: !cards.device.busy
            LiveButton {
                hostWindow: cards.hostWindow
                label: Bridge.tr.live_open
                width: 132 * cards.u
                highlighted: true
                onClicked: Live.deviceAction("open", cards.device.id)
            }
            LiveButton {
                hostWindow: cards.hostWindow
                label: Bridge.tr.live_eject
                width: 132 * cards.u
                enabled: !!cards.device.canEject
                onClicked: Live.deviceAction("eject", cards.device.id)
            }
        }
    }
}
