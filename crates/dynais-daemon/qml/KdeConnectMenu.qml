import QtQuick

Column {
    id: menu
    required property var hostWindow
    readonly property real u: hostWindow.s
    spacing: 8 * u
    DeskHeader {
        width: parent.width
        hostWindow: menu.hostWindow
        title: (Links.phone.gs ? Bridge.tr.desk_gsconnect : Bridge.tr.desk_kdeconnect)
        busy: Links.phoneBusy
        action: Bridge.tr.refresh
        onClicked: Links.refreshPhones()
    }
    Text {
        visible: !Links.phoneBusy && (Links.phoneError || !devices.count)
        text: Links.phoneError ? Bridge.tr.live_error : Bridge.tr.desk_unavailable
        textFormat: Text.PlainText
        color: Bridge.textColor
        font.pixelSize: 12 * menu.u
    }
    ListView {
        id: devices
        width: parent.width
        height: Math.min(count, 5) * 52 * menu.u
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        model: Links.phones
        delegate: Row {
            id: device
            required property var modelData
            width: devices.width
            height: 52 * menu.u
            spacing: 6 * menu.u
            Column {
                width: parent.width - 102 * menu.u
                spacing: 3 * menu.u
                LiveButton {
                    hostWindow: menu.hostWindow
                    width: parent.width
                    label: device.modelData.name + (device.modelData.level >= 0 ? "  ·  " + hostWindow.percent(device.modelData.level) : "")
                    highlighted: device.modelData.id === Links.phone.id
                    onClicked: Links.choosePhone(device.modelData.id)
                }
                Text {
                    width: parent.width
                    text: (device.modelData.gs ? Bridge.tr.desk_gsconnect : Bridge.tr.desk_kdeconnect) +
                        "   ·   " + (device.modelData.online ? Bridge.tr.connected : Bridge.tr.off)
                    textFormat: Text.PlainText
                    color: Bridge.textColor
                    elide: Text.ElideRight
                    font.pixelSize: 10 * menu.u
                }
            }
            LiveButton {
                width: 96 * menu.u
                hostWindow: menu.hostWindow
                label: Bridge.tr.desk_ring
                enabled: !Links.phoneBusy && device.modelData.ring
                onClicked: { Links.choosePhone(device.modelData.id); Links.ring(device.modelData.id) }
            }
        }
    }
}
