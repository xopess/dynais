import QtQuick
import QtQuick.Window

Column {
    required property var hostWindow
    id: viewRoot
    spacing: 8 * hostWindow.s


    Item {
        width: parent.width
        height: 24 * hostWindow.s

        Row {
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            spacing: 6 * hostWindow.s

            SysIcon {
                hostWindow: viewRoot.hostWindow
                kind: "bell"
                iconColor: hostWindow.accentCol
                width: 13 * hostWindow.s
                height: 13 * hostWindow.s
                anchors.verticalCenter: parent.verticalCenter
            }

            Text {
                textFormat: Text.PlainText
                text: (Bridge.tr.notifications_title || "Bildirimler") + " (" + Bridge.notifHistory.length + ")"
                color: Bridge.textColor
                font.pixelSize: 11 * hostWindow.s
                font.bold: true
                anchors.verticalCenter: parent.verticalCenter
            }
        }

        Row {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: 5 * hostWindow.s

            Rectangle {
                width: 22 * hostWindow.s
                height: 22 * hostWindow.s
                radius: hostWindow.look.win10 ? 0 : 11 * hostWindow.s
                color: hostWindow.notifMutedOpen
                    ? hostWindow.accentCol
                    : (mutedBtnMouse.containsMouse ? Qt.rgba(1, 1, 1, 0.18) : Qt.rgba(1, 1, 1, 0.10))
                visible: Bridge.mutedNotifApps.length > 0 || hostWindow.notifMutedOpen

                SysIcon {
                    hostWindow: viewRoot.hostWindow
                    anchors.centerIn: parent
                    kind: "mute"
                    iconColor: hostWindow.notifMutedOpen ? hostWindow.look.inkOn(hostWindow.accentCol) : hostWindow.accentCol
                    width: 11 * hostWindow.s
                    height: 11 * hostWindow.s
                }

                MouseArea {
                    id: mutedBtnMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: {
                        hostWindow.ctxNotifId = -1;
                        hostWindow.notifMutedOpen = !hostWindow.notifMutedOpen;
                    }
                }
            }

            Rectangle {
                width: 60 * hostWindow.s
                height: 22 * hostWindow.s
                radius: hostWindow.look.win10 ? 0 : 11 * hostWindow.s
                color: clearAllMouse.containsMouse ? Qt.rgba(239/255, 68/255, 68/255, 0.28) : Qt.rgba(1, 1, 1, 0.10)
                visible: Bridge.notifHistory.length > 0

                Text {
                    textFormat: Text.PlainText
                    anchors.centerIn: parent
                    text: Bridge.tr.clear_all || "Temizle"
                    color: clearAllMouse.containsMouse ? "#f87171" : Bridge.textColor
                    font.pixelSize: 9.5 * hostWindow.s
                    font.bold: true
                }

                MouseArea {
                    id: clearAllMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: {
                        hostWindow.ctxNotifId = -1;
                        Bridge.clearNotifications();
                    }
                }
            }
        }
    }

    // Muted / Blocked Apps Management Drawer
    Loader {
        width: parent.width
        visible: active
        asynchronous: false
        active: hostWindow.notifMutedOpen && Bridge.mutedNotifApps.length > 0
        sourceComponent: Rectangle {
            height: Math.min(130, Bridge.mutedNotifApps.length * 28 + 30) * hostWindow.s
            radius: hostWindow.look.win10 ? 0 : 10 * hostWindow.s
            color: Qt.rgba(1, 1, 1, 0.08)
            border.width: 1
            border.color: Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.38)
            clip: true

            Column {
                anchors.fill: parent
                anchors.margins: 6 * hostWindow.s
                spacing: 4 * hostWindow.s

                Item {
                    width: parent.width
                    height: 18 * hostWindow.s

                    Text {
                        textFormat: Text.PlainText
                        anchors.left: parent.left
                        anchors.leftMargin: 4 * hostWindow.s
                        anchors.verticalCenter: parent.verticalCenter
                        text: Bridge.tr.notif_muted_apps || "Susturulan / Kapatılan Uygulamalar"
                        color: hostWindow.accentCol
                        font.pixelSize: 9.2 * hostWindow.s
                        font.bold: true
                    }

                    Rectangle {
                        width: 16 * hostWindow.s
                        height: 16 * hostWindow.s
                        radius: hostWindow.look.win10 ? 0 : 8 * hostWindow.s
                        color: Qt.rgba(1, 1, 1, 0.12)
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        SysIcon {
                            hostWindow: viewRoot.hostWindow
                            anchors.centerIn: parent
                            kind: "close"
                            iconColor: Bridge.textColor
                            width: 8.5 * hostWindow.s
                            height: 8.5 * hostWindow.s
                        }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: hostWindow.notifMutedOpen = false
                        }
                    }
                }

                PageListView {
                    hostWindow: viewRoot.hostWindow
                    scrollKey: "muted"
                    width: parent.width
                    height: parent.height - 22 * hostWindow.s
                    clip: true
                    spacing: 3 * hostWindow.s
                    model: Bridge.mutedNotifApps

                    delegate: Rectangle {
                        width: ListView.view.width
                        height: 24 * hostWindow.s
                        radius: hostWindow.look.win10 ? 0 : 6 * hostWindow.s
                        color: Qt.rgba(1, 1, 1, 0.05)

                        Text {
                            textFormat: Text.PlainText
                            anchors.left: parent.left
                            anchors.right: unmuteBtn.left
                            anchors.leftMargin: 8 * hostWindow.s
                            anchors.rightMargin: 6 * hostWindow.s
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData.name + "  •  " + (modelData.mode === "blocked" ? (Bridge.tr.notif_status_blocked || "Kapalı") : (Bridge.tr.notif_status_silent || "Sessiz"))
                            color: Bridge.textColor
                            font.pixelSize: 9 * hostWindow.s
                            elide: Text.ElideRight
                        }

                        Rectangle {
                            id: unmuteBtn
                            width: unmuteTxt.implicitWidth + 12 * hostWindow.s
                            height: 18 * hostWindow.s
                            radius: hostWindow.look.win10 ? 0 : 9 * hostWindow.s
                            anchors.right: parent.right
                            anchors.rightMargin: 5 * hostWindow.s
                            anchors.verticalCenter: parent.verticalCenter
                            color: unmuteMouse.containsMouse
                                ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.32)
                                : Qt.rgba(1, 1, 1, 0.12)

                            Text {
                                textFormat: Text.PlainText
                                id: unmuteTxt
                                anchors.centerIn: parent
                                text: Bridge.tr.notif_unmute_app || "Bildirimleri Yeniden Aç"
                                color: hostWindow.accentCol
                                font.pixelSize: 8.2 * hostWindow.s
                                font.bold: true
                            }

                            MouseArea {
                                id: unmuteMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                onClicked: {
                                    Bridge.setAppNotifRule(modelData.key, modelData.name, modelData.iconUrl, "normal");
                                    if (Bridge.mutedNotifApps.length === 0) {
                                        hostWindow.notifMutedOpen = false;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Android-style Long-Press / Right-Click Notification App Mute / Block Menu
    Loader {
        width: parent.width
        visible: active
        asynchronous: false
        active: hostWindow.ctxNotifId >= 0
        sourceComponent: Rectangle {
            height: 114 * hostWindow.s
            radius: hostWindow.look.win10 ? 0 : 10 * hostWindow.s
            color: Qt.rgba(1, 1, 1, 0.09)
            border.width: 1
            border.color: Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.42)
            clip: true

            Column {
                anchors.fill: parent
                anchors.margins: 6 * hostWindow.s
                spacing: 4 * hostWindow.s

                Item {
                    width: parent.width
                    height: 18 * hostWindow.s

                    Row {
                        anchors.left: parent.left
                        anchors.leftMargin: 4 * hostWindow.s
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 6 * hostWindow.s

                        Image {
                            width: 13 * hostWindow.s
                            height: 13 * hostWindow.s
                            source: hostWindow.ctxNotifIconUrl
                            asynchronous: true
                            sourceSize: Qt.size(Math.max(1, Math.ceil(width * Screen.devicePixelRatio)),
                                                Math.max(1, Math.ceil(height * Screen.devicePixelRatio)))
                            cache: false
                            fillMode: Image.PreserveAspectFit
                            smooth: true
                            anchors.verticalCenter: parent.verticalCenter
                            visible: status === Image.Ready && hostWindow.ctxNotifIconUrl !== ""
                        }

                        Text {
                            textFormat: Text.PlainText
                            text: hostWindow.ctxNotifAppName + " — " + (Bridge.tr.notifications_title || "Bildirimler")
                            color: hostWindow.accentCol
                            font.pixelSize: 9.5 * hostWindow.s
                            font.bold: true
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }

                    Rectangle {
                        width: 16 * hostWindow.s
                        height: 16 * hostWindow.s
                        radius: hostWindow.look.win10 ? 0 : 8 * hostWindow.s
                        color: Qt.rgba(1, 1, 1, 0.14)
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        SysIcon {
                            hostWindow: viewRoot.hostWindow
                            anchors.centerIn: parent
                            kind: "close"
                            iconColor: Bridge.textColor
                            width: 8.5 * hostWindow.s
                            height: 8.5 * hostWindow.s
                        }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: hostWindow.ctxNotifId = -1
                        }
                    }
                }

                LiveButton {
                    objectName: "muteHour"
                    hostWindow: viewRoot.hostWindow
                    width: parent.width
                    height: 24 * hostWindow.s
                    label: Bridge.tr.quiet_hour
                    onClicked: {
                        Bridge.setAppNotifRule(hostWindow.ctxNotifAppKey,hostWindow.ctxNotifAppName,hostWindow.ctxNotifIconUrl,"hour")
                        hostWindow.ctxNotifId = -1
                    }
                }
                Rectangle {
                    width: parent.width
                    height: 24 * hostWindow.s
                    radius: hostWindow.look.win10 ? 0 : 7 * hostWindow.s
                    color: muteSilentMouse.containsMouse
                        ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.26)
                        : Qt.rgba(1, 1, 1, 0.06)

                    Text {
                        textFormat: Text.PlainText
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.leftMargin: 9 * hostWindow.s
                        anchors.rightMargin: 9 * hostWindow.s
                        anchors.verticalCenter: parent.verticalCenter
                        text: Bridge.tr.notif_mute_silent || "Sessize Al (Adada Gösterme)"
                        color: Bridge.textColor
                        font.pixelSize: 9.3 * hostWindow.s
                        font.bold: muteSilentMouse.containsMouse
                        elide: Text.ElideRight
                    }

                    MouseArea {
                        id: muteSilentMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: {
                            Bridge.setAppNotifRule(hostWindow.ctxNotifAppKey, hostWindow.ctxNotifAppName, hostWindow.ctxNotifIconUrl, "silent");
                            hostWindow.ctxNotifId = -1;
                        }
                    }
                }

                Rectangle {
                    width: parent.width
                    height: 24 * hostWindow.s
                    radius: hostWindow.look.win10 ? 0 : 7 * hostWindow.s
                    color: muteBlockMouse.containsMouse
                        ? Qt.rgba(239/255, 68/255, 68/255, 0.28)
                        : Qt.rgba(1, 1, 1, 0.06)

                    Text {
                        textFormat: Text.PlainText
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.leftMargin: 9 * hostWindow.s
                        anchors.rightMargin: 9 * hostWindow.s
                        anchors.verticalCenter: parent.verticalCenter
                        text: Bridge.tr.notif_mute_block || "Uygulama Bildirimlerini Kapat"
                        color: muteBlockMouse.containsMouse ? "#f87171" : Bridge.textColor
                        font.pixelSize: 9.3 * hostWindow.s
                        font.bold: muteBlockMouse.containsMouse
                        elide: Text.ElideRight
                    }

                    MouseArea {
                        id: muteBlockMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: {
                            Bridge.setAppNotifRule(hostWindow.ctxNotifAppKey, hostWindow.ctxNotifAppName, hostWindow.ctxNotifIconUrl, "blocked");
                            hostWindow.ctxNotifId = -1;
                        }
                    }
                }
            }
        }
    }

    Item {
        width: parent.width
        height: 162 * hostWindow.s
        visible: Bridge.notifHistory.length === 0

        Column {
            anchors.centerIn: parent
            spacing: 6 * hostWindow.s

            SysIcon {
                hostWindow: viewRoot.hostWindow
                kind: "bell"
                iconColor: Qt.rgba(1, 1, 1, 0.28)
                width: 22 * hostWindow.s
                height: 22 * hostWindow.s
                anchors.horizontalCenter: parent.horizontalCenter
            }

            Text {
                textFormat: Text.PlainText
                text: Bridge.tr.no_notifications || "Bildirim yok"
                color: (Bridge.autoLight ? "#43546a" : "#94a3b8")
                font.pixelSize: 10.5 * hostWindow.s
                anchors.horizontalCenter: parent.horizontalCenter
            }
        }
    }

    PageListView {
        hostWindow: viewRoot.hostWindow
        scrollKey: "notifications"
        id: notifListView
        width: parent.width
        height: 162 * hostWindow.s
        clip: true
        spacing: 5 * hostWindow.s
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentHeight > height && !hostWindow.wheelPagingActive
        visible: Bridge.notifHistory.length > 0
        model: Bridge.notifHistory

        WheelHandler {
            target: null
            acceptedDevices: PointerDevice.AllDevices
            orientation: Qt.Vertical
            onWheel: function(event) {
                hostWindow.handleListWheel(notifListView, event);
            }
        }
        WheelHandler {
            target: null
            acceptedDevices: PointerDevice.AllDevices
            orientation: Qt.Horizontal
            onWheel: function(event) {
                hostWindow.handleListWheel(notifListView, event);
            }
        }

        delegate: Rectangle {
            id: nCardRect
            objectName: "noticeCard" + index
            property string link: Bridge.notificationLink(modelData.body || modelData.title || "")
            property bool reply: !!modelData.canReply
            property int histId: modelData.id || 0
            property var itemActions: modelData.actions || []
            property bool isCtxTarget: hostWindow.ctxNotifId === histId
            width: notifListView.width
            height: (40 + (itemActions.length ? 24 : 0) + (link ? 29 : 0) + (reply ? 31 : 0)) * hostWindow.s
            radius: hostWindow.look.win10 ? 0 : 9 * hostWindow.s
            color: isCtxTarget
                ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.22)
                : (nCardClickMouse.containsMouse ? Qt.rgba(1, 1, 1, 0.11) : Qt.rgba(1, 1, 1, 0.07))
            border.width: isCtxTarget ? 1 : 0
            border.color: hostWindow.accentCol

            MouseArea {
                id: nCardClickMouse
                anchors.fill: parent
                hoverEnabled: true
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                pressAndHoldInterval: 340
                onClicked: function(mouse) {
                    if (mouse.button === Qt.RightButton) {
                        if (hostWindow.ctxNotifId === nCardRect.histId) {
                            hostWindow.ctxNotifId = -1;
                        } else {
                            hostWindow.notifMutedOpen = false;
                            hostWindow.ctxNotifId = nCardRect.histId;
                            hostWindow.ctxNotifAppKey = String(modelData.appKey || modelData.desktopEntry || modelData.appName || modelData.title || "");
                            hostWindow.ctxNotifAppName = String(modelData.appName || modelData.title || "Uygulama");
                            hostWindow.ctxNotifIconUrl = String(modelData.iconUrl || "");
                        }
                    } else {
                        hostWindow.ctxNotifId = -1;
                        Bridge.activateHistoryNotification(modelData.id);
                    }
                }
                onPressAndHold: {
                    hostWindow.notifMutedOpen = false;
                    hostWindow.ctxNotifId = nCardRect.histId;
                    hostWindow.ctxNotifAppKey = String(modelData.appKey || modelData.desktopEntry || modelData.appName || modelData.title || "");
                    hostWindow.ctxNotifAppName = String(modelData.appName || modelData.title || "Uygulama");
                    hostWindow.ctxNotifIconUrl = String(modelData.iconUrl || "");
                }
            }

            Item {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.leftMargin: 9 * hostWindow.s
                anchors.rightMargin: 8 * hostWindow.s
                height: 40 * hostWindow.s

                Rectangle {
                    id: nHistBadge
                    width: 24 * hostWindow.s
                    height: 24 * hostWindow.s
                    radius: hostWindow.look.win10 ? 0 : 12 * hostWindow.s
                    color: Qt.rgba(1, 1, 1, 0.10)
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    clip: true

                    Image {
                        id: nHistImg
                        anchors.fill: parent
                        anchors.margins: 3 * hostWindow.s
                        source: modelData.iconUrl || ""
                        asynchronous: true
                        sourceSize: Qt.size(Math.max(1, Math.ceil(width * Screen.devicePixelRatio)),
                                            Math.max(1, Math.ceil(height * Screen.devicePixelRatio)))
                        cache: false
                        fillMode: Image.PreserveAspectFit
                        smooth: true
                        visible: (modelData.iconUrl || "") !== "" && status === Image.Ready
                    }

                    SysIcon {
                        hostWindow: viewRoot.hostWindow
                        anchors.centerIn: parent
                        kind: "bell"
                        iconColor: hostWindow.accentCol
                        width: 12 * hostWindow.s
                        height: 12 * hostWindow.s
                        visible: (modelData.iconUrl || "") === "" || nHistImg.status !== Image.Ready
                    }
                }

                Column {
                    anchors.left: nHistBadge.right
                    anchors.right: nHistDelBtn.left
                    anchors.leftMargin: 8 * hostWindow.s
                    anchors.rightMargin: 6 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 1

                    Row {
                        width: parent.width
                        spacing: 5 * hostWindow.s
                        MarqueeText {
                            hostWindow: viewRoot.hostWindow
                            text: modelData.title || ""
                            color: Bridge.textColor
                            fontPixelSize: 10 * hostWindow.s
                            fontBold: true
                            width: Math.max(20, parent.width - nTimeTxt.implicitWidth - 5 * hostWindow.s)
                        }
                        Text {
                            textFormat: Text.PlainText
                            id: nTimeTxt
                            text: (modelData.groupSize > 1 ? String(modelData.appName || "").slice(0,13) + " ×" + modelData.groupSize + "  " : "") + (modelData.time || "")
                            color: (Bridge.autoLight ? "#43546a" : "#94a3b8")
                            font.pixelSize: 8.5 * hostWindow.s
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }

                    MarqueeText {
                        hostWindow: viewRoot.hostWindow
                        width: parent.width
                        text: modelData.body || ""
                        color: (Bridge.autoLight ? "#43546a" : "#cbd5e1")
                        fontPixelSize: 9 * hostWindow.s
                    }
                }

                Rectangle {
                    id: nHistDelBtn
                    width: 18 * hostWindow.s
                    height: 18 * hostWindow.s
                    radius: hostWindow.look.win10 ? 0 : 9 * hostWindow.s
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    color: nDelMouse.containsMouse ? Qt.rgba(239/255, 68/255, 68/255, 0.30) : Qt.rgba(1, 1, 1, 0.10)

                    Text {
                        anchors.centerIn: parent
                        text: "✕"
                        color: nDelMouse.containsMouse ? "#f87171" : Bridge.textColor
                        font.pixelSize: 9 * hostWindow.s
                        font.bold: true
                    }

                    MouseArea {
                        id: nDelMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: Bridge.removeNotification(modelData.id)
                    }
                }
            }

            Column {
                anchors.top: parent.top
                anchors.topMargin: 40 * hostWindow.s
                anchors.horizontalCenter: parent.horizontalCenter
                width: parent.width - 18 * hostWindow.s
                spacing: 3 * hostWindow.s
                Row {
                    visible: !!nCardRect.link
                    width: parent.width
                    spacing: 4 * hostWindow.s
                    LiveButton {
                        hostWindow: viewRoot.hostWindow
                        width: (parent.width-parent.spacing)/2
                        height: 25 * hostWindow.s
                        label: "↗ " + (nCardRect.link.split("/")[2] || "")
                        onClicked: Bridge.openNotificationLink(nCardRect.link)
                    }
                    LiveButton {
                        objectName: "copyLink" + index
                        hostWindow: viewRoot.hostWindow
                        width: (parent.width-parent.spacing)/2
                        height: 25 * hostWindow.s
                        label: Bridge.tr.desk_copy + " · " + Bridge.tr.item_link
                        onClicked: Bridge.copyText(nCardRect.link)
                    }
                }
                Loader {
                    active: nCardRect.reply
                    width: parent.width
                    sourceComponent: Row {
                        spacing: 4 * hostWindow.s
                        ToolSearch {
                            id: message
                            objectName: "reply" + index
                            hostWindow: viewRoot.hostWindow
                            width: parent.width - send.width - parent.spacing
                            hint: Bridge.tr.quick_reply
                            input.maximumLength: 1000
                            onSubmitted: if (message.text.trim().length > 0) Bridge.replyHistory(nCardRect.histId, message.text)
                        }
                        LiveButton {
                            id: send
                            objectName: "sendReply" + index
                            hostWindow: viewRoot.hostWindow
                            width: parent.width * 0.35
                            label: Bridge.tr.quick_reply
                            enabled: message.text.trim().length > 0
                            onClicked: Bridge.replyHistory(nCardRect.histId,message.text)
                        }
                    }
                }
            }
            Row {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                anchors.leftMargin: 9 * hostWindow.s
                anchors.rightMargin: 8 * hostWindow.s
                anchors.bottomMargin: 5 * hostWindow.s
                height: 19 * hostWindow.s
                spacing: 5 * hostWindow.s
                visible: nCardRect.itemActions.length > 0

                Repeater {
                    model: nCardRect.itemActions
                    Rectangle {
                        property int hcnt: Math.max(1, nCardRect.itemActions.length)
                        width: (parent.width - (hcnt - 1) * 5 * hostWindow.s) / hcnt
                        height: 19 * hostWindow.s
                        radius: hostWindow.look.win10 ? 0 : 9.5 * hostWindow.s
                        color: hActMouse.containsMouse
                            ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.32)
                            : Qt.rgba(1, 1, 1, 0.12)
                        border.width: 1
                        border.color: Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.42)

                        MarqueeText {
                            hostWindow: viewRoot.hostWindow
                            anchors.centerIn: parent
                            width: parent.width - 8 * hostWindow.s
                            text: modelData.label || ""
                            color: Bridge.textColor
                            fontPixelSize: 8.8 * hostWindow.s
                            fontBold: true
                            horizontalAlignment: Text.AlignHCenter
                        }

                        MouseArea {
                            id: hActMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: Bridge.invokeHistoryNotificationAction(nCardRect.histId, modelData.key)
                        }
                    }
                }
            }
        }
    }
}
