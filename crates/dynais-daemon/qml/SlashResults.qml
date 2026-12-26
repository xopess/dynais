import QtQuick

ListView {
    id: list
    required property var hostWindow
    readonly property real u: hostWindow.s
    objectName: "slashResults"
    implicitHeight: Math.max(0, Math.min(5, count) * 42 - 4) * u
    clip: true
    spacing: 4 * u
    model: Bridge.searchResults
    currentIndex: hostWindow.searchSelIdx
    highlightMoveDuration: 0
    boundsBehavior: Flickable.StopAtBounds
    delegate: Rectangle {
        id: row
        required property int index
        required property var modelData
        readonly property bool selected: ListView.isCurrentItem
        readonly property color ink: modelData.invalid ? "#ffc3be" : "#f1f5f9"
        width: list.width
        height: 38 * list.u
        radius: hostWindow.look.win10 ? 0 : 8 * list.u
        color: selected ? "#24364b" : "#1c2432"
        border.width: selected ? list.u : 0
        border.color: modelData.confirm ? "#ffb48c" : "#91caef"
        Accessible.role: Accessible.Button
        Accessible.name: modelData.name + " " + modelData.sub
        Accessible.onPressAction: if (modelData.cmd) Bridge.executeSearchResult(modelData.cmd)
        Item {
            id: symbol
            anchors.left: parent.left
            anchors.leftMargin: 8 * list.u
            anchors.verticalCenter: parent.verticalCenter
            width: 20 * list.u
            height: width
            SysIcon {
                hostWindow: list.hostWindow
                anchors.centerIn: parent
                width: 15 * list.u
                height: width
                kind: row.modelData.sysIcon || "apps"
                iconColor: row.ink
                visible: !row.modelData.symbol
            }
            Text {
                anchors.fill: parent
                textFormat: Text.PlainText
                text: row.modelData.symbol || ""
                color: row.ink
                font.pixelSize: 14 * list.u
                fontSizeMode: Text.Fit
                minimumPixelSize: 5 * list.u
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
            }
        }
        Column {
            anchors.left: symbol.right
            anchors.leftMargin: 6 * list.u
            anchors.right: parent.right
            anchors.rightMargin: 9 * list.u
            anchors.verticalCenter: parent.verticalCenter
            spacing: list.u
            MarqueeText {
                hostWindow: list.hostWindow
                width: parent.width
                text: row.modelData.confirm ? row.modelData.name : "\u2066" + row.modelData.name + "\u2069"
                fontPixelSize: 11 * list.u
                fontBold: true
                color: row.ink
            }
            Text {
                width: parent.width
                horizontalAlignment: Text.AlignLeft
                text: row.modelData.sub
                textFormat: Text.PlainText
                font.pixelSize: 10 * list.u
                color: "#c8d6e6"
                elide: Text.ElideRight
            }
        }
        MouseArea {
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: row.modelData.cmd ? Qt.PointingHandCursor : Qt.ArrowCursor
            onPositionChanged: if (!pressed) hostWindow.searchSelIdx = row.index
            onClicked: if (row.modelData.cmd) Bridge.executeSearchResult(row.modelData.cmd)
        }
    }
}
