import QtQuick
import QtQuick.Window

Column {
    required property var hostWindow
    id: viewRoot
    spacing: 6 * hostWindow.s

    // Task Manager Title + Total Network + Settings Shortcut
    Item {
        width: parent.width
        height: 20 * hostWindow.s

        Text {
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            text: Bridge.tr.task_manager || "Görev Yöneticisi"
            color: Bridge.textColor
            font.pixelSize: 10.5 * hostWindow.s
            font.bold: true
        }

        Row {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: 6 * hostWindow.s

            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: (Bridge.tr.net_prefix || "Ağ") + ": " + Bridge.netTotalText
                color: hostWindow.accentCol
                font.pixelSize: 9 * hostWindow.s
                font.bold: true
            }

            Rectangle {
                width: 46 * hostWindow.s
                height: 18 * hostWindow.s
                radius: 9 * hostWindow.s
                color: Qt.rgba(1, 1, 1, 0.10)
                Text { anchors.centerIn: parent; text: Bridge.tr.refresh || "Yenile"; color: Bridge.textColor; font.pixelSize: 8.5 * hostWindow.s; font.bold: true }
                MouseArea { anchors.fill: parent; onClicked: Bridge.refreshTaskManager() }
            }
        }
    }

    // Sortable Column Headers
    Rectangle {
        width: parent.width
        height: 20 * hostWindow.s
        radius: 6 * hostWindow.s
        color: Qt.rgba(1, 1, 1, 0.07)

        Row {
            anchors.fill: parent
            anchors.leftMargin: 8 * hostWindow.s
            anchors.rightMargin: 8 * hostWindow.s

            Text {
                width: parent.width - 198 * hostWindow.s
                anchors.verticalCenter: parent.verticalCenter
                text: Bridge.tr.app_col || "Uygulama"
                color: "#94a3b8"
                font.pixelSize: 8.5 * hostWindow.s
                font.bold: true
            }

            Repeater {
                model: [
                    { key: "cpu", label: Bridge.tr.cpu_col || "CPU", w: 44 },
                    { key: "mem", label: Bridge.tr.mem_col || "Bellek", w: 50 },
                    { key: "disk", label: Bridge.tr.disk_col || "Disk", w: 54 },
                    { key: "net", label: "TCP", w: 50 }
                ]
                Text {
                    width: modelData.w * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                    horizontalAlignment: Text.AlignRight
                    text: Bridge.taskSort === modelData.key ? (modelData.label + " ▾") : modelData.label
                    color: Bridge.taskSort === modelData.key ? hostWindow.accentCol : "#94a3b8"
                    font.pixelSize: 8.5 * hostWindow.s
                    font.bold: true
                    MouseArea {
                        anchors.fill: parent
                        onClicked: Bridge.setTaskSort(modelData.key)
                    }
                }
            }
        }
    }

    // Scrollable Process List (In-place ListModel sync so scroll position NEVER resets!)
    ListModel {
        id: tmListModel
        Component.onCompleted: syncFromBridge()
        function syncFromBridge() {
            var rows = Bridge.taskList;
            if (!rows) return;
            var i = 0;
            for (i = 0; i < rows.length; i++) {
                if (i < count) {
                    set(i, rows[i]);
                } else {
                    append(rows[i]);
                }
            }
            while (count > rows.length) {
                remove(count - 1);
            }
        }
    }

    Connections {
        target: Bridge
        function onTaskListChanged() {
            tmListModel.syncFromBridge();
        }
    }

    PageListView {
        hostWindow: viewRoot.hostWindow
        scrollKey: "tasks"
        id: tmListView
        width: parent.width
        height: 158 * hostWindow.s
        clip: true
        spacing: 3 * hostWindow.s
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentHeight > height && !hostWindow.wheelPagingActive
        model: tmListModel

        WheelHandler {
            target: null
            acceptedDevices: PointerDevice.AllDevices
            orientation: Qt.Vertical
            onWheel: function(event) {
                hostWindow.handleListWheel(tmListView, event);
            }
        }
        WheelHandler {
            target: null
            acceptedDevices: PointerDevice.AllDevices
            orientation: Qt.Horizontal
            onWheel: function(event) {
                hostWindow.handleListWheel(tmListView, event);
            }
        }

        delegate: Rectangle {
            width: tmListView.width
            height: 26 * hostWindow.s
            radius: 7 * hostWindow.s
            property bool isSel: hostWindow.ctxTaskIdx === index
            color: isSel
                ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.22)
                : (tmHover.containsMouse ? Qt.rgba(1, 1, 1, 0.10) : Qt.rgba(1, 1, 1, 0.05))
            border.width: isSel ? 1 : 0
            border.color: hostWindow.accentCol

            Row {
                anchors.fill: parent
                anchors.leftMargin: 6 * hostWindow.s
                anchors.rightMargin: 8 * hostWindow.s

                Item {
                    width: parent.width - 198 * hostWindow.s
                    height: parent.height

                    Image {
                        id: tmIcon
                        cache: false
                        width: 14 * hostWindow.s
                        height: 14 * hostWindow.s
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        source: model.iconUrl || ""
                        fillMode: Image.PreserveAspectFit
                        smooth: true
                        asynchronous: true
                        sourceSize.width: 36
                        sourceSize.height: 36
                        visible: status === Image.Ready && String(model.iconUrl || "") !== ""
                    }

                    Text {
                        anchors.left: tmIcon.right
                        anchors.right: parent.right
                        anchors.leftMargin: 5 * hostWindow.s
                        anchors.rightMargin: 4 * hostWindow.s
                        anchors.verticalCenter: parent.verticalCenter
                        text: model.name
                        elide: Text.ElideRight
                        color: Bridge.textColor
                        font.pixelSize: 9.2 * hostWindow.s
                        font.bold: true
                    }
                }

                Text {
                    width: 44 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                    horizontalAlignment: Text.AlignRight
                    text: model.cpuText
                    color: Bridge.textColor
                    font.pixelSize: 8.8 * hostWindow.s
                }
                Text {
                    width: 50 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                    horizontalAlignment: Text.AlignRight
                    text: model.memText
                    color: Bridge.textColor
                    font.pixelSize: 8.8 * hostWindow.s
                }
                Text {
                    width: 54 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                    horizontalAlignment: Text.AlignRight
                    text: model.diskText
                    color: "#cbd5e1"
                    font.pixelSize: 8.4 * hostWindow.s
                }
                Text {
                    width: 50 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                    horizontalAlignment: Text.AlignRight
                    text: model.netText
                    color: model.netText !== "0 B/s" ? hostWindow.accentCol : "#94a3b8"
                    font.pixelSize: 8.4 * hostWindow.s
                }
            }

            MouseArea {
                id: tmHover
                anchors.fill: parent
                hoverEnabled: true
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                pressAndHoldInterval: 320
                onClicked: function(mouse) {
                    if (mouse.button === Qt.RightButton || hostWindow.ctxTaskIdx === index) {
                        if (hostWindow.ctxTaskIdx === index) {
                            hostWindow.ctxTaskIdx = -1;
                        } else {
                            hostWindow.ctxTaskIdx = index;
                            hostWindow.ctxTaskData = { name: model.name, pidsCsv: model.pidsCsv };
                        }
                    } else {
                        hostWindow.ctxTaskIdx = index;
                        hostWindow.ctxTaskData = { name: model.name, pidsCsv: model.pidsCsv };
                    }
                }
                onPressAndHold: {
                    hostWindow.ctxTaskIdx = index;
                    hostWindow.ctxTaskData = { name: model.name, pidsCsv: model.pidsCsv };
                }
            }
        }
    }

    // Right-Click Task Context Menu (Görevi Sonlandır, Zorla Sonlandır, Duraklat, Devam Ettir, Ayarlar)
    Loader {
        width: parent.width
        visible: active
        asynchronous: false
        active: hostWindow.ctxTaskIdx >= 0
        sourceComponent: Rectangle {
            height: 62 * hostWindow.s
            radius: 10 * hostWindow.s
            color: Qt.rgba(1, 1, 1, 0.09)
            border.width: 1
            border.color: Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.42)

            Column {
                anchors.fill: parent
                anchors.margins: 6 * hostWindow.s
                spacing: 5 * hostWindow.s

                Item {
                    width: parent.width
                    height: 18 * hostWindow.s
                    Text {
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        text: (hostWindow.ctxTaskData.name || (Bridge.tr.app_col || "Görev")) + " " + (Bridge.tr.actions_suffix || "İşlemleri")
                        color: hostWindow.accentCol
                        font.pixelSize: 9.2 * hostWindow.s
                        font.bold: true
                    }
                    Rectangle {
                        width: 16 * hostWindow.s; height: 16 * hostWindow.s; radius: 8 * hostWindow.s
                        color: Qt.rgba(1, 1, 1, 0.12)
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        SysIcon {  hostWindow: viewRoot.hostWindow; anchors.centerIn: parent; kind: "close"; iconColor: Bridge.textColor; width: 8.5 * hostWindow.s; height: 8.5 * hostWindow.s }
                        MouseArea { anchors.fill: parent; onClicked: hostWindow.ctxTaskIdx = -1 }
                    }
                }

                Row {
                    width: parent.width
                    spacing: 5 * hostWindow.s

                    Repeater {
                        model: [
                            { label: Bridge.tr.end_task || "Sonlandır", act: "term", danger: true },
                            { label: Bridge.tr.force_kill || "Zorla", act: "kill", danger: true },
                            { label: Bridge.tr.pause_task || "Duraklat", act: "pause", danger: false },
                            { label: Bridge.tr.resume_task || "Devam", act: "resume", danger: false },
                            { label: Bridge.tr.settings || "Ayarlar", act: "settings", danger: false }
                        ]
                        Rectangle {
                            width: (parent.width - 20 * hostWindow.s) / 5
                            height: 25 * hostWindow.s
                            radius: 7 * hostWindow.s
                            color: modelData.danger ? Qt.rgba(239/255, 68/255, 68/255, 0.25) : Qt.rgba(1, 1, 1, 0.08)
                            border.width: modelData.danger ? 1 : 0
                            border.color: Qt.rgba(239/255, 68/255, 68/255, 0.45)

                            Text {
                                anchors.centerIn: parent
                                text: modelData.label
                                color: modelData.danger ? "#f87171" : Bridge.textColor
                                font.pixelSize: 8.6 * hostWindow.s
                                font.bold: true
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: {
                                    if (modelData.act === "settings") {
                                        hostWindow.ctxTaskIdx = -1;
                                        Bridge.openGuiSettings();
                                    } else {
                                        var pcsv = String(hostWindow.ctxTaskData.pidsCsv || "");
                                        hostWindow.ctxTaskIdx = -1;
                                        Bridge.taskAction(pcsv, modelData.act);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
