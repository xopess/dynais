import QtQuick
import QtQuick.Window

Column {
    required property var hostWindow
    id: srCol
    width: parent.width
    spacing: 4 * hostWindow.s
    visible: Bridge.searchResults.length > 0

    Loader {
        active: hostWindow.slashSearch
        visible: active
        width: srCol.width
        sourceComponent: SlashResults { hostWindow: srCol.hostWindow }
    }

    Repeater {
        model: hostWindow.slashSearch ? [] : Bridge.searchResults
        Rectangle {
            width: srCol.width
            height: 32 * hostWindow.s
            radius: hostWindow.look.win10 ? 0 : 9 * hostWindow.s
            property bool isSel: index === hostWindow.searchSelIdx || index === hostWindow.ctxSearchIdx
            color: isSel ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.24) : Qt.rgba(1, 1, 1, 0.06)
            border.width: isSel ? 1 : 0
            border.color: hostWindow.accentCol

            Item {
                anchors.fill: parent
                anchors.leftMargin: 8 * hostWindow.s
                anchors.rightMargin: 8 * hostWindow.s

                Item {
                    id: srIconBox
                    width: 18 * hostWindow.s
                    height: 18 * hostWindow.s
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter

                    Image {
                        id: srImg
                        cache: false
                        anchors.fill: parent
                        source: modelData.iconUrl || ""
                        fillMode: Image.PreserveAspectFit
                        smooth: true
                        asynchronous: true
                        sourceSize.width: 48
                        sourceSize.height: 48
                        visible: status === Image.Ready && String(modelData.iconUrl || "") !== ""
                    }

                    SysIcon {
                        hostWindow: srCol.hostWindow
                        anchors.centerIn: parent
                        kind: modelData.sysIcon || "search"
                        iconColor: hostWindow.accentCol
                        width: 13 * hostWindow.s
                        height: 13 * hostWindow.s
                        visible: srImg.status !== Image.Ready || String(modelData.iconUrl || "") === ""
                    }
                }

                MarqueeText {
                    hostWindow: srCol.hostWindow
                    id: srTitleTxt
                    anchors.left: srIconBox.right
                    anchors.right: srSubTxt.left
                    anchors.leftMargin: 8 * hostWindow.s
                    anchors.rightMargin: 6 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                    text: modelData.name
                    color: Bridge.textColor
                    fontPixelSize: 10.5 * hostWindow.s
                    fontBold: true
                }

                Text {
                    textFormat: Text.PlainText
                    id: srSubTxt
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.min(implicitWidth, parent.width * 0.42)
                    text: modelData.sub || ""
                    color: Bridge.autoLight ? "#43546a" : "#94a3b8"
                    font.pixelSize: 9 * hostWindow.s
                    elide: Text.ElideRight
                    horizontalAlignment: Text.AlignRight
                }
            }

            MouseArea {
                anchors.fill: parent
                hoverEnabled: true
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                pressAndHoldInterval: 320
                onEntered: hostWindow.searchSelIdx = index
                onClicked: function(mouse) {
                    var acts = modelData.actions || [];
                    if (mouse.button === Qt.RightButton && acts.length > 0) {
                        if (hostWindow.ctxSearchIdx === index) {
                            hostWindow.ctxSearchIdx = -1;
                        } else {
                            hostWindow.ctxSearchIdx = index;
                            hostWindow.ctxSearchActions = acts;
                            hostWindow.ctxSearchName = modelData.name || "Uygulama";
                            hostWindow.ctxSearchIconUrl = modelData.iconUrl || "";
                        }
                    } else {
                        hostWindow.ctxSearchIdx = -1;
                        Bridge.executeSearchResult(modelData.cmd);
                    }
                }
                onPressAndHold: {
                    var acts = modelData.actions || [];
                    if (acts.length > 0) {
                        hostWindow.ctxSearchIdx = index;
                        hostWindow.ctxSearchActions = acts;
                        hostWindow.ctxSearchName = modelData.name || "Uygulama";
                        hostWindow.ctxSearchIconUrl = modelData.iconUrl || "";
                    }
                }
            }
        }
    }

    // Right-Click Context Menu for Selected Search Result
    Loader {
        width: srCol.width
        visible: active
        asynchronous: false
        active: hostWindow.ctxSearchIdx >= 0 && hostWindow.ctxSearchActions.length > 0
        sourceComponent: Rectangle {
            height: (hostWindow.ctxSearchActions.length * 28 + 28) * hostWindow.s
            radius: hostWindow.look.win10 ? 0 : 10 * hostWindow.s
            color: Qt.rgba(1, 1, 1, 0.09)
            border.width: 1
            border.color: Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.42)
            clip: true

            Column {
                anchors.fill: parent
                anchors.margins: 5 * hostWindow.s
                spacing: 3 * hostWindow.s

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
                            source: hostWindow.ctxSearchIconUrl
                            asynchronous: true
                            sourceSize: Qt.size(Math.max(1, Math.ceil(width * Screen.devicePixelRatio)),
                                                Math.max(1, Math.ceil(height * Screen.devicePixelRatio)))
                            fillMode: Image.PreserveAspectFit
                            smooth: true
                            anchors.verticalCenter: parent.verticalCenter
                            visible: status === Image.Ready && hostWindow.ctxSearchIconUrl !== ""
                        }

                        Text {
                            textFormat: Text.PlainText
                            text: hostWindow.ctxSearchName + " " + (Bridge.tr.options_suffix || "Seçenekleri")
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
                            hostWindow: srCol.hostWindow
                            anchors.centerIn: parent
                            kind: "close"
                            iconColor: Bridge.textColor
                            width: 8.5 * hostWindow.s
                            height: 8.5 * hostWindow.s
                        }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: hostWindow.ctxSearchIdx = -1
                        }
                    }
                }

                Repeater {
                    model: hostWindow.ctxSearchActions
                    Rectangle {
                        width: parent.width
                        height: 25 * hostWindow.s
                        radius: hostWindow.look.win10 ? 0 : 7 * hostWindow.s
                        color: srActHover.containsMouse
                            ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.26)
                            : Qt.rgba(1, 1, 1, 0.05)

                        MarqueeText {
                            hostWindow: srCol.hostWindow
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.leftMargin: 9 * hostWindow.s
                            anchors.rightMargin: 9 * hostWindow.s
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData.label
                            color: Bridge.textColor
                            fontPixelSize: 9.8 * hostWindow.s
                            fontBold: srActHover.containsMouse
                        }

                        MouseArea {
                            id: srActHover
                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: {
                                var targetCmd = modelData.cmd;
                                hostWindow.ctxSearchIdx = -1;
                                Bridge.executeSearchResult(targetCmd);
                            }
                        }
                    }
                }
            }
        }
    }
}
