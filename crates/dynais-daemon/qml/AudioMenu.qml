import QtQuick
import QtQuick.Window

Column {
    required property var hostWindow
    id: viewRoot
    width: viewRoot.parent.width
    spacing: 7 * hostWindow.s

    // Header Bar
    Item {
        width: parent.width
        height: 24 * hostWindow.s

        Rectangle {
            width: 58 * hostWindow.s; height: 24 * hostWindow.s; radius: 12 * hostWindow.s
            color: Qt.rgba(1, 1, 1, 0.10)
            anchors.left: parent.left
            Text {
                anchors.centerIn: parent
                text: "‹ " + (Bridge.tr.back || "Geri")
                color: Bridge.textColor
                font.pixelSize: 10 * hostWindow.s
                font.bold: true
            }
            MouseArea { anchors.fill: parent; onClicked: Bridge.closeSubMenu() }
        }

        Text {
            anchors.centerIn: parent
            text: Bridge.audioScanning ? (Bridge.tr.scanning || "Taranıyor...") : (Bridge.tr.audio_devices_title || "Ses Cihazları")
            color: Bridge.textColor
            font.pixelSize: 11.5 * hostWindow.s
            font.bold: true
        }

        Rectangle {
            width: 48 * hostWindow.s; height: 24 * hostWindow.s; radius: 12 * hostWindow.s
            color: Qt.rgba(1, 1, 1, 0.10)
            anchors.right: parent.right
            Text {
                anchors.centerIn: parent
                text: Bridge.tr.scan || "Yenile"
                color: hostWindow.accentCol
                font.pixelSize: 10 * hostWindow.s
                font.bold: true
            }
            MouseArea { anchors.fill: parent; onClicked: Bridge.refreshAudioDevices() }
        }
    }

    // Scrollable Output & Input Devices Lists
    Flickable {
        width: parent.width
        height: 184 * hostWindow.s
        contentWidth: width
        contentHeight: audioListsCol.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        Column {
            id: audioListsCol
            width: parent.width
            spacing: 6 * hostWindow.s

            // OUTPUT DEVICES SECTION
            Text {
                text: Bridge.tr.audio_outputs || "Çıkış Cihazları (Hoparlör / Kulaklık)"
                color: Qt.rgba(1, 1, 1, 0.62)
                font.pixelSize: 9.5 * hostWindow.s
                font.bold: true
            }

            Repeater {
                model: Bridge.audioOutputs
                delegate: Rectangle {
                    width: audioListsCol.width
                    height: 30 * hostWindow.s
                    radius: 8 * hostWindow.s
                    color: modelData.active ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.22) : Qt.rgba(1, 1, 1, 0.07)
                    border.width: modelData.active ? 1 : 0
                    border.color: hostWindow.accentCol

                    Item {
                        anchors.fill: parent
                        anchors.leftMargin: 9 * hostWindow.s
                        anchors.rightMargin: 9 * hostWindow.s

                        SysIcon {
                            hostWindow: viewRoot.hostWindow
                            id: outDevIcon
                            kind: modelData.muted ? "mute" : "volume"
                            iconColor: modelData.active ? hostWindow.accentCol : Bridge.textColor
                            width: 13 * hostWindow.s
                            height: 13 * hostWindow.s
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                        }

                        MarqueeText {
                            hostWindow: viewRoot.hostWindow
                            anchors.left: outDevIcon.right
                            anchors.right: outDevBadge.left
                            anchors.leftMargin: 7 * hostWindow.s
                            anchors.rightMargin: 6 * hostWindow.s
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData.desc
                            color: Bridge.textColor
                            fontPixelSize: 10 * hostWindow.s
                            fontBold: Boolean(modelData.active)
                        }

                        Text {
                            id: outDevBadge
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData.active ? "●" : (modelData.volPct + "%")
                            color: modelData.active ? "#4ade80" : Qt.rgba(1, 1, 1, 0.55)
                            font.pixelSize: 9.5 * hostWindow.s
                            font.bold: true
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Bridge.setDefaultAudioOutput(modelData.name)
                    }
                }
            }

            Text {
                visible: Bridge.audioOutputs.length === 0
                text: Bridge.tr.audio_no_devices || "Ses cihazı bulunamadı"
                color: Qt.rgba(1, 1, 1, 0.45)
                font.pixelSize: 9.5 * hostWindow.s
            }

            // INPUT DEVICES SECTION
            Text {
                text: Bridge.tr.audio_inputs || "Giriş Cihazları (Mikrofon)"
                color: Qt.rgba(1, 1, 1, 0.62)
                font.pixelSize: 9.5 * hostWindow.s
                font.bold: true
                topPadding: 3 * hostWindow.s
            }

            Repeater {
                model: Bridge.audioInputs
                delegate: Rectangle {
                    width: audioListsCol.width
                    height: 30 * hostWindow.s
                    radius: 8 * hostWindow.s
                    color: modelData.active ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.22) : Qt.rgba(1, 1, 1, 0.07)
                    border.width: modelData.active ? 1 : 0
                    border.color: hostWindow.accentCol

                    Item {
                        anchors.fill: parent
                        anchors.leftMargin: 9 * hostWindow.s
                        anchors.rightMargin: 9 * hostWindow.s

                        Rectangle {
                            id: inDevDot
                            width: 7 * hostWindow.s
                            height: 7 * hostWindow.s
                            radius: 3.5 * hostWindow.s
                            color: modelData.active ? "#4ade80" : Qt.rgba(1, 1, 1, 0.35)
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                        }

                        MarqueeText {
                            hostWindow: viewRoot.hostWindow
                            anchors.left: inDevDot.right
                            anchors.right: inDevBadge.left
                            anchors.leftMargin: 7 * hostWindow.s
                            anchors.rightMargin: 6 * hostWindow.s
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData.desc
                            color: Bridge.textColor
                            fontPixelSize: 10 * hostWindow.s
                            fontBold: Boolean(modelData.active)
                        }

                        Text {
                            id: inDevBadge
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData.active ? "●" : (modelData.volPct + "%")
                            color: modelData.active ? "#4ade80" : Qt.rgba(1, 1, 1, 0.55)
                            font.pixelSize: 9.5 * hostWindow.s
                            font.bold: true
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Bridge.setDefaultAudioInput(modelData.name)
                    }
                }
            }

            Text {
                visible: Bridge.audioInputs.length === 0
                text: Bridge.tr.audio_no_devices || "Ses cihazı bulunamadı"
                color: Qt.rgba(1, 1, 1, 0.45)
                font.pixelSize: 9.5 * hostWindow.s
            }
        }
    }

    // Bottom Microphone Gain & Mute Bar
    Rectangle {
        width: parent.width
        height: 28 * hostWindow.s
        radius: 9 * hostWindow.s
        color: Qt.rgba(1, 1, 1, 0.08)

        Row {
            anchors.fill: parent
            anchors.leftMargin: 9 * hostWindow.s
            anchors.rightMargin: 9 * hostWindow.s
            spacing: 7 * hostWindow.s

            Rectangle {
                width: 48 * hostWindow.s
                height: 20 * hostWindow.s
                radius: 6 * hostWindow.s
                anchors.verticalCenter: parent.verticalCenter
                color: Bridge.micMuted ? Qt.rgba(0.96, 0.25, 0.37, 0.28) : Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.20)

                Text {
                    anchors.centerIn: parent
                    text: Bridge.micMuted ? (Bridge.tr.silent || "Sessiz") : (Bridge.tr.audio_mic || "Mik.")
                    color: Bridge.micMuted ? "#f43f5e" : hostWindow.accentCol
                    font.pixelSize: 9 * hostWindow.s
                    font.bold: true
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Bridge.toggleMicMute()
                }
            }

            Item {
                width: parent.width - 96 * hostWindow.s
                height: parent.height
                anchors.verticalCenter: parent.verticalCenter

                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width
                    height: 5 * hostWindow.s
                    radius: 2.5 * hostWindow.s
                    color: Qt.rgba(1, 1, 1, 0.16)

                    Rectangle {
                        anchors.left: parent.left
                        width: parent.width * (Bridge.micMuted ? 0 : (Bridge.micPct / 100.0))
                        height: parent.height
                        radius: parent.radius
                        color: Bridge.micMuted ? "#f43f5e" : hostWindow.accentCol
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    onPressed: function(mouse) {
                        Bridge.setMicVolume(hostWindow.sliderPercent(mouse.x / Math.max(1, width)));
                    }
                    onPositionChanged: function(mouse) {
                        if (pressed) {
                            Bridge.setMicVolume(hostWindow.sliderPercent(mouse.x / Math.max(1, width)));
                        }
                    }
                }
            }

            Text {
                text: Bridge.micMuted ? "0%" : (Bridge.micPct + "%")
                color: Bridge.textColor
                font.pixelSize: 9.5 * hostWindow.s
                font.bold: true
                width: 30 * hostWindow.s
                horizontalAlignment: Text.AlignRight
                anchors.verticalCenter: parent.verticalCenter
            }
        }
    }
}
