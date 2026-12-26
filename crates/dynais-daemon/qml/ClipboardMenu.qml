import QtQuick

Column {
    id: menu
    required property var hostWindow
    readonly property real u: hostWindow.s
    spacing: 7 * u
    property string filter: ""
    property var editing: 0
    function finishEditing() {
        editing = 0
        draft.clear()
    }
    Connections {
        target: Clips
        function onChanged() {
            if (menu.editing && !Clips.editableText(menu.editing)) menu.finishEditing()
        }
    }
    Component.onCompleted: Clips.probePaste(true)
    Component.onDestruction: Clips.probePaste(false)
    DeskHeader {
        width: parent.width
        hostWindow: menu.hostWindow
        title: Bridge.tr.desk_clip + "  ·  " + Clips.count
        action: !Bridge.clipboardHistory ? Bridge.tr.settings : Clips.paused ? Bridge.tr.resume_task : Bridge.tr.pause_task
        highlighted: !Bridge.clipboardHistory || Clips.paused
        onClicked: Bridge.clipboardHistory ? Clips.togglePause() : Bridge.openGuiSettings()
    }
    Text {
        visible: !Bridge.clipboardHistory || (!Clips.available && !Clips.paused)
        width: parent.width
        textFormat: Text.PlainText
        text: Bridge.clipboardHistory ? Bridge.tr.desk_unavailable : Bridge.tr.desk_keep + "   ·   " + Bridge.tr.off
        font.pixelSize: 12 * menu.u
        color: Bridge.textColor
        horizontalAlignment: Text.AlignHCenter
    }
    Row {
        visible: Bridge.clipboardHistory
        width: parent.width
        spacing: 6 * menu.u
        Rectangle {
            width: parent.width - 96 * menu.u
            height: 27 * menu.u
            radius: hostWindow.look.win10 ? 0 : 9 * menu.u
            color: Qt.rgba(1,1,1,0.09)
            Text {
                visible: !input.text
                anchors.centerIn: parent
                text: Bridge.tr.desk_search
                color: Bridge.textColor
                opacity: 0.65
                font.pixelSize: 11 * menu.u
                textFormat: Text.PlainText
            }
            TextInput {
                id: input
                anchors.fill: parent
                anchors.leftMargin: 8 * menu.u
                anchors.rightMargin: 8 * menu.u
                color: Bridge.textColor
                clip: true
                maximumLength: 128
                font.pixelSize: 12 * menu.u
                verticalAlignment: TextInput.AlignVCenter
                Accessible.name: Bridge.tr.desk_search
                Keys.onEscapePressed: Bridge.closeSubMenu()
            }
        }
        LiveButton {
            hostWindow: menu.hostWindow
            label: Bridge.tr.desk_clear
            width: 90 * menu.u
            onClicked: { input.clear(); Clips.clear() }
        }
    }
    Row {
        width: parent.width
        visible: Bridge.clipboardHistory && !menu.editing
        spacing: 4 * menu.u
        Repeater {
            model: [
                { key: "", label: Bridge.tr.clip_all },
                { key: "url", label: "URL" },
                { key: "text", label: Bridge.tr.clip_text },
                { key: "image", label: Bridge.tr.clip_image }
            ]
            LiveButton {
                required property var modelData
                hostWindow: menu.hostWindow
                width: (menu.width - 12 * menu.u) / 4
                highlighted: menu.filter === modelData.key
                label: modelData.label
                onClicked: menu.filter = modelData.key
            }
        }
    }
    Column {
        visible: !!menu.editing
        width: parent.width
        spacing: 6 * menu.u
        Rectangle {
            width: parent.width
            height: 110 * menu.u
            radius: hostWindow.look.win10 ? 0 : 9 * menu.u
            color: Qt.rgba(1,1,1,0.09)
            border.width: draft.activeFocus ? menu.u : 0
            border.color: Bridge.textColor
            Flickable {
                id: scroll
                anchors.fill: parent
                anchors.margins: 7 * menu.u
                clip: true
                contentWidth: width
                contentHeight: Math.max(height, draft.contentHeight)
                TextEdit {
                    id: draft
                    width: scroll.width
                    height: scroll.contentHeight
                    wrapMode: TextEdit.Wrap
                    textFormat: TextEdit.PlainText
                    font.pixelSize: 12 * menu.u
                    color: Bridge.textColor
                    selectByMouse: true
                    Accessible.name: Bridge.tr.clip_edit_copy
                    Keys.onEscapePressed: menu.finishEditing()
                    onCursorRectangleChanged: {
                        const r = cursorRectangle
                        if (r.y < scroll.contentY) scroll.contentY = r.y
                        else if (r.y + r.height > scroll.contentY + scroll.height)
                            scroll.contentY = r.y + r.height - scroll.height
                    }
                }
            }
        }
        Row {
            width: parent.width
            spacing: 5 * menu.u
            LiveButton {
                hostWindow: menu.hostWindow
                width: (menu.width - 5 * menu.u) * 0.4
                label: Bridge.tr.btn_cancel
                onClicked: menu.finishEditing()
            }
            LiveButton {
                hostWindow: menu.hostWindow
                width: (menu.width - 5 * menu.u) * 0.6
                label: Bridge.tr.clip_edit_copy
                highlighted: true
                enabled: draft.length > 0 && draft.length <= 32768
                onClicked: if (Clips.copyEdited(menu.editing, draft.text)) {
                    menu.finishEditing()
                    Bridge.closeSubMenu()
                }
            }
        }
    }
    Text {
        textFormat: Text.PlainText
        visible: !menu.editing && Bridge.clipboardHistory && (Clips.available || Clips.paused) && results.count === 0
        width: parent.width
        horizontalAlignment: Text.AlignHCenter
        text: input.text || menu.filter ? Bridge.tr.no_matches : Bridge.tr.clip_empty
        font.pixelSize: 12 * menu.u
        color: Bridge.textColor
    }
    ListView {
        id: results
        width: parent.width
        height: Math.min(count, 5) * 36 * menu.u
        visible: !menu.editing && height > 0
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        model: {
            const revision = Clips.revision
            return Clips.search(input.text, menu.filter)
        }
        delegate: Row {
            id: entry
            required property var modelData
            width: results.width
            height: 36 * menu.u
            spacing: 5 * menu.u
            Rectangle {
                visible: !!entry.modelData.color
                width: 14 * menu.u
                height: width
                anchors.verticalCenter: parent.verticalCenter
                radius: hostWindow.look.win10 ? 0 : 3 * menu.u
                border.width: menu.u
                border.color: Bridge.textColor
                color: entry.modelData.color || "transparent"
            }
            LiveButton {
                width: parent.width - (145 + (entry.modelData.editable ? 32 : 0)
                    + (entry.modelData.color ? 19 : 0)) * menu.u
                hostWindow: menu.hostWindow
                preview: true
                label: parent.modelData.preview
                Accessible.name: Bridge.tr.desk_copy + " " + label
                onClicked: { Clips.restore(parent.modelData.id); Bridge.closeSubMenu() }
            }
            LiveButton {
                width: 27 * menu.u
                hostWindow: menu.hostWindow
                visible: entry.modelData.editable
                label: "✎"
                Accessible.name: Bridge.tr.clip_edit_copy
                onClicked: {
                    const text = Clips.editableText(entry.modelData.id)
                    if (!text) return
                    menu.editing = entry.modelData.id
                    draft.text = text
                    draft.forceActiveFocus()
                }
            }
            LiveButton {
                width: 57 * menu.u
                hostWindow: menu.hostWindow
                label: Clips.canPaste ? Bridge.tr.desk_paste : Bridge.tr.desk_copy
                onClicked: {
                    if (Clips.canPaste) Clips.paste(parent.modelData.id)
                    else Clips.restore(parent.modelData.id)
                    Bridge.closeSubMenu()
                }
            }
            LiveButton {
                width: 78 * menu.u
                hostWindow: menu.hostWindow
                label: parent.modelData.pinned ? Bridge.tr.desk_unpin : Bridge.tr.desk_pin
                highlighted: parent.modelData.pinned
                onClicked: Clips.pin(parent.modelData.id)
            }
        }
    }
}
