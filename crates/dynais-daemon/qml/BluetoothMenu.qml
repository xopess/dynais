import QtQuick
import QtQuick.Window

Column {
    required property var hostWindow
    id: viewRoot
    width: viewRoot.parent.width
    spacing: 8 * hostWindow.s

    Item {
        width: parent.width
        height: 26 * hostWindow.s

        Rectangle {
            width: 58 * hostWindow.s; height: 24 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 12 * hostWindow.s
            color: Qt.rgba(1, 1, 1, 0.10)
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            Row {
                anchors.centerIn: parent
                spacing: 3 * hostWindow.s
                SysIcon {  hostWindow: viewRoot.hostWindow; kind: "back"; iconColor: Bridge.textColor; width: 11 * hostWindow.s; height: 11 * hostWindow.s; anchors.verticalCenter: parent.verticalCenter }
                Text { textFormat: Text.PlainText; text: Bridge.tr.back || "Geri"; color: Bridge.textColor; font.pixelSize: 10 * hostWindow.s; font.bold: true; anchors.verticalCenter: parent.verticalCenter }
            }
            PointerReveal { shell: hostWindow }
            MouseArea { anchors.fill: parent; onClicked: Bridge.closeSubMenu() }
        }

        Text {
            textFormat: Text.PlainText
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.horizontalCenterOffset: -20 * hostWindow.s
            anchors.verticalCenter: parent.verticalCenter
            text: Bridge.btScanning ? (Bridge.tr.bt_scanning || "Taranıyor...") : (Bridge.tr.bt_title || "Bluetooth")
            color: Bridge.textColor
            font.pixelSize: 11.5 * hostWindow.s
            font.bold: true
        }

        Row {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: 4 * hostWindow.s

            // In-Island Bluetooth Settings Gear Button
            Rectangle {
                width: 24 * hostWindow.s; height: 24 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 12 * hostWindow.s
                color: hostWindow.btSettingsOpen ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.10)
                SysIcon {
                    hostWindow: viewRoot.hostWindow
                    anchors.centerIn: parent
                    kind: "settings"
                    iconColor: hostWindow.btSettingsOpen ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                    width: 12 * hostWindow.s
                    height: 12 * hostWindow.s
                }
                PointerReveal { shell: hostWindow }
                MouseArea {
                    anchors.fill: parent
                    onClicked: hostWindow.btSettingsOpen = !hostWindow.btSettingsOpen
                }
            }

            Rectangle {
                width: 44 * hostWindow.s; height: 24 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 12 * hostWindow.s
                color: Qt.rgba(1, 1, 1, 0.10)
                Text { textFormat: Text.PlainText; anchors.centerIn: parent; text: Bridge.tr.scan || "Tara"; color: hostWindow.accentCol; font.pixelSize: 10 * hostWindow.s; font.bold: true }
                PointerReveal { shell: hostWindow }
                MouseArea { anchors.fill: parent; onClicked: Bridge.scanBluetooth(true) }
            }

            Rectangle {
                width: 46 * hostWindow.s; height: 24 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 12 * hostWindow.s
                color: Bridge.btOn ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.12)
                Text {
                    textFormat: Text.PlainText
                    anchors.centerIn: parent
                    text: Bridge.btOn ? (Bridge.tr.on || "Açık") : (Bridge.tr.off || "Kapalı")
                    color: Bridge.btOn ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                    font.pixelSize: 10 * hostWindow.s
                    font.bold: true
                }
                PointerReveal { shell: hostWindow }
                MouseArea { anchors.fill: parent; onClicked: Bridge.toggleBluetooth() }
            }
        }
    }

    // Expandable Bluetooth Settings Panel inside the Bluetooth Menu
    Rectangle {
        width: parent.width
        height: 30 * hostWindow.s
        radius: hostWindow.look.win10 ? 0 : 9 * hostWindow.s
        color: Qt.rgba(1, 1, 1, 0.10)
        border.width: 1
        border.color: Qt.rgba(1, 1, 1, 0.16)
        visible: hostWindow.btSettingsOpen

        Item {
            anchors.fill: parent
            anchors.leftMargin: 10 * hostWindow.s
            anchors.rightMargin: 10 * hostWindow.s

            Text {
                textFormat: Text.PlainText
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                text: Bridge.tr.bt_hide_unnamed || "İsmi görünmeyen cihazları gizle"
                color: Bridge.textColor
                font.pixelSize: 10 * hostWindow.s
                font.bold: true
            }

            MiniSwitch {
                hostWindow: viewRoot.hostWindow
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                Accessible.name: Bridge.tr.bt_hide_unnamed
                checked: Bridge.btHideUnnamed
                onToggled: Bridge.toggleBtHideUnnamed()
            }
        }
    }

    ListView {
        width: parent.width
        height: 170 * hostWindow.s
        clip: true
        spacing: 5 * hostWindow.s
        model: Bridge.btDevices

        delegate: Rectangle {
            width: ListView.view.width
            height: 34 * hostWindow.s
            radius: hostWindow.look.win10 ? 0 : 9 * hostWindow.s
            color: modelData.connected ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.22) : Qt.rgba(1, 1, 1, 0.07)
            border.width: modelData.connected ? 1 : 0
            border.color: hostWindow.accentCol

            Item {
                anchors.fill: parent
                anchors.leftMargin: 10 * hostWindow.s
                anchors.rightMargin: 10 * hostWindow.s

                SysIcon {
                    hostWindow: viewRoot.hostWindow
                    id: btdIcon
                    kind: modelData.iconKind || "bluetooth"
                    iconColor: modelData.connected ? hostWindow.accentCol : Bridge.textColor
                    width: 14 * hostWindow.s
                    height: 14 * hostWindow.s
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                }

                MarqueeText {
                    hostWindow: viewRoot.hostWindow
                    anchors.left: btdIcon.right
                    anchors.right: btdStatus.left
                    anchors.leftMargin: 8 * hostWindow.s
                    anchors.rightMargin: 8 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                    text: modelData.name || modelData.mac || "Bluetooth"
                    color: Bridge.textColor
                    fontPixelSize: 10.5 * hostWindow.s
                    fontBold: Boolean(modelData.connected)
                }

                Text {
                    textFormat: Text.PlainText
                    id: btdStatus
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    text: modelData.connected
                        ? (((modelData.battery !== undefined && modelData.battery >= 0) ? (modelData.battery + "% • ") : "") + (Bridge.tr.bt_disconnect || "Bağlı • Kes"))
                        : (Bridge.tr.connect || "Bağlan")
                    color: modelData.connected ? "#4ade80" : hostWindow.accentCol
                    font.pixelSize: 9.5 * hostWindow.s
                    font.bold: true
                }
            }

            PointerReveal { shell: hostWindow }
            MouseArea {
                anchors.fill: parent
                onClicked: Bridge.toggleBtDevice(modelData.mac, Boolean(modelData.connected))
            }
        }
    }
}
