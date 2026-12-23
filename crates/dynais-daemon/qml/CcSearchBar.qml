import QtQuick
import QtQuick.Window

Rectangle {
    required property var hostWindow
    id: csb
    property alias input: csbInput
    height: 30 * hostWindow.s
    radius: 10 * hostWindow.s
    color: Qt.rgba(1, 1, 1, 0.08)
    border.width: csbInput.activeFocus || Bridge.searchQuery !== "" ? 1 : 0
    border.color: hostWindow.accentCol

    Item {
        anchors.fill: parent
        anchors.leftMargin: 10 * hostWindow.s
        anchors.rightMargin: 8 * hostWindow.s

        SysIcon {
            hostWindow: csb.hostWindow
            id: csbIcon
            kind: "search"
            iconColor: hostWindow.accentCol
            width: 13 * hostWindow.s
            height: 13 * hostWindow.s
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
        }

        Rectangle {
            id: csbClear
            width: 18 * hostWindow.s
            height: 18 * hostWindow.s
            radius: 9 * hostWindow.s
            color: Qt.rgba(1, 1, 1, 0.14)
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            visible: Bridge.searchQuery !== ""
            SysIcon {
                hostWindow: csb.hostWindow
                anchors.centerIn: parent
                kind: "close"
                iconColor: Bridge.textColor
                width: 9.5 * hostWindow.s
                height: 9.5 * hostWindow.s
            }
            MouseArea {
                anchors.fill: parent
                onClicked: Bridge.clearSearch()
            }
        }

        Text {
            anchors.left: csbIcon.right
            anchors.right: csbClear.left
            anchors.leftMargin: 8 * hostWindow.s
            anchors.rightMargin: 6 * hostWindow.s
            anchors.verticalCenter: parent.verticalCenter
            text: Bridge.tr.search_placeholder || "Uygulama veya komut ara..."
            color: "#94a3b8"
            font.pixelSize: 10.5 * hostWindow.s
            elide: Text.ElideRight
            visible: Bridge.searchQuery === ""
        }

        TextInput {
            id: csbInput
            anchors.left: csbIcon.right
            anchors.right: csbClear.left
            anchors.leftMargin: 8 * hostWindow.s
            anchors.rightMargin: 6 * hostWindow.s
            anchors.verticalCenter: parent.verticalCenter
            color: Bridge.textColor
            font.pixelSize: 10.5 * hostWindow.s
            font.bold: true
            clip: true
            selectByMouse: true
            text: Bridge.searchQuery
            onTextEdited: {
                hostWindow.searchSelIdx = 0;
                hostWindow.ctxSearchIdx = -1;
                Bridge.setSearchQuery(text);
            }
            Keys.onPressed: function(event) {
                if (event.key === Qt.Key_Escape) {
                    if (Bridge.searchQuery !== "") {
                        Bridge.clearSearch();
                    } else {
                        Bridge.closeControlCenter();
                    }
                    event.accepted = true;
                } else if (event.key === Qt.Key_Down) {
                    if (Bridge.searchResults.length > 0) {
                        hostWindow.searchSelIdx = (hostWindow.searchSelIdx + 1) % Bridge.searchResults.length;
                    }
                    event.accepted = true;
                } else if (event.key === Qt.Key_Up) {
                    if (Bridge.searchResults.length > 0) {
                        hostWindow.searchSelIdx = (hostWindow.searchSelIdx - 1 + Bridge.searchResults.length) % Bridge.searchResults.length;
                    }
                    event.accepted = true;
                } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                    if (Bridge.searchResults.length > 0) {
                        var idx = Math.min(hostWindow.searchSelIdx, Bridge.searchResults.length - 1);
                        Bridge.executeSearchResult(Bridge.searchResults[idx].cmd);
                    }
                    event.accepted = true;
                }
            }
        }
    }
}
