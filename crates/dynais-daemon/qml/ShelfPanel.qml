import QtQuick

Rectangle {
    id: panel
    required property var hostWindow
    readonly property real u: hostWindow.s
    property string sourceId: ""
    readonly property var folders: Shelf.items.filter(entry => entry.dir)
    readonly property bool choosing: !!sourceId && folders.length > 0
    readonly property bool closeable: Shelf.names.length > 0 || hostWindow.shelfRequested
    width: 292 * u
    height: (43 + (Shelf.names.length ? 6 + 44 * Math.min(entries.count, 3) : 0)) * u
    readonly property bool groupDrag: Shelf.items.length > 0 && Shelf.items.every(item => item.local)
    function sizeText(bytes) {
        const unit = bytes >= 1073741824 ? 3 : bytes >= 1048576 ? 2 : bytes >= 1024 ? 1 : 0
        return Number(bytes / Math.pow(1024, unit)).toLocaleString(Qt.locale(Bridge.localeCode), "f", unit ? 1 : 0)
            + " " + ["B", "KiB", "MiB", "GiB"][unit]
    }
    radius: hostWindow.look.win10 ? 0 : 15 * u
    color: Bridge.bgColor
    border.color: Qt.rgba(1,1,1,0.2)
    scale: 1
    Component.onCompleted: if (!Bridge.reduceMotion) reveal.start()
    NumberAnimation { id: reveal; target: panel; property: "scale"; from: 0.9; to: 1; duration: 140; easing.type: Easing.OutQuad }
    component DragItem: Rectangle {
        required property string label
        required property int fileIndex
        property string detail: ""
        property string thumbnail: ""
        height: (detail ? 40 : 27) * panel.u
        color: Qt.rgba(1,1,1,0.11)
        radius: hostWindow.look.win10 ? 0 : 8 * panel.u
        id: dragRow
        Accessible.role: Accessible.ListItem
        Accessible.name: label + " " + detail
        Image {
            id: preview
            anchors.left: parent.left
            anchors.leftMargin: 4 * panel.u
            anchors.verticalCenter: parent.verticalCenter
            source: dragRow.thumbnail
            asynchronous: true
            cache: false
            fillMode: Image.PreserveAspectFit
            width: dragRow.thumbnail ? 32 * panel.u : 0
            height: width
        }
        Column {
            anchors.left: preview.right
            anchors.right: parent.right
            anchors.leftMargin: 4 * panel.u
            anchors.rightMargin: 8 * panel.u
            anchors.verticalCenter: parent.verticalCenter
            Text {
                width: parent.width
                color: Bridge.textColor
                textFormat: Text.PlainText
                text: dragRow.label
                horizontalAlignment: dragRow.detail ? Text.AlignLeft : Text.AlignHCenter
                font.pixelSize: 11 * panel.u
                elide: Text.ElideMiddle
                maximumLineCount: 1
            }
            Text {
                width: parent.width
                visible: !!dragRow.detail
                color: Bridge.textColor
                textFormat: Text.PlainText
                text: dragRow.detail
                horizontalAlignment: Text.AlignLeft
                font.pixelSize: 10 * panel.u
                elide: Text.ElideRight
            }
        }
        MouseArea {
            anchors.fill: parent
            enabled: !panel.choosing && (parent.fileIndex >= 0 || panel.groupDrag)
            cursorShape: Qt.OpenHandCursor
            property point origin
            property bool started: false
            onPressed: mouse => { origin = Qt.point(mouse.x,mouse.y); started = false }
            onPositionChanged: mouse => {
                if (pressed && !started && Math.hypot(mouse.x-origin.x, mouse.y-origin.y) >= Qt.styleHints.startDragDistance) {
                    started = true
                    Shelf.drag(parent.fileIndex, panel.hostWindow)
                }
            }
        }
    }
    Column {
        anchors.fill: parent
        anchors.margins: 8 * panel.u
        spacing: 6 * panel.u
        Row {
            width: parent.width
            spacing: 6 * panel.u
            DragItem {
                width: parent.width - (panel.closeable ? 83 * panel.u : 0)
                label: panel.choosing ? Bridge.tr.shelf_copy_to : Shelf.names.length ? (panel.groupDrag ? Bridge.tr.desk_drag : Bridge.tr.desk_shelf)
                    + "  ·  " + Number(Shelf.names.length).toLocaleString(Qt.locale(Bridge.localeCode), "f", 0) : Bridge.tr.desk_drop
                fileIndex: -1
            }
            LiveButton {
                visible: panel.closeable
                hostWindow: panel.hostWindow
                width: 77 * panel.u
                label: !panel.choosing && Shelf.names.length ? Bridge.tr.desk_clear : Bridge.tr.btn_cancel
                onClicked: {
                    if (panel.choosing) { panel.sourceId = ""; return }
                    hostWindow.shelfRequested = false
                    if (Shelf.names.length) Shelf.clear()
                }
            }
        }
        ListView {
            width: parent.width
            id: entries
            height: 44 * Math.min(count, 3) * panel.u
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            model: panel.choosing ? panel.folders : Shelf.items
            onModelChanged: positionViewAtBeginning()
            delegate: Row {
                id: shelfEntry
                required property int index
                required property var modelData
                width: entries.width
                height: 44 * panel.u
                spacing: 4 * panel.u
                readonly property bool canCopy: modelData.local && !modelData.dir && panel.folders.length > 0
                LiveButton {
                    hostWindow: panel.hostWindow
                    visible: panel.choosing
                    objectName: "copyDestination"
                    label: shelfEntry.modelData.label
                    width: entries.width
                    height: 40 * panel.u
                    onClicked: {
                        Shelf.copyTo(panel.sourceId, shelfEntry.modelData.identity)
                        panel.sourceId = ""
                    }
                }
                DragItem {
                    visible: !panel.choosing
                    fileIndex: shelfEntry.index
                    width: entries.width - (shelfEntry.canCopy ? 102 : shelfEntry.modelData.local ? 68 : 34) * panel.u
                    label: shelfEntry.modelData.label || Bridge.tr.clip_image
                    detail: shelfEntry.modelData.dir ? Bridge.tr.shelf_folder : panel.sizeText(shelfEntry.modelData.bytes)
                    thumbnail: shelfEntry.modelData.thumbnail
                }
                LiveButton {
                    hostWindow: panel.hostWindow
                    visible: shelfEntry.canCopy && !panel.choosing
                    objectName: "copyShelfFile"
                    width: 30 * panel.u
                    height: 40 * panel.u
                    label: "⧉"
                    Accessible.name: Bridge.tr.shelf_copy_to + " " + shelfEntry.modelData.label
                    onClicked: panel.sourceId = shelfEntry.modelData.identity
                }
                LiveButton {
                    hostWindow: panel.hostWindow
                    visible: !panel.choosing && shelfEntry.modelData.local
                    width: 30 * panel.u
                    height: 40 * panel.u
                    label: "↗"
                    Accessible.name: Bridge.tr.live_open + " " + shelfEntry.modelData.label
                    onClicked: Shelf.reveal(shelfEntry.index)
                }
                LiveButton {
                    hostWindow: panel.hostWindow
                    width: 30 * panel.u
                    height: 40 * panel.u
                    visible: !panel.choosing
                    label: "×"
                    Accessible.name: Bridge.tr.shelf_remove + " " + shelfEntry.modelData.label
                    onClicked: Shelf.remove(shelfEntry.index)
                }
            }
        }
    }
}
