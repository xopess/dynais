import QtQuick
import QtQuick.Window

Column {
    required property var hostWindow
    id: wifiMenu
    property bool savedPage: false
    property string selected: ""
    property string confirmAction: ""
    function saved(open) {
        savedPage=open
        selected=""
        confirmAction=""
        if(open) Links.wifiRequest("", "list")
        else Links.clearWifi()
    }
    Component.onDestruction: Links.clearWifi()
    readonly property bool editing: Bridge.wifiPasswordSsid !== ""
    width: wifiMenu.parent.width
    spacing: 8 * hostWindow.s

    Item {
        width: parent.width
        height: 26 * hostWindow.s

        Rectangle {
            id: wifiBackBtn
            width: 58 * hostWindow.s; height: 24 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 12 * hostWindow.s
            color: Qt.rgba(1, 1, 1, 0.10)
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            Row {
                anchors.centerIn: parent
                spacing: 3 * hostWindow.s
                SysIcon {  hostWindow: wifiMenu.hostWindow; kind: "back"; iconColor: Bridge.textColor; width: 11 * hostWindow.s; height: 11 * hostWindow.s; anchors.verticalCenter: parent.verticalCenter }
                Text { textFormat: Text.PlainText; text: Bridge.tr.back || "Geri"; color: Bridge.textColor; font.pixelSize: 10 * hostWindow.s; font.bold: true; anchors.verticalCenter: parent.verticalCenter }
            }
            PointerReveal { shell: hostWindow }
            MouseArea { anchors.fill: parent; onClicked: { if(wifiMenu.savedPage) wifiMenu.saved(false); else if (wifiMenu.editing) Bridge.setWifiPasswordSsid(""); else Bridge.closeSubMenu(); } }
        }

        Text {
            textFormat: Text.PlainText
            anchors.left: wifiBackBtn.right
            anchors.right: wifiActions.visible ? wifiActions.left : parent.right
            anchors.margins: 5 * hostWindow.s
            anchors.verticalCenter: parent.verticalCenter
            horizontalAlignment: Text.AlignHCenter
            elide: Text.ElideRight
            text: Bridge.wifiConnecting ? Bridge.tr.wifi_connecting : Bridge.wifiScanning ? (Bridge.tr.wifi_scanning || "Wi-Fi Taranıyor...") : (Bridge.tr.wifi_networks || "Wi-Fi Ağları")
            color: Bridge.textColor
            font.pixelSize: 11.5 * hostWindow.s
            font.bold: true
        }

        Row {
            id: wifiActions
            visible: !wifiMenu.savedPage && Bridge.wifiPresent && !wifiMenu.editing && !Bridge.wifiConnecting
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: 5 * hostWindow.s

            Rectangle {
                width: 48 * hostWindow.s; height: 24 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 12 * hostWindow.s
                color: Qt.rgba(1, 1, 1, 0.10)
                Text { textFormat: Text.PlainText; anchors.centerIn: parent; text: Bridge.tr.scan || "Tara"; color: hostWindow.accentCol; font.pixelSize: 10 * hostWindow.s; font.bold: true }
                PointerReveal { shell: hostWindow }
                MouseArea { anchors.fill: parent; onClicked: Bridge.scanWifi(true) }
            }

            Rectangle {
                width: 48 * hostWindow.s; height: 24 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 12 * hostWindow.s
                color: Bridge.wifiOn ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.12)
                Text {
                    textFormat: Text.PlainText
                    anchors.centerIn: parent
                    text: Bridge.wifiOn ? (Bridge.tr.on || "Açık") : (Bridge.tr.off || "Kapalı")
                    color: Bridge.wifiOn ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                    font.pixelSize: 10 * hostWindow.s
                    font.bold: true
                }
                PointerReveal { shell: hostWindow }
                MouseArea { anchors.fill: parent; onClicked: Bridge.toggleWifi() }
            }
        }
    }

    Rectangle {
        objectName: "wired-row"
        visible: !wifiMenu.savedPage && !wifiMenu.editing && (Bridge.wiredAvailable || Bridge.wiredConnected)
        width: parent.width
        height: 44 * hostWindow.s
        radius: hostWindow.look.corner(11) * hostWindow.s
        color: hostWindow.look.card

        // Keep clicks on the row and a busy button off the island's back handler.
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.LeftButton | Qt.RightButton }
        SysIcon {
            id: cable
            hostWindow: wifiMenu.hostWindow
            anchors.left: parent.left
            anchors.leftMargin: 12 * hostWindow.s
            anchors.verticalCenter: parent.verticalCenter
            width: 19 * hostWindow.s
            height: width
            kind: "ethernet"
            iconColor: Bridge.textColor
        }
        Column {
            anchors.left: cable.right
            anchors.right: wiredAction.left
            anchors.margins: 9 * hostWindow.s
            anchors.verticalCenter: parent.verticalCenter
            spacing: 2 * hostWindow.s
            Text {
                textFormat: Text.PlainText
                width: parent.width
                elide: Text.ElideRight
                text: Bridge.tr.wired_connection
                color: Bridge.textColor
                font.bold: true
                font.pixelSize: 11.5 * hostWindow.s
            }
            Text {
                textFormat: Text.PlainText
                width: parent.width
                elide: Text.ElideRight
                text: Bridge.wiredConnected ? Bridge.tr.connected : Bridge.tr.off
                color: Bridge.textColor
                opacity: 0.82
                font.pixelSize: 10 * hostWindow.s
            }
        }
        LiveButton {
            id: wiredAction
            objectName: "wired-action"
            hitMask: QtObject {
                function contains(p: point): bool { return wiredAction.hostWindow.look.insideSurface(wiredAction, p) }
            }
            hostWindow: wifiMenu.hostWindow
            anchors.right: parent.right
            anchors.rightMargin: 9 * hostWindow.s
            anchors.verticalCenter: parent.verticalCenter
            width: 106 * hostWindow.s
            radius: Math.min(height / 2, hostWindow.look.corner(10) * hostWindow.s)
            label: Bridge.wiredBusy ? "…" : Bridge.wiredConnected ? Bridge.tr.desk_disconnect : Bridge.tr.connect
            enabled: !Bridge.wiredBusy && !Bridge.wifiConnecting
            activeFocusOnTab: true
            border.width: activeFocus ? hostWindow.s : 0
            border.color: hostWindow.accentCol
            Keys.onSpacePressed: clicked()
            Keys.onReturnPressed: clicked()
            onClicked: if (enabled) Bridge.setWiredConnected(!Bridge.wiredConnected)
        }
    }

    Text {
        textFormat: Text.PlainText
        id: wifiFeedback
        width: parent.width
        visible: !wifiMenu.savedPage && Bridge.wifiError !== ""
        text: Bridge.wifiError ? (Bridge.tr[Bridge.wifiError] || Bridge.tr.live_error) : ""
        color: "#fca5a5"
        wrapMode: Text.WordWrap
        font.pixelSize: 10.5 * hostWindow.s
    }

    LiveButton {
        hostWindow: wifiMenu.hostWindow
        objectName: "savedWifi"
        visible: !wifiMenu.editing && !wifiMenu.savedPage && !Bridge.wifiConnecting
        label: Bridge.tr.saved + " · Wi-Fi"
        width: parent.width
        onClicked: wifiMenu.saved(true)
    }
    Loader {
        width: parent.width
        active: wifiMenu.savedPage
        visible: active
        sourceComponent: Column {
            id: savedNetworks
            width: parent.width
            spacing: 5 * hostWindow.s
            readonly property var current: Links.savedWifi.find(n=>n.id===wifiMenu.selected)
            readonly property bool showingCode: !!Links.wifiCode
            Text {
                visible: !!text
                width: parent.width
                color: Links.wifiFailed ? "#fdadad" : Bridge.textColor
                textFormat: Text.PlainText
                font.pixelSize: 11 * hostWindow.s
                text: Links.wifiBusy ? Bridge.tr.scanning : Links.wifiFailed ? Bridge.tr.live_error : !Links.savedWifi.length ? Bridge.tr.wifi_empty : ""
            }
            ListView {
                visible: !savedNetworks.showingCode && !wifiMenu.confirmAction
                width: parent.width
                clip: true
                height: Math.min(contentHeight,214 * hostWindow.s)
                spacing: 4 * hostWindow.s
                model: Links.savedWifi
                delegate: Rectangle {
                    required property var modelData
                    required property int index
                    width: ListView.view.width
                    height: row.implicitHeight + 12 * hostWindow.s
                    color: hostWindow.look.card
                    radius: hostWindow.look.corner(8)*hostWindow.s
                    Column {
                        id: row
                        anchors.centerIn: parent
                        width: parent.width - 16 * hostWindow.s
                        spacing: 4 * hostWindow.s
                        Text {
                            textFormat: Text.PlainText
                            text: modelData.ssid + (modelData.name===modelData.ssid ? "" : " · "+modelData.name)
                            elide: Text.ElideRight
                            width: parent.width
                            color: Bridge.textColor
                            font.bold: true
                            font.pixelSize: 11 * hostWindow.s
                        }
                        Text {
                            textFormat: Text.PlainText
                            text: modelData.details || ""
                            visible: !!text
                            width: parent.width
                            wrapMode: Text.WrapAnywhere
                            color: Bridge.textColor
                            font.pixelSize: 10 * hostWindow.s
                        }
                        Row {
                            width: parent.width
                            enabled: !Links.wifiBusy && Live.lockKnown && Live.exposed
                            spacing: 4 * hostWindow.s
                            LiveButton {
                                objectName: "forgetWifi"+index
                                hostWindow: wifiMenu.hostWindow
                                label: Bridge.tr.forget_wifi
                                width: parent.width*0.39
                                onClicked: {wifiMenu.selected=modelData.id;wifiMenu.confirmAction="forget"}
                            }
                            LiveButton {
                                objectName: "shareWifi"+index
                                hostWindow: wifiMenu.hostWindow
                                visible: !!modelData.share
                                label: Bridge.tr.share_wifi
                                width: parent.width*0.61-parent.spacing
                                onClicked: {wifiMenu.selected=modelData.id;wifiMenu.confirmAction="share"}
                            }
                        }
                    }
                }
            }
            Text {
                width: parent.width
                visible: !!wifiMenu.confirmAction && !!savedNetworks.current
                text: (wifiMenu.confirmAction==="share" ? Bridge.tr.share_wifi : Bridge.tr.forget_wifi) + " · " +
                      (savedNetworks.current?.ssid || "") + " (" + (savedNetworks.current?.name || "") + ")"
                textFormat: Text.PlainText
                color: Bridge.textColor
                wrapMode: Text.WrapAnywhere
                font.pixelSize: 11 * hostWindow.s
            }
            Row {
                width: parent.width
                visible: !!wifiMenu.confirmAction
                spacing: 5*hostWindow.s
                LiveButton {
                    hostWindow: wifiMenu.hostWindow
                    objectName: "cancelWireless"
                    width: (parent.width-parent.spacing)/2
                    label: Bridge.tr.btn_cancel
                    onClicked: wifiMenu.confirmAction=""
                }
                LiveButton {
                    hostWindow: wifiMenu.hostWindow
                    objectName: "approveWireless"
                    width: (parent.width-parent.spacing)/2
                    label: Bridge.tr.slash_confirm
                    enabled: Live.exposed && Live.lockKnown && !Links.wifiBusy && !!savedNetworks.current
                    onClicked: {Links.wifiRequest(wifiMenu.selected,wifiMenu.confirmAction);wifiMenu.confirmAction=""}
                }
            }
            Loader {
                active: savedNetworks.showingCode && Live.exposed
                visible: active
                anchors.horizontalCenter: parent.horizontalCenter
                sourceComponent: Canvas {
                    width: Math.floor(190*hostWindow.s)
                    height: width
                    objectName: "wirelessCode"
                    onPaint: {
                        const bits=Links.wifiCode
                        const n=Math.sqrt(bits.length)
                        if(!n) return
                        const step=Math.floor(width/(n+8)), offset=Math.floor((width-step*n)/2)
                        const ctx=getContext("2d")
                        ctx.fillStyle="white"
                        ctx.fillRect(0,0,width,height)
                        ctx.fillStyle="black"
                        for(let i=0;i<bits.length;i++)
                            if(bits[i]==="1") ctx.fillRect(offset+i%n*step,offset+Math.floor(i/n)*step,step,step)
                    }
                }
            }
            LiveButton {
                hostWindow: wifiMenu.hostWindow
                objectName: "hideWireless"
                width: parent.width
                visible: savedNetworks.showingCode || (!Links.savedWifi.length && !Links.wifiBusy)
                label: savedNetworks.showingCode ? "×  ·  30 s" : Bridge.tr.saved
                onClicked: { Links.clearWifi();wifiMenu.saved(true) }
            }
        }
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
                textFormat: Text.PlainText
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

    Text {
        textFormat: Text.PlainText
        visible: !wifiMenu.savedPage && Bridge.wifiPresent && !wifiMenu.editing && !Bridge.wifiNetworks.length && !Bridge.wifiError
        width: parent.width
        height: Math.max(36 * hostWindow.s, implicitHeight)
        text: !Bridge.wifiOn ? Bridge.tr.off : Bridge.wifiScanning ? Bridge.tr.wifi_scanning : Bridge.tr.wifi_empty
        font.pixelSize: 12 * hostWindow.s
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.Wrap
        color: Bridge.textColor
    }
    ListView {
        width: parent.width
        visible: !wifiMenu.savedPage && Bridge.wifiPresent && !wifiMenu.editing && count > 0
        enabled: !Bridge.wifiConnecting
        height: Math.min(168 * hostWindow.s, count * 32 * hostWindow.s + Math.max(0, count - 1) * spacing)
        clip: true
        spacing: 5 * hostWindow.s
        model: Bridge.wifiNetworks

        delegate: Rectangle {
            width: ListView.view.width
            height: 32 * hostWindow.s
            radius: hostWindow.look.win10 ? 0 : 9 * hostWindow.s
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
                    textFormat: Text.PlainText
                    id: wnStatus
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    text: modelData.connected ? ((Bridge.tr.connected || "Bağlı") + " • " + hostWindow.percent(modelData.signal)) : (hostWindow.percent(modelData.signal) + " • " + (modelData.saved ? (Bridge.tr.saved || "Kayıtlı") : modelData.security))
                    color: modelData.connected ? "#4ade80" : (Bridge.autoLight ? "#43546a" : "#94a3b8")
                    font.pixelSize: 9.5 * hostWindow.s
                    font.bold: true
                }
            }

            PointerReveal { shell: hostWindow }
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
