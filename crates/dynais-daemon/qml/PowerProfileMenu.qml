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
            text: Bridge.tr.power_profile_title || "Güç Profili"
            color: Bridge.textColor
            font.pixelSize: Math.round(11 * hostWindow.s)
            font.bold: true
        }
    }

    Column {
        width: parent.width
        spacing: 6 * hostWindow.s

        Repeater {
            model: [
                {
                    id: "power-saver",
                    icon: "power-saver",
                    title: Bridge.tr.power_saver || "Güç Tasarrufu",
                    desc: Bridge.tr.power_saver_desc || "Pil ömrünü uzatır, enerji tüketimini azaltır",
                    accent: "#10b981"
                },
                {
                    id: "balanced",
                    icon: "power-balanced",
                    title: Bridge.tr.power_balanced || "Dengeli",
                    desc: Bridge.tr.power_balanced_desc || "Performans ve enerji arasında denge kurar",
                    accent: hostWindow.accentCol
                },
                {
                    id: "performance",
                    icon: "power-perf",
                    title: Bridge.tr.power_perf || "Performans",
                    desc: Bridge.tr.power_perf_desc || "Yüksek işlem gücü, daha fazla enerji tüketir",
                    accent: "#f59e0b"
                }
            ]
            Rectangle {
                readonly property bool sel: Bridge.powerProfile === modelData.id
                readonly property color tone: modelData.accent
                width: parent.width
                height: 46 * hostWindow.s
                radius: hostWindow.look.win10 ? 0 : 12 * hostWindow.s
                color: sel
                    ? Qt.rgba(tone.r, tone.g, tone.b, 0.18)
                    : (ppMouse.containsMouse ? Qt.rgba(1, 1, 1, 0.10) : Qt.rgba(1, 1, 1, 0.06))
                border.width: 1
                border.color: sel ? Qt.rgba(tone.r, tone.g, tone.b, 0.55) : Qt.rgba(1, 1, 1, 0.08)

                Row {
                    anchors.left: parent.left
                    anchors.right: ppDot.left
                    anchors.leftMargin: 11 * hostWindow.s
                    anchors.rightMargin: 8 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 10 * hostWindow.s

                    Rectangle {
                        width: 28 * hostWindow.s; height: 28 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 14 * hostWindow.s
                        color: sel ? tone : Qt.rgba(1, 1, 1, 0.10)
                        anchors.verticalCenter: parent.verticalCenter
                        SysIcon {
                            hostWindow: viewRoot.hostWindow
                            anchors.centerIn: parent
                            kind: modelData.icon
                            iconColor: sel ? hostWindow.look.inkOn(tone) : tone
                            width: 14 * hostWindow.s; height: 14 * hostWindow.s
                        }
                    }

                    Column {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - 38 * hostWindow.s
                        spacing: 1 * hostWindow.s
                        Text {
                            textFormat: Text.PlainText
                            width: parent.width
                            elide: Text.ElideRight
                            text: modelData.title
                            color: sel ? tone : Bridge.textColor
                            font.pixelSize: Math.round(10 * hostWindow.s)
                            font.bold: true
                        }
                        Text {
                            textFormat: Text.PlainText
                            width: parent.width
                            elide: Text.ElideRight
                            text: modelData.desc
                            color: Qt.rgba(1, 1, 1, 0.62)
                            font.pixelSize: Math.round(9 * hostWindow.s)
                        }
                    }
                }

                Rectangle {
                    id: ppDot
                    width: 10 * hostWindow.s; height: 10 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 5 * hostWindow.s
                    anchors.right: parent.right
                    anchors.rightMargin: 12 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                    color: sel ? tone : "transparent"
                    border.width: 1.5
                    border.color: sel ? tone : Qt.rgba(1, 1, 1, 0.25)
                }

                PointerReveal { shell: hostWindow }
                MouseArea {
                    id: ppMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Bridge.setPowerProfile(modelData.id)
                }
            }
        }
    }

    // Compact live system context bar
    Rectangle {
        width: parent.width
        height: 26 * hostWindow.s
        radius: hostWindow.look.win10 ? 0 : 9 * hostWindow.s
        color: Qt.rgba(1, 1, 1, 0.05)

        Row {
            anchors.centerIn: parent
            spacing: 14 * hostWindow.s

            Text {
                textFormat: Text.PlainText
                text: "CPU " + hostWindow.percent(Bridge.cpuPct)
                color: Qt.rgba(1, 1, 1, 0.72)
                font.pixelSize: Math.round(9 * hostWindow.s)
                font.bold: true
            }
            Text {
                textFormat: Text.PlainText
                text: "RAM " + hostWindow.percent(Bridge.ramPct)
                color: Qt.rgba(1, 1, 1, 0.72)
                font.pixelSize: Math.round(9 * hostWindow.s)
                font.bold: true
            }
            Row {
                visible: Bridge.showBattery
                spacing: 4 * hostWindow.s
                SysIcon {
                    hostWindow: viewRoot.hostWindow
                    kind: Bridge.batCharging ? "charging" : "battery"
                    iconColor: Bridge.batCharging ? "#22c55e" : Qt.rgba(1, 1, 1, 0.78)
                    width: 12 * hostWindow.s; height: 12 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                }
                Text {
                    textFormat: Text.PlainText
                    text: hostWindow.percent(Bridge.batPct)
                    color: Bridge.batCharging ? "#22c55e" : Qt.rgba(1, 1, 1, 0.78)
                    font.pixelSize: Math.round(9 * hostWindow.s)
                    font.bold: true
                    anchors.verticalCenter: parent.verticalCenter
                }
            }
        }
    }
}
