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
            text: Bridge.tr.caffeine || "Uykuyu Engelle"
            color: Bridge.textColor
            font.pixelSize: Math.round(11 * hostWindow.s)
            font.bold: true
        }

        Rectangle {
            width: 52 * hostWindow.s; height: 24 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 12 * hostWindow.s
            color: Bridge.caffeineOn ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.12)
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            Text {
                textFormat: Text.PlainText
                anchors.centerIn: parent
                text: Bridge.caffeineOn ? (Bridge.tr.on || "Açık") : (Bridge.tr.off || "Kapalı")
                color: Bridge.caffeineOn ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                font.pixelSize: Math.round(10 * hostWindow.s)
                font.bold: true
            }
            PointerReveal { shell: hostWindow }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Bridge.toggleCaffeine() }
        }
    }

    Rectangle {
        width: parent.width
        height: 44 * hostWindow.s
        radius: hostWindow.look.win10 ? 0 : 12 * hostWindow.s
        color: Bridge.caffeineOn
            ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.16)
            : Qt.rgba(1, 1, 1, 0.06)
        border.width: 1
        border.color: Bridge.caffeineOn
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
                width: 28 * hostWindow.s; height: 28 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 14 * hostWindow.s
                color: Bridge.caffeineOn ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.10)
                anchors.verticalCenter: parent.verticalCenter
                SysIcon {
                    hostWindow: viewRoot.hostWindow
                    anchors.centerIn: parent
                    kind: "caffeine"
                    iconColor: Bridge.caffeineOn ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                    width: 14 * hostWindow.s; height: 14 * hostWindow.s
                }
            }

            Column {
                anchors.verticalCenter: parent.verticalCenter
                spacing: 1 * hostWindow.s
                Text {
                    textFormat: Text.PlainText
                    text: Bridge.caffeineOn
                        ? (Bridge.caffeineRemainingMin > 0
                            ? (Bridge.tr.sub_active || "Aktif") + " · " + Bridge.caffeineRemainingMin + " " + (Bridge.tr.sub_remaining_min || "dk kaldı")
                            : (Bridge.tr.sub_active || "Aktif") + " · " + (Bridge.tr.sub_indefinite || "Süresiz"))
                        : (Bridge.tr.sub_inactive || "Kapalı")
                    color: Bridge.caffeineOn ? hostWindow.accentCol : Bridge.textColor
                    font.pixelSize: Math.round(10 * hostWindow.s)
                    font.bold: true
                }
                Text {
                    textFormat: Text.PlainText
                    text: Bridge.caffeineOn
                        ? (Bridge.tr.caffeine_status_on || "Ekran ve uyku modu engelleniyor")
                        : (Bridge.tr.caffeine_status_off || "Ekran normal sürede kapanır")
                    color: Qt.rgba(1, 1, 1, 0.62)
                    font.pixelSize: Math.round(9 * hostWindow.s)
                }
            }
        }
    }

    Text {
        textFormat: Text.PlainText
        text: Bridge.tr.sub_duration || "Süre"
        color: Qt.rgba(1, 1, 1, 0.65)
        font.pixelSize: Math.round(9 * hostWindow.s)
        font.bold: true
    }

    Grid {
        width: parent.width
        columns: 3
        columnSpacing: 6 * hostWindow.s
        rowSpacing: 6 * hostWindow.s

        Repeater {
            model: [
                { m: 0, lbl: Bridge.tr.sub_indefinite || "Süresiz" },
                { m: 15, lbl: "15 " + (Bridge.tr.unit_min || "dk") },
                { m: 30, lbl: "30 " + (Bridge.tr.unit_min || "dk") },
                { m: 60, lbl: "1 " + (Bridge.tr.unit_hr || "sa") },
                { m: 120, lbl: "2 " + (Bridge.tr.unit_hr || "sa") },
                { m: 240, lbl: "4 " + (Bridge.tr.unit_hr || "sa") }
            ]
            Rectangle {
                readonly property bool sel: Bridge.caffeineOn && (modelData.m === 0 ? Bridge.caffeineRemainingMin === 0 : Bridge.caffeineRemainingMin === modelData.m)
                width: (parent.width - 12 * hostWindow.s) / 3
                height: 28 * hostWindow.s
                radius: hostWindow.look.win10 ? 0 : 9 * hostWindow.s
                color: sel ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.08)
                border.width: sel ? 0 : 1
                border.color: Qt.rgba(1, 1, 1, 0.10)

                Text {
                    textFormat: Text.PlainText
                    anchors.centerIn: parent
                    text: modelData.lbl
                    color: sel ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                    font.pixelSize: Math.round(10 * hostWindow.s)
                    font.bold: true
                }
                PointerReveal { shell: hostWindow }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Bridge.setCaffeineTimer(modelData.m)
                }
            }
        }
    }
}
