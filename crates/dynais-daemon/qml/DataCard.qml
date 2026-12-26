import QtQuick

Item {
    id: row
    required property var hostWindow
    required property var dataRow
    required property string sourceLabel
    property bool local: false
    property bool finished: false
    readonly property real u: hostWindow.s
    readonly property color accent: dataRow.color || hostWindow.accentCol
    readonly property bool measured: typeof dataRow.progress === "number"
    readonly property string value: (dataRow.badge || "") + (measured ? "  " + hostWindow.percent(Math.round(dataRow.progress)) : "")
    height: 74 * u
    Rectangle {
        width: parent.width
        height: 69 * row.u
        radius: hostWindow.look.win10 ? 0 : 15 * row.u
        color: row.local ? Bridge.bgColor : Qt.rgba(1, 1, 1, 0.065)
        border.color: Qt.rgba(1, 1, 1, 0.14)
        Row {
            anchors.left: parent.left
            anchors.leftMargin: 10 * row.u
            anchors.verticalCenter: parent.verticalCenter
            anchors.verticalCenterOffset: row.measured ? -3 * row.u : 0
            spacing: 7 * row.u
            SysIcon {
                hostWindow: row.hostWindow
                kind: row.dataRow.icon || "widgets"
                iconColor: row.accent
                width: 17 * row.u
                height: width
                anchors.verticalCenter: parent.verticalCenter
            }
            Column {
                width: row.width - (row.local ? 77 : 44) * row.u
                anchors.verticalCenter: parent.verticalCenter
                Text {
                    width: parent.width
                    text: row.sourceLabel
                    textFormat: Text.PlainText
                    color: Bridge.textColor
                    opacity: 0.73
                    font.pixelSize: 10 * row.u
                    elide: Text.ElideMiddle
                }
                Row {
                    width: parent.width
                    spacing: 4 * row.u
                    Text {
                        width: parent.width - badge.width - parent.spacing
                        text: row.finished ? row.hostWindow.prefixed("✓", row.dataRow.title) : row.dataRow.title
                        textFormat: Text.PlainText
                        color: Bridge.textColor
                        font.pixelSize: 12 * row.u
                        font.bold: true
                        elide: Text.ElideRight
                    }
                    Text {
                        id: badge
                        width: Math.min(implicitWidth, parent.width * 0.4)
                        text: row.value
                        textFormat: Text.PlainText
                        color: row.accent
                        font.pixelSize: 11 * row.u
                        font.bold: true
                        elide: Text.ElideRight
                    }
                }
                Text {
                    visible: !!text
                    width: parent.width
                    text: row.dataRow.subtitle || ""
                    textFormat: Text.PlainText
                    color: Bridge.textColor
                    opacity: 0.85
                    font.pixelSize: 11 * row.u
                    elide: Text.ElideRight
                }
            }
            LiveButton {
                visible: row.local
                hostWindow: row.hostWindow
                label: "×"
                Accessible.name: Bridge.tr.btn_close + " " + row.dataRow.title
                anchors.verticalCenter: parent.verticalCenter
                width: 26 * row.u
                onClicked: Live.dismissActivity(row.dataRow.id)
            }
        }
        Rectangle {
            visible: row.measured
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 6 * row.u
            anchors.horizontalCenter: parent.horizontalCenter
            width: parent.width - 26 * row.u
            height: 3 * row.u
            radius: hostWindow.look.win10 ? 0 : height / 2
            color: Qt.rgba(1, 1, 1, 0.16)
            Rectangle {
                anchors.left: parent.left
                height: parent.height
                width: parent.width * (row.measured ? row.dataRow.progress / 100 : 0)
                radius: hostWindow.look.win10 ? 0 : height / 2
                color: row.accent
            }
        }
    }
}
