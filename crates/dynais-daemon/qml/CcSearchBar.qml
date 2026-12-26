import QtQuick
import QtQuick.Window

Rectangle {
    required property var hostWindow
    id: csb
    property alias input: csbInput
    height: 30 * hostWindow.s
    radius: hostWindow.look.corner(10) * hostWindow.s
    color: hostWindow.look.glass ? hostWindow.look.glassFill : Qt.rgba(1, 1, 1, 0.08)
    border.width: csbInput.activeFocus || Bridge.searchQuery !== "" ? 1 : (hostWindow.look.glass ? hostWindow.s : 0)
    border.color: csbInput.activeFocus || Bridge.searchQuery !== "" ? hostWindow.accentCol : hostWindow.look.glassRim

    Rectangle {
        anchors.fill: parent
        visible: csb.hostWindow.look.glass
        radius: parent.radius
        gradient: Gradient {
            GradientStop { position: 0.0; color: csb.hostWindow.look.glassTopSheen }
            GradientStop { position: 0.40; color: csb.hostWindow.look.glassMidSheen }
            GradientStop { position: 0.68; color: "transparent" }
            GradientStop { position: 1.0; color: csb.hostWindow.look.glassBottomSheen }
        }
    }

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
            radius: hostWindow.look.win10 ? 0 : 9 * hostWindow.s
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
            textFormat: Text.PlainText
            anchors.left: csbIcon.right
            anchors.right: csbClear.left
            anchors.leftMargin: 8 * hostWindow.s
            anchors.rightMargin: 6 * hostWindow.s
            anchors.verticalCenter: parent.verticalCenter
            text: Bridge.tr.search_placeholder || "Uygulama veya komut ara..."
            color: Bridge.autoLight ? "#43546a" : "#94a3b8"
            font.pixelSize: 10.5 * hostWindow.s
            elide: Text.ElideRight
            visible: csbInput.text === ""
        }

        TextInput {
            id: csbInput
            objectName: "ccSearch"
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
            Component.onCompleted: text = Bridge.searchQuery
            Connections {
                target: Bridge
                function onSearchChanged() {
                    if (csbInput.text !== Bridge.searchQuery) {
                        csbInput.text = Bridge.searchQuery;
                        csbInput.cursorPosition = csbInput.text.length;
                    }
                }
            }
            onTextEdited: {
                hostWindow.searchSelIdx = 0;
                hostWindow.ctxSearchIdx = -1;
                Bridge.setSearchQuery(text);
            }
            Keys.onPressed: function(event) {
                if (hostWindow.paletteKey(event)) return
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
