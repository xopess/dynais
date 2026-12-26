import QtQuick
import QtQuick.Window

Column {
    required property var hostWindow
    id: hotspotCol
    width: hotspotCol.parent.width
    spacing: 8 * hostWindow.s
    property bool copiedFlag: false

    Timer {
        id: hotspotCopyTimer
        interval: 1600
        onTriggered: hotspotCol.copiedFlag = false
    }

    Component.onCompleted: {
        hsSsidField.value = Bridge.hotspotSsid;
        hsPassField.value = "";
    }
    Component.onDestruction: Bridge.setHotspotInputActive(false)

    Connections {
        target: Bridge
        function onSystemChanged() {
            if (!hsSsidField.inputFocused && Bridge.hotspotSsid !== "")
                hsSsidField.value = Bridge.hotspotSsid;
        }
    }

    function submitHotspot() {
        Bridge.startHotspotWithConfig(hsSsidField.value, hsPassField.value);
        hsPassField.value = "";
    }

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
                SysIcon {  hostWindow: hotspotCol.hostWindow; kind: "back"; iconColor: Bridge.textColor; width: 11 * hostWindow.s; height: 11 * hostWindow.s; anchors.verticalCenter: parent.verticalCenter }
                Text { textFormat: Text.PlainText; text: Bridge.tr.back || "Geri"; color: Bridge.textColor; font.pixelSize: Math.round(10 * hostWindow.s); font.bold: true; anchors.verticalCenter: parent.verticalCenter }
            }
            PointerReveal { shell: hostWindow }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Bridge.closeSubMenu() }
        }

        Text {
            textFormat: Text.PlainText
            anchors.centerIn: parent
            text: Bridge.tr.hotspot || "Hotspot"
            color: Bridge.textColor
            font.pixelSize: Math.round(11 * hostWindow.s)
            font.bold: true
        }

        Rectangle {
            width: 52 * hostWindow.s; height: 24 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 12 * hostWindow.s
            color: Bridge.hotspotOn ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.12)
            opacity: Bridge.hotspotBusy ? 0.55 : 1.0
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            Text {
                textFormat: Text.PlainText
                anchors.centerIn: parent
                text: Bridge.hotspotOn ? (Bridge.tr.on || "Açık") : (Bridge.tr.off || "Kapalı")
                color: Bridge.hotspotOn ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                font.pixelSize: Math.round(10 * hostWindow.s)
                font.bold: true
            }
            PointerReveal { shell: hostWindow }
            MouseArea {
                anchors.fill: parent
                enabled: !Bridge.hotspotBusy
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    if (Bridge.hotspotOn) Bridge.stopHotspot();
                    else hotspotCol.submitHotspot();
                }
            }
        }
    }

    // Live status card
    Rectangle {
        width: parent.width
        height: 38 * hostWindow.s
        radius: hostWindow.look.win10 ? 0 : 11 * hostWindow.s
        color: Bridge.hotspotOn
            ? Qt.rgba(0.13, 0.77, 0.37, 0.14)
            : Qt.rgba(1, 1, 1, 0.06)
        border.width: 1
        border.color: Bridge.hotspotOn
            ? Qt.rgba(0.13, 0.77, 0.37, 0.42)
            : Qt.rgba(1, 1, 1, 0.08)

        Row {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: 10 * hostWindow.s
            anchors.rightMargin: 10 * hostWindow.s
            anchors.verticalCenter: parent.verticalCenter
            spacing: 9 * hostWindow.s

            Rectangle {
                width: 24 * hostWindow.s; height: 24 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 12 * hostWindow.s
                color: Bridge.hotspotOn ? "#22c55e" : Qt.rgba(1, 1, 1, 0.10)
                anchors.verticalCenter: parent.verticalCenter
                SysIcon {
                    hostWindow: hotspotCol.hostWindow
                    anchors.centerIn: parent
                    kind: "hotspot"
                    iconColor: Bridge.hotspotOn ? hostWindow.look.inkOn(parent.color) : Bridge.textColor
                    width: 13 * hostWindow.s; height: 13 * hostWindow.s
                }
            }

            Column {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - 34 * hostWindow.s
                spacing: 1 * hostWindow.s
                Text {
                    textFormat: Text.PlainText
                    width: parent.width
                    elide: Text.ElideRight
                    text: Bridge.hotspotBusy
                        ? (Bridge.tr.hotspot_starting || "Başlatılıyor...")
                        : (Bridge.hotspotOn
                            ? (Bridge.tr.hotspot_active_prefix || "Yayın aktif") + " · " + Bridge.hotspotSsid
                            : (Bridge.tr.sub_inactive || "Kapalı"))
                    color: Bridge.hotspotOn ? "#4ade80" : Bridge.textColor
                    font.pixelSize: Math.round(10 * hostWindow.s)
                    font.bold: true
                }
                Text {
                    textFormat: Text.PlainText
                    visible: !Bridge.hotspotOn && !Bridge.hotspotBusy
                    width: parent.width
                    elide: Text.ElideRight
                    text: Bridge.tr.hotspot_inactive_desc || "İnternetinizi Wi-Fi üzerinden paylaşın"
                    color: Qt.rgba(1, 1, 1, 0.60)
                    font.pixelSize: Math.round(9 * hostWindow.s)
                }
            }
        }
    }

    Text {
        textFormat: Text.PlainText
        visible: Bridge.hotspotError !== ""
        width: parent.width
        wrapMode: Text.WordWrap
        text: Bridge.tr[Bridge.hotspotError] || Bridge.hotspotError
        color: "#fca5a5"
        font.pixelSize: Math.round(10 * hostWindow.s)
    }

    WifiField {
        hostWindow: hotspotCol.hostWindow
        id: hsSsidField
        label: Bridge.tr.hotspot_ssid || "Ağ Adı"
        enabled: !Bridge.hotspotBusy
        onInputFocusedChanged: {
            Bridge.setHotspotInputActive(hsSsidField.inputFocused || hsPassField.inputFocused);
            if (hsSsidField.inputFocused) Bridge.requestWindowActivate();
        }
        onSubmit: hotspotCol.submitHotspot()
    }

    WifiField {
        hostWindow: hotspotCol.hostWindow
        id: hsPassField
        label: Bridge.tr.hotspot_pass || "Şifre"
        secret: true
        enabled: !Bridge.hotspotBusy
        onInputFocusedChanged: {
            Bridge.setHotspotInputActive(hsSsidField.inputFocused || hsPassField.inputFocused);
            if (hsPassField.inputFocused) Bridge.requestWindowActivate();
        }
        onSubmit: hotspotCol.submitHotspot()
    }

    Row {
        width: parent.width
        spacing: 6 * hostWindow.s

        Rectangle {
            readonly property bool dirty: hsSsidField.value.trim() !== Bridge.hotspotSsid || hsPassField.value !== ""
            width: hsPassField.value !== "" ? (parent.width - 6 * hostWindow.s) * 0.56 : parent.width
            height: 28 * hostWindow.s
            radius: hostWindow.look.win10 ? 0 : 9 * hostWindow.s
            color: (Bridge.hotspotOn && !dirty) ? Qt.rgba(0.94, 0.27, 0.27, 0.22) : hostWindow.accentCol
            border.width: (Bridge.hotspotOn && !dirty) ? 1 : 0
            border.color: Qt.rgba(0.94, 0.27, 0.27, 0.45)
            opacity: Bridge.hotspotBusy ? 0.55 : 1.0

            Text {
                textFormat: Text.PlainText
                anchors.centerIn: parent
                text: Bridge.hotspotBusy
                    ? (Bridge.tr.hotspot_starting || "Başlatılıyor...")
                    : (Bridge.hotspotOn
                        ? (parent.dirty ? (Bridge.tr.hotspot_apply || "Güncelle") : (Bridge.tr.hotspot_stop || "Durdur"))
                        : (Bridge.tr.hotspot_start || "Hotspot Başlat"))
                color: (Bridge.hotspotOn && !parent.dirty) ? "#fca5a5" : hostWindow.look.inkOn(hostWindow.accentCol)
                font.pixelSize: Math.round(10 * hostWindow.s)
                font.bold: true
            }
            PointerReveal { shell: hostWindow }
            MouseArea {
                anchors.fill: parent
                enabled: !Bridge.hotspotBusy
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    if (Bridge.hotspotOn && !parent.dirty) Bridge.stopHotspot();
                    else hotspotCol.submitHotspot();
                }
            }
        }

        Rectangle {
            visible: hsPassField.value !== ""
            width: (parent.width - 6 * hostWindow.s) * 0.44
            height: 28 * hostWindow.s
            radius: hostWindow.look.win10 ? 0 : 9 * hostWindow.s
            color: Qt.rgba(1, 1, 1, 0.10)

            Text {
                textFormat: Text.PlainText
                anchors.centerIn: parent
                text: hotspotCol.copiedFlag
                    ? (Bridge.tr.hotspot_copied || "Kopyalandı")
                    : (Bridge.tr.hotspot_copy_pass || "Şifreyi Kopyala")
                color: hotspotCol.copiedFlag ? "#4ade80" : Bridge.textColor
                font.pixelSize: Math.round(10 * hostWindow.s)
                font.bold: true
            }
            PointerReveal { shell: hostWindow }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    Bridge.copyText(hsPassField.value);
                    hotspotCol.copiedFlag = true;
                    hotspotCopyTimer.restart();
                }
            }
        }
    }
}
