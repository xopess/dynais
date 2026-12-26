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
            textFormat: Text.PlainText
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
                textFormat: Text.PlainText
                anchors.verticalCenter: parent.verticalCenter
                text: (Bridge.tr.net_prefix || "Ağ") + ": " + Bridge.netTotalText
                color: hostWindow.accentCol
                font.pixelSize: 9 * hostWindow.s
                font.bold: true
            }

            Rectangle {
                width: 46 * hostWindow.s
                height: 18 * hostWindow.s
                radius: hostWindow.look.win10 ? 0 : 9 * hostWindow.s
                color: Qt.rgba(1, 1, 1, 0.10)
                Text { textFormat: Text.PlainText; anchors.centerIn: parent; text: Bridge.tr.refresh || "Yenile"; color: Bridge.textColor; font.pixelSize: 8.5 * hostWindow.s; font.bold: true }
                MouseArea { anchors.fill: parent; onClicked: Bridge.refreshTaskManager() }
            }
        }
    }

    // Sortable Column Headers
    Rectangle {
        width: parent.width
        height: 20 * hostWindow.s
        radius: hostWindow.look.win10 ? 0 : 6 * hostWindow.s
        color: Qt.rgba(1, 1, 1, 0.07)

        Row {
            anchors.fill: parent
            anchors.leftMargin: 8 * hostWindow.s
            anchors.rightMargin: 8 * hostWindow.s

            Text {
                textFormat: Text.PlainText
                width: parent.width - 198 * hostWindow.s
                anchors.verticalCenter: parent.verticalCenter
                text: Bridge.tr.app_col || "Uygulama"
                color: (Bridge.autoLight ? "#43546a" : "#94a3b8")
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
                    textFormat: Text.PlainText
                    width: modelData.w * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                    horizontalAlignment: Text.AlignRight
                    text: Bridge.taskSort === modelData.key ? (modelData.label + " ▾") : modelData.label
                    color: Bridge.taskSort === modelData.key ? hostWindow.accentCol : (Bridge.autoLight ? "#43546a" : "#94a3b8")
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

    ToolSearch {
        hostWindow: viewRoot.hostWindow
        width: parent.width
        objectName: "taskSearch"
        onEdited: function(value) { hostWindow.ctxTaskIdx = -1; Bridge.taskSearch(value) }
    }
    Text {
        visible: text.length > 0
        width: parent.width
        text: Bridge.gpuText
        textFormat: Text.PlainText
        color: Bridge.textColor
        font.pixelSize: 10 * hostWindow.s
        wrapMode: Text.Wrap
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
            if (hostWindow.ctxTaskIdx >= 0 && hostWindow.ctxTaskData) {
                var targetPids = hostWindow.ctxTaskData.pidsCsv || "";
                var targetName = hostWindow.ctxTaskData.name || "";
                var found = -1;
                for (i = 0; i < rows.length; i++) {
                    if ((targetPids && rows[i].pidsCsv === targetPids) || (!targetPids && rows[i].name === targetName)) {
                        found = i;
                        break;
                    }
                }
                if (found < 0 && targetName) {
                    for (i = 0; i < rows.length; i++) {
                        if (rows[i].name === targetName) {
                            found = i;
                            break;
                        }
                    }
                }
                if (found >= 0) {
                    hostWindow.ctxTaskIdx = found;
                    hostWindow.ctxTaskData = {
                        name: rows[found].name,
                        pidsCsv: rows[found].pidsCsv,
                        tree: rows[found].tree,
                        executable: rows[found].executable
                    };
                } else {
                    hostWindow.ctxTaskIdx = -1;
                }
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
        height: (hostWindow.ctxTaskIdx >= 0 ? 68 : 158) * hostWindow.s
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
            objectName: "taskRow"+index
            width: tmListView.width
            height: 26 * hostWindow.s
            radius: hostWindow.look.win10 ? 0 : 7 * hostWindow.s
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
                        textFormat: Text.PlainText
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
                    textFormat: Text.PlainText
                    width: 44 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                    horizontalAlignment: Text.AlignRight
                    text: model.cpuText
                    color: Bridge.textColor
                    font.pixelSize: 8.8 * hostWindow.s
                }
                Text {
                    textFormat: Text.PlainText
                    width: 50 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                    horizontalAlignment: Text.AlignRight
                    text: model.memText
                    color: Bridge.textColor
                    font.pixelSize: 8.8 * hostWindow.s
                }
                Text {
                    textFormat: Text.PlainText
                    width: 54 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                    horizontalAlignment: Text.AlignRight
                    text: model.diskText
                    color: (Bridge.autoLight ? "#43546a" : "#cbd5e1")
                    font.pixelSize: 8.4 * hostWindow.s
                }
                Text {
                    textFormat: Text.PlainText
                    width: 50 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                    horizontalAlignment: Text.AlignRight
                    text: model.netText
                    color: model.netText !== "0 B/s" ? hostWindow.accentCol : (Bridge.autoLight ? "#43546a" : "#94a3b8")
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
                            hostWindow.ctxTaskData = { name: model.name, pidsCsv: model.pidsCsv, tree: model.tree, executable: model.executable };
                        }
                    } else {
                        hostWindow.ctxTaskIdx = index;
                        hostWindow.ctxTaskData = { name: model.name, pidsCsv: model.pidsCsv, tree: model.tree, executable: model.executable };
                    }
                }
                onPressAndHold: {
                    hostWindow.ctxTaskIdx = index;
                    hostWindow.ctxTaskData = { name: model.name, pidsCsv: model.pidsCsv, tree: model.tree, executable: model.executable };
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
            id: taskMenu
            property bool showTree: false
            height: (showTree ? 179 : 94) * hostWindow.s
            radius: hostWindow.look.win10 ? 0 : 10 * hostWindow.s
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
                        textFormat: Text.PlainText
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        text: (hostWindow.ctxTaskData.name || (Bridge.tr.app_col || "Görev")) + " " + (Bridge.tr.actions_suffix || "İşlemleri")
                        color: hostWindow.accentCol
                        font.pixelSize: 9.2 * hostWindow.s
                        font.bold: true
                    }
                    Rectangle {
                        width: 16 * hostWindow.s; height: 16 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 8 * hostWindow.s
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
                    LiveButton {
                        hostWindow: viewRoot.hostWindow
                        width: (parent.width - parent.spacing)/2
                        objectName: "taskTree"
                        label: Bridge.tr.task_tree
                        highlighted: taskMenu.showTree
                        onClicked: taskMenu.showTree = !taskMenu.showTree
                    }
                    LiveButton {
                        hostWindow: viewRoot.hostWindow
                        width: (parent.width - parent.spacing)/2
                        objectName: "taskLocation"
                        label: Bridge.tr.file_location
                        enabled: !!hostWindow.ctxTaskData.executable
                        onClicked: Bridge.taskLocation(hostWindow.ctxTaskData.executable)
                    }
                }
                Flickable {
                    width: parent.width
                    height: 80 * hostWindow.s
                    visible: taskMenu.showTree
                    clip: true
                    contentHeight: treeText.implicitHeight
                    boundsBehavior: Flickable.StopAtBounds
                    Text {
                        id: treeText
                        objectName: "treeText"
                        width: parent.width
                        textFormat: Text.PlainText
                        text: hostWindow.ctxTaskData.tree || ""
                        color: Bridge.textColor
                        font.pixelSize: 10.5 * hostWindow.s
                        wrapMode: Text.WrapAnywhere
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
                            radius: hostWindow.look.win10 ? 0 : 7 * hostWindow.s
                            color: modelData.danger ? Qt.rgba(239/255, 68/255, 68/255, 0.25) : Qt.rgba(1, 1, 1, 0.08)
                            border.width: modelData.danger ? 1 : 0
                            border.color: Qt.rgba(239/255, 68/255, 68/255, 0.45)

                            Text {
                                textFormat: Text.PlainText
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
