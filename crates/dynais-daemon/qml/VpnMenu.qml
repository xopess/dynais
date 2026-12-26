import QtQuick

Column {
    id: menu
    required property var hostWindow
    readonly property real u: hostWindow.s
    spacing: 6 * u
    Component.onCompleted: Links.refreshVpn()
    DeskHeader {
        width: parent.width
        hostWindow: menu.hostWindow
        title: Bridge.tr.desk_vpn + (Links.vpnBusy ? "  …" : "")
        action: "↻"
        onClicked: if (!Links.vpnBusy) Links.refreshVpn()
    }
    Text {
        visible: Links.vpnError || (!Links.vpnBusy && !Links.tunnels.length)
        width: parent.width
        textFormat: Text.PlainText
        text: Links.vpnError ? Bridge.tr.live_error : Bridge.tr.desk_unavailable
        color: Bridge.textColor
        font.pixelSize: 12 * menu.u
        horizontalAlignment: Text.AlignHCenter
    }
    ListView {
        id: profiles
        width: menu.width
        height: Math.min(count, 4) * 45 * menu.u
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        model: Links.tunnels
        delegate: Row {
            id: row
            required property var modelData
            spacing: 6 * menu.u
            width: profiles.width
            height: 45 * menu.u
            Column {
                width: parent.width - 97 * menu.u
                LiveButton {
                    hostWindow: menu.hostWindow
                    width: parent.width
                    label: row.modelData.ts ? Bridge.tr.desk_tailscale : row.modelData.name
                    highlighted: row.modelData.id === Links.vpn
                    Accessible.name: Bridge.tr.desk_choose + " " + label
                    onClicked: Links.chooseVpn(row.modelData.id)
                }
                Text {
                    width: parent.width
                    text: (row.modelData.ts ? "" : (row.modelData.type === "wireguard" ? Bridge.tr.desk_wireguard : Bridge.tr.desk_vpn) + "  ·  " + String(row.modelData.uuid || "").slice(-8)) +
                        (row.modelData.active ? "   " + (row.modelData.ip || Bridge.tr.connected) : "")
                    textFormat: Text.PlainText
                    font.pixelSize: 10 * menu.u
                    color: Bridge.textColor
                    elide: Text.ElideRight
                }
            }
            LiveButton {
                width: 91 * menu.u
                hostWindow: menu.hostWindow
                label: row.modelData.active ? Bridge.tr.desk_disconnect : Bridge.tr.connect
                enabled: !Links.vpnBusy && row.modelData.usable && !(row.modelData.ts && Links.readOnly)
                onClicked: Links.toggleVpn(row.modelData.id)
            }
        }
    }
    Text {
        visible: exits.visible
        text: Bridge.tr.desk_exit
        textFormat: Text.PlainText
        font.pixelSize: 11 * menu.u
        color: Bridge.textColor
    }
    ListView {
        id: exits
        width: parent.width
        height: Math.min(count, 3) * 31 * menu.u
        visible: Links.exits.length > 0 || !!Links.exitNode
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        model: [{id:"", name:Bridge.tr.off, online:true}].concat(Links.exits)
        delegate: LiveButton {
            required property var modelData
            width: exits.width
            height: 30 * menu.u
            hostWindow: menu.hostWindow
            label: modelData.name
            highlighted: modelData.id === Links.exitNode
            enabled: modelData.online && !Links.vpnBusy && !Links.readOnly
            onClicked: Links.chooseExit(modelData.id)
        }
    }
}
