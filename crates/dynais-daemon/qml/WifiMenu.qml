import QtQuick
import QtQuick.Window

Column {
    required property var hostWindow
    id: wifiMenu
    readonly property bool editing: Bridge.wifiPasswordSsid !== ""
    width: wifiMenu.parent.width
    spacing: 8 * hostWindow.s

    Item {
        width: parent.width
        height: 26 * hostWindow.s

        Rectangle {
            id: wifiBackBtn
            width: 58 * hostWindow.s; height: 24 * hostWindow.s; radius: 12 * hostWindow.s
            color: Qt.rgba(1, 1, 1, 0.10)
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            Row {
                anchors.centerIn: parent
                spacing: 3 * hostWindow.s
                SysIcon {  hostWindow: wifiMenu.hostWindow; kind: "back"; iconColor: Bridge.textColor; width: 11 * hostWindow.s; height: 11 * hostWindow.s; anchors.verticalCenter: parent.verticalCenter }
                Text { text: Bridge.tr.back || "Geri"; color: Bridge.textColor; font.pixelSize: 10 * hostWindow.s; font.bold: true; anchors.verticalCenter: parent.verticalCenter }
            }
            MouseArea { anchors.fill: parent; onClicked: { if (wifiMenu.editing) Bridge.setWifiPasswordSsid(""); else Bridge.closeSubMenu(); } }
        }

        Text {
            anchors.centerIn: parent
            text: Bridge.wifiConnecting ? Bridge.tr.wifi_connecting : Bridge.wifiScanning ? (Bridge.tr.wifi_scanning || "Wi-Fi Taranıyor...") : (Bridge.tr.wifi_networks || "Wi-Fi Ağları")
            color: Bridge.textColor
            font.pixelSize: 11.5 * hostWindow.s
            font.bold: true
        }

        Row {
            visible: !wifiMenu.editing && !Bridge.wifiConnecting
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: 5 * hostWindow.s

            Rectangle {
                width: 48 * hostWindow.s; height: 24 * hostWindow.s; radius: 12 * hostWindow.s
                color: Qt.rgba(1, 1, 1, 0.10)
                Text { anchors.centerIn: parent; text: Bridge.tr.scan || "Tara"; color: hostWindow.accentCol; font.pixelSize: 10 * hostWindow.s; font.bold: true }
                MouseArea { anchors.fill: parent; onClicked: Bridge.scanWifi(true) }
            }

            Rectangle {
                width: 48 * hostWindow.s; height: 24 * hostWindow.s; radius: 12 * hostWindow.s
                color: Bridge.wifiOn ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.12)
                Text {
                    anchors.centerIn: parent
                    text: Bridge.wifiOn ? (Bridge.tr.on || "Açık") : (Bridge.tr.off || "Kapalı")
                    color: Bridge.wifiOn ? "#0d0e13" : Bridge.textColor
                    font.pixelSize: 10 * hostWindow.s
                    font.bold: true
                }
                MouseArea { anchors.fill: parent; onClicked: Bridge.toggleWifi() }
            }
        }
    }

    Text {
        id: wifiFeedback
        width: parent.width
        visible: Bridge.wifiError !== ""
        text: Bridge.tr[Bridge.wifiError] || ""
        color: "#fca5a5"
        wrapMode: Text.WordWrap
        font.pixelSize: 10.5 * hostWindow.s
    }

    Loader {
        id: authLoader
        width: parent.width
        active: wifiMenu.editing
        visible: active
        sourceComponent: Column {
            id: authForm
            width: parent.width
            spacing: 6 * hostWindow.s
            enabled: !Bridge.wifiConnecting
            property bool advanced: true
            Component.onCompleted: pass.focusInput()
            readonly property var network: Bridge.wifiNetworks.find(n => n.ssid === Bridge.wifiPasswordSsid)
            property string method: network?.security?.includes("802.1X") ? "peap" : "personal"
            property string inner: "mschapv2"

            function submit() {
                if (Bridge.wifiConnecting) return;
                Bridge.connectWifi(Bridge.wifiPasswordSsid, {
                    method: method, inner: inner, password: pass.value, identity: identity.value,
                    ca: ca.value, domain: domain.value, cert: cert.value, key: keyFile.value
                });
            }

            Text {
                width: parent.width
                text: Bridge.wifiPasswordSsid
                elide: Text.ElideRight
                font.bold: true
                font.pixelSize: 12 * hostWindow.s
                color: Bridge.textColor
            }
            WifiField {  hostWindow: wifiMenu.hostWindow; id: pass; label: authForm.method === "tls" ? Bridge.tr.wifi_key_password : Bridge.tr.wifi_password; secret: true; onSubmit: authForm.submit() }
            Row {
                width: parent.width
                spacing: 8 * hostWindow.s
                FormChip {  hostWindow: wifiMenu.hostWindow; label: Bridge.tr.wifi_advanced + (authForm.advanced ? " ▴" : " ▾"); onClicked: authForm.advanced = !authForm.advanced }
                FormChip {  hostWindow: wifiMenu.hostWindow; label: Bridge.tr.connect; selected: true; onClicked: authForm.submit() }
            }
            Flickable {
                width: parent.width
                // Use the form limit, independent of the animated island height.
                readonly property real availableHeight: 344 * hostWindow.s - 2 * wifiMenu.parent.anchors.margins - authLoader.y - y
                height: Math.min(contentHeight, Math.max(0, availableHeight))
                visible: authForm.advanced
                clip: true
                contentHeight: fields.implicitHeight
                boundsBehavior: Flickable.StopAtBounds
                Column {
                    id: fields
                    width: parent.width
                    spacing: 5 * hostWindow.s
                    SettingsHeading {  hostWindow: wifiMenu.hostWindow; text: Bridge.tr.wifi_method }
                    Row {
                        spacing: 5 * hostWindow.s
                        Repeater {
                            model: ["personal", "peap", "ttls", "tls"]
                            FormChip {
                                hostWindow: wifiMenu.hostWindow
                                label: modelData === "personal" ? Bridge.tr.wifi_personal : modelData.toUpperCase()
                                selected: modelData === authForm.method
                                onClicked: { authForm.method = modelData; authForm.inner = "mschapv2"; }
                            }
                        }
                    }
                    WifiField {  hostWindow: wifiMenu.hostWindow; id: identity; visible: authForm.method !== "personal"; label: Bridge.tr.wifi_identity; onSubmit: authForm.submit() }
                    WifiField {  hostWindow: wifiMenu.hostWindow; id: ca; visible: identity.visible; label: Bridge.tr.wifi_ca; filePath: true }
                    WifiField {  hostWindow: wifiMenu.hostWindow; id: domain; visible: identity.visible; label: Bridge.tr.wifi_domain }
                    WifiField {  hostWindow: wifiMenu.hostWindow; id: cert; visible: authForm.method === "tls"; label: Bridge.tr.wifi_cert; filePath: true }
                    WifiField {  hostWindow: wifiMenu.hostWindow; id: keyFile; visible: cert.visible; label: Bridge.tr.wifi_key; filePath: true }
                    SettingsHeading {  hostWindow: wifiMenu.hostWindow; visible: innerChoices.visible; text: Bridge.tr.wifi_inner }
                    Flow {
                        id: innerChoices
                        visible: authForm.method === "peap" || authForm.method === "ttls"
                        width: parent.width
                        spacing: 4 * hostWindow.s
                        Repeater {
                            model: authForm.method === "ttls" ? ["mschapv2","pap","chap","mschap","gtc"] : ["mschapv2","gtc"]
                            FormChip {  hostWindow: wifiMenu.hostWindow; label: modelData.toUpperCase(); selected: modelData === authForm.inner; onClicked: authForm.inner = modelData }
                        }
                    }
                }
            }
        }
    }

    ListView {
        width: parent.width
        visible: !wifiMenu.editing
        enabled: !Bridge.wifiConnecting
        height: Math.max(0, wifiMenu.parent.height - y)
        clip: true
        spacing: 5 * hostWindow.s
        model: Bridge.wifiNetworks

        delegate: Rectangle {
            width: ListView.view.width
            height: 32 * hostWindow.s
            radius: 9 * hostWindow.s
            color: modelData.connected ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.22) : Qt.rgba(1, 1, 1, 0.07)
            border.width: modelData.connected ? 1 : 0
            border.color: hostWindow.accentCol

            Item {
                anchors.fill: parent
                anchors.leftMargin: 10 * hostWindow.s
                anchors.rightMargin: 10 * hostWindow.s

                SysIcon {
                    hostWindow: wifiMenu.hostWindow
                    id: wnIcon
                    kind: "wifi"
                    iconColor: modelData.connected ? hostWindow.accentCol : Bridge.textColor
                    width: 13 * hostWindow.s
                    height: 13 * hostWindow.s
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                }

                MarqueeText {
                    hostWindow: wifiMenu.hostWindow
                    anchors.left: wnIcon.right
                    anchors.right: wnStatus.left
                    anchors.leftMargin: 8 * hostWindow.s
                    anchors.rightMargin: 8 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                    text: modelData.ssid
                    color: Bridge.textColor
                    fontPixelSize: 10.5 * hostWindow.s
                    fontBold: Boolean(modelData.connected)
                }

                Text {
                    id: wnStatus
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    text: modelData.connected ? ((Bridge.tr.connected || "Bağlı") + " • " + modelData.signal + "%") : (modelData.signal + "% • " + (modelData.saved ? (Bridge.tr.saved || "Kayıtlı") : modelData.security))
                    color: modelData.connected ? "#4ade80" : "#94a3b8"
                    font.pixelSize: 9.5 * hostWindow.s
                    font.bold: true
                }
            }

            MouseArea {
                anchors.fill: parent
                onClicked: {
                    var needsPass = Boolean(modelData.secured && !modelData.saved && !modelData.connected);
                    Bridge.clickWifiNetwork(modelData.ssid, Boolean(modelData.connected), needsPass);
                }
            }
        }
    }
}
