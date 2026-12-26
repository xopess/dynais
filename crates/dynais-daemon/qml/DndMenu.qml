import QtQuick
import QtQuick.Window

Column {
    required property var hostWindow
    id: dndMenuCol
    width: dndMenuCol.parent.width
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
                SysIcon {  hostWindow: dndMenuCol.hostWindow; kind: "back"; iconColor: Bridge.textColor; width: 11 * hostWindow.s; height: 11 * hostWindow.s; anchors.verticalCenter: parent.verticalCenter }
                Text { textFormat: Text.PlainText; text: Bridge.tr.back || "Geri"; color: Bridge.textColor; font.pixelSize: Math.round(10 * hostWindow.s); font.bold: true; anchors.verticalCenter: parent.verticalCenter }
            }
            PointerReveal { shell: hostWindow }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Bridge.closeSubMenu() }
        }

        Text {
            textFormat: Text.PlainText
            anchors.centerIn: parent
            text: Bridge.tr.dnd || "Rahatsız Etme"
            color: Bridge.textColor
            font.pixelSize: Math.round(11 * hostWindow.s)
            font.bold: true
        }

        Rectangle {
            width: 52 * hostWindow.s; height: 24 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 12 * hostWindow.s
            color: Bridge.dndOn ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.12)
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            Text {
                textFormat: Text.PlainText
                anchors.centerIn: parent
                text: Bridge.dndOn ? (Bridge.tr.on || "Açık") : (Bridge.tr.off || "Kapalı")
                color: Bridge.dndOn ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                font.pixelSize: Math.round(10 * hostWindow.s)
                font.bold: true
            }
            PointerReveal { shell: hostWindow }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Bridge.toggleDnd() }
        }
    }

    // Live DND status card
    Rectangle {
        width: parent.width
        height: 42 * hostWindow.s
        radius: hostWindow.look.win10 ? 0 : 12 * hostWindow.s
        color: Bridge.dndOn
            ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.16)
            : Qt.rgba(1, 1, 1, 0.06)
        border.width: 1
        border.color: Bridge.dndOn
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
                color: Bridge.dndOn ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.10)
                anchors.verticalCenter: parent.verticalCenter
                SysIcon {
                    hostWindow: dndMenuCol.hostWindow
                    anchors.centerIn: parent
                    kind: "dnd"
                    iconColor: Bridge.dndOn ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                    width: 13 * hostWindow.s; height: 13 * hostWindow.s
                }
            }

            Column {
                anchors.verticalCenter: parent.verticalCenter
                spacing: 1 * hostWindow.s
                Text {
                    textFormat: Text.PlainText
                    text: Bridge.dndOn
                        ? (Bridge.dndRemainingMin > 0
                            ? (Bridge.tr.sub_active || "Aktif") + " · " + Bridge.dndRemainingMin + " " + (Bridge.tr.sub_remaining_min || "dk kaldı")
                            : (Bridge.tr.sub_active || "Aktif") + " · " + (Bridge.tr.sub_indefinite || "Süresiz"))
                        : (Bridge.tr.sub_inactive || "Kapalı")
                    color: Bridge.dndOn ? hostWindow.accentCol : Bridge.textColor
                    font.pixelSize: Math.round(10 * hostWindow.s)
                    font.bold: true
                }
                Text {
                    textFormat: Text.PlainText
                    text: Bridge.dndOn
                        ? (Bridge.tr.dnd_status_on || "Yalnızca bildirim ışığı yanar")
                        : (Bridge.tr.dnd_status_off || "Bildirimler normal görünür")
                    color: Qt.rgba(1, 1, 1, 0.62)
                    font.pixelSize: Math.round(9 * hostWindow.s)
                }
            }
        }
    }

    // Duration presets
    Text {
        textFormat: Text.PlainText
        text: Bridge.tr.sub_duration || "Süre"
        color: Qt.rgba(1, 1, 1, 0.65)
        font.pixelSize: Math.round(9 * hostWindow.s)
        font.bold: true
    }

    Row {
        width: parent.width
        spacing: 5 * hostWindow.s

        Repeater {
            model: [
                { m: 0, lbl: Bridge.tr.sub_indefinite || "Süresiz" },
                { m: 15, lbl: "15 " + (Bridge.tr.unit_min || "dk") },
                { m: 30, lbl: "30 " + (Bridge.tr.unit_min || "dk") },
                { m: 60, lbl: "1 " + (Bridge.tr.unit_hr || "sa") },
                { m: 120, lbl: "2 " + (Bridge.tr.unit_hr || "sa") }
            ]
            Rectangle {
                readonly property bool sel: Bridge.dndOn && (modelData.m === 0 ? Bridge.dndRemainingMin === 0 : Bridge.dndRemainingMin === modelData.m)
                width: (parent.width - 20 * hostWindow.s) / 5
                height: 25 * hostWindow.s
                radius: hostWindow.look.win10 ? 0 : 8 * hostWindow.s
                color: sel ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.08)
                border.width: sel ? 0 : 1
                border.color: Qt.rgba(1, 1, 1, 0.10)

                Text {
                    textFormat: Text.PlainText
                    anchors.centerIn: parent
                    text: modelData.lbl
                    color: sel ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                    font.pixelSize: Math.round(9 * hostWindow.s)
                    font.bold: true
                }
                PointerReveal { shell: hostWindow }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Bridge.setDndTimer(modelData.m)
                }
            }
        }
    }

    // Notification Light selector
    Item {
        width: parent.width
        height: 18 * hostWindow.s
        Text {
            textFormat: Text.PlainText
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            text: Bridge.tr.dnd_fx_card_title || "Bildirim Işığı"
            color: Qt.rgba(1, 1, 1, 0.65)
            font.pixelSize: Math.round(9 * hostWindow.s)
            font.bold: true
        }
        Rectangle {
            visible: Bridge.dndGlowEffect !== "none"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            width: prevLbl.implicitWidth + 14 * hostWindow.s
            height: 18 * hostWindow.s
            radius: hostWindow.look.win10 ? 0 : 9 * hostWindow.s
            color: Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.18)
            Text {
                textFormat: Text.PlainText
                id: prevLbl
                anchors.centerIn: parent
                text: Bridge.tr.dnd_preview_short || "Önizle"
                color: hostWindow.accentCol
                font.pixelSize: Math.round(9 * hostWindow.s)
                font.bold: true
            }
            PointerReveal { shell: hostWindow }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: Bridge.previewDndGlow()
            }
        }
    }

    Flow {
        width: parent.width
        spacing: 5 * hostWindow.s

        Repeater {
            model: [
                { k: "breathe_inner", lbl: Bridge.tr.dnd_fx_breathe_inner || "İç Nefes" },
                { k: "breathe_edge", lbl: Bridge.tr.dnd_fx_breathe_edge || "Kenar Nefes" },
                { k: "orbit", lbl: Bridge.tr.dnd_fx_orbit || "Yörünge Işığı" },
                { k: "wave_inner", lbl: Bridge.tr.dnd_fx_wave_inner || "İç Dalga" },
                { k: "shimmer_inner", lbl: Bridge.tr.dnd_fx_shimmer_inner || "İç Renk Akışı" },
                { k: "shimmer_edge", lbl: Bridge.tr.dnd_fx_shimmer_edge || "Kenar Renk Akışı" },
                { k: "none", lbl: Bridge.tr.dnd_fx_none || "Kapalı" }
            ]
            Rectangle {
                readonly property bool sel: Bridge.dndGlowEffect === modelData.k
                width: dndFxTxt.implicitWidth + 14 * hostWindow.s
                height: 23 * hostWindow.s
                radius: hostWindow.look.win10 ? 0 : 8 * hostWindow.s
                color: sel ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.08)
                border.width: sel ? 0 : 1
                border.color: Qt.rgba(1, 1, 1, 0.10)

                Text {
                    textFormat: Text.PlainText
                    id: dndFxTxt
                    anchors.centerIn: parent
                    text: modelData.lbl
                    color: sel ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                    font.pixelSize: Math.round(9 * hostWindow.s)
                    font.bold: sel
                }
                PointerReveal { shell: hostWindow }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Bridge.setDndGlowEffect(modelData.k)
                }
            }
        }
    }
}
