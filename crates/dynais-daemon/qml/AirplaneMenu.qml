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
                Text { textFormat: Text.PlainText; text: Bridge.tr.back || "Geri"; color: Bridge.textColor; font.pixelSize: Math.round(10 * hostWindow.s); font.bold: true; anchors.verticalCenter: parent.verticalCenter }
            }
            PointerReveal { shell: hostWindow }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Bridge.closeSubMenu() }
        }

        Text {
            textFormat: Text.PlainText
            anchors.centerIn: parent
            text: Bridge.tr.airplane || "Uçak Modu"
            color: Bridge.textColor
            font.pixelSize: Math.round(11 * hostWindow.s)
            font.bold: true
        }

        Rectangle {
            width: 52 * hostWindow.s; height: 24 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 12 * hostWindow.s
            color: Bridge.airplaneOn ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.12)
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            Text {
                textFormat: Text.PlainText
                anchors.centerIn: parent
                text: Bridge.airplaneOn ? (Bridge.tr.on || "Açık") : (Bridge.tr.off || "Kapalı")
                color: Bridge.airplaneOn ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                font.pixelSize: Math.round(10 * hostWindow.s)
                font.bold: true
            }
            PointerReveal { shell: hostWindow }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Bridge.toggleAirplaneMode() }
        }
    }

    Rectangle {
        width: parent.width
        height: 40 * hostWindow.s
        radius: hostWindow.look.win10 ? 0 : 12 * hostWindow.s
        color: Bridge.airplaneOn
            ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.16)
            : Qt.rgba(1, 1, 1, 0.06)
        border.width: 1
        border.color: Bridge.airplaneOn
            ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.42)
            : Qt.rgba(1, 1, 1, 0.08)

        Row {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: 11 * hostWindow.s
            anchors.rightMargin: 11 * hostWindow.s
            anchors.verticalCenter: parent.verticalCenter
            spacing: 10 * hostWindow.s

            Rectangle {
                width: 26 * hostWindow.s; height: 26 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 13 * hostWindow.s
                color: Bridge.airplaneOn ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.10)
                anchors.verticalCenter: parent.verticalCenter
                SysIcon {
                    hostWindow: viewRoot.hostWindow
                    anchors.centerIn: parent
                    kind: "airplane"
                    iconColor: Bridge.airplaneOn ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                    width: 13 * hostWindow.s; height: 13 * hostWindow.s
                }
            }

            Column {
                anchors.verticalCenter: parent.verticalCenter
                spacing: 1 * hostWindow.s
                Text {
                    textFormat: Text.PlainText
                    text: Bridge.airplaneOn
                        ? (Bridge.tr.sub_active || "Aktif")
                        : (Bridge.tr.sub_inactive || "Kapalı")
                    color: Bridge.airplaneOn ? hostWindow.accentCol : Bridge.textColor
                    font.pixelSize: Math.round(10 * hostWindow.s)
                    font.bold: true
                }
                Text {
                    textFormat: Text.PlainText
                    text: Bridge.airplaneOn
                        ? (Bridge.tr.airplane_status_on || "Tüm kablosuz bağlantılar kapalı")
                        : (Bridge.tr.airplane_status_off || "Kablosuz bağlantılar kullanılabilir")
                    color: Qt.rgba(1, 1, 1, 0.62)
                    font.pixelSize: Math.round(9 * hostWindow.s)
                }
            }
        }
    }

    Text {
        textFormat: Text.PlainText
        text: Bridge.tr.airplane_radios_title || "Kablosuz Bağlantılar"
        color: Qt.rgba(1, 1, 1, 0.65)
        font.pixelSize: Math.round(9 * hostWindow.s)
        font.bold: true
    }

    Column {
        width: parent.width
        spacing: 5 * hostWindow.s

        // Wi-Fi Radio Row
        Rectangle {
            visible: Bridge.wifiPresent
            width: parent.width
            height: 34 * hostWindow.s
            radius: hostWindow.look.win10 ? 0 : 10 * hostWindow.s
            color: Qt.rgba(1, 1, 1, 0.06)

            Row {
                anchors.left: parent.left
                anchors.leftMargin: 10 * hostWindow.s
                anchors.verticalCenter: parent.verticalCenter
                spacing: 8 * hostWindow.s
                SysIcon {
                    hostWindow: viewRoot.hostWindow
                    kind: Bridge.wifiOn ? "wifi-3" : "wifi-off"
                    iconColor: Bridge.wifiOn ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.50)
                    width: 14 * hostWindow.s; height: 14 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                }
                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    Text {
                        textFormat: Text.PlainText
                        text: Bridge.tr.wifi || "Wi-Fi"
                        color: Bridge.textColor
                        font.pixelSize: Math.round(10 * hostWindow.s)
                        font.bold: true
                    }
                    Text {
                        textFormat: Text.PlainText
                        text: Bridge.wifiOn ? (Bridge.wifiSsid !== "" ? Bridge.wifiSsid : (Bridge.tr.on || "Açık")) : (Bridge.tr.off || "Kapalı")
                        color: Qt.rgba(1, 1, 1, 0.56)
                        font.pixelSize: Math.round(8 * hostWindow.s)
                    }
                }
            }

            Rectangle {
                width: 48 * hostWindow.s; height: 22 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 11 * hostWindow.s
                anchors.right: parent.right
                anchors.rightMargin: 8 * hostWindow.s
                anchors.verticalCenter: parent.verticalCenter
                color: Bridge.wifiOn ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.12)
                Text {
                    textFormat: Text.PlainText
                    anchors.centerIn: parent
                    text: Bridge.wifiOn ? (Bridge.tr.on || "Açık") : (Bridge.tr.off || "Kapalı")
                    color: Bridge.wifiOn ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                    font.pixelSize: Math.round(9 * hostWindow.s)
                    font.bold: true
                }
                PointerReveal { shell: hostWindow }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Bridge.toggleWifi() }
            }
        }

        // Bluetooth Radio Row
        Rectangle {
            visible: Bridge.btPresent
            width: parent.width
            height: 34 * hostWindow.s
            radius: hostWindow.look.win10 ? 0 : 10 * hostWindow.s
            color: Qt.rgba(1, 1, 1, 0.06)

            Row {
                anchors.left: parent.left
                anchors.leftMargin: 10 * hostWindow.s
                anchors.verticalCenter: parent.verticalCenter
                spacing: 8 * hostWindow.s
                SysIcon {
                    hostWindow: viewRoot.hostWindow
                    kind: "bluetooth"
                    iconColor: Bridge.btOn ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.50)
                    width: 14 * hostWindow.s; height: 14 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                }
                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    Text {
                        textFormat: Text.PlainText
                        text: Bridge.tr.bluetooth || "Bluetooth"
                        color: Bridge.textColor
                        font.pixelSize: Math.round(10 * hostWindow.s)
                        font.bold: true
                    }
                    Text {
                        textFormat: Text.PlainText
                        text: Bridge.btOn
                            ? (Bridge.btConnectedCount > 0 && Bridge.btConnectedName !== "" ? Bridge.btConnectedName : (Bridge.tr.on || "Açık"))
                            : (Bridge.tr.off || "Kapalı")
                        color: Qt.rgba(1, 1, 1, 0.56)
                        font.pixelSize: Math.round(8 * hostWindow.s)
                    }
                }
            }

            Rectangle {
                width: 48 * hostWindow.s; height: 22 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 11 * hostWindow.s
                anchors.right: parent.right
                anchors.rightMargin: 8 * hostWindow.s
                anchors.verticalCenter: parent.verticalCenter
                color: Bridge.btOn ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.12)
                Text {
                    textFormat: Text.PlainText
                    anchors.centerIn: parent
                    text: Bridge.btOn ? (Bridge.tr.on || "Açık") : (Bridge.tr.off || "Kapalı")
                    color: Bridge.btOn ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                    font.pixelSize: Math.round(9 * hostWindow.s)
                    font.bold: true
                }
                PointerReveal { shell: hostWindow }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Bridge.toggleBluetooth() }
            }
        }

        // Hotspot Radio Row
        Rectangle {
            visible: Bridge.wifiPresent
            width: parent.width
            height: 34 * hostWindow.s
            radius: hostWindow.look.win10 ? 0 : 10 * hostWindow.s
            color: Qt.rgba(1, 1, 1, 0.06)

            Row {
                anchors.left: parent.left
                anchors.leftMargin: 10 * hostWindow.s
                anchors.verticalCenter: parent.verticalCenter
                spacing: 8 * hostWindow.s
                SysIcon {
                    hostWindow: viewRoot.hostWindow
                    kind: "hotspot"
                    iconColor: Bridge.hotspotOn ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.50)
                    width: 14 * hostWindow.s; height: 14 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                }
                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    Text {
                        textFormat: Text.PlainText
                        text: Bridge.tr.hotspot || "Hotspot"
                        color: Bridge.textColor
                        font.pixelSize: Math.round(10 * hostWindow.s)
                        font.bold: true
                    }
                    Text {
                        textFormat: Text.PlainText
                        text: Bridge.hotspotOn ? Bridge.hotspotSsid : (Bridge.tr.off || "Kapalı")
                        color: Qt.rgba(1, 1, 1, 0.56)
                        font.pixelSize: Math.round(8 * hostWindow.s)
                    }
                }
            }

            Rectangle {
                width: 48 * hostWindow.s; height: 22 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 11 * hostWindow.s
                anchors.right: parent.right
                anchors.rightMargin: 8 * hostWindow.s
                anchors.verticalCenter: parent.verticalCenter
                color: Bridge.hotspotOn ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.12)
                Text {
                    textFormat: Text.PlainText
                    anchors.centerIn: parent
                    text: Bridge.hotspotOn ? (Bridge.tr.on || "Açık") : (Bridge.tr.off || "Kapalı")
                    color: Bridge.hotspotOn ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                    font.pixelSize: Math.round(9 * hostWindow.s)
                    font.bold: true
                }
                PointerReveal { shell: hostWindow }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Bridge.toggleHotspot() }
            }
        }
    }
}
