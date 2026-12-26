import QtQuick
import QtQuick.Layouts

M3Card {
    id: editor
    objectName: "slashSettings"
    cardTitle: Settings.tr.slash_title
    cardSub: "\u2066/timer 5m   ·   /vol 50   ·   /wifi on   ·   /clip\u2069"
    readonly property var entries: Settings.cfg.slash_commands || []
    property string original: ""
    readonly property string commandName: nameField.value.trim().toLowerCase().replace(/^\//, "")
    readonly property bool editing: original !== ""
    readonly property bool validName: /^[a-z][a-z0-9_-]{0,31}$/.test(commandName)
        && Settings.cfg.reserved_commands.indexOf(commandName) < 0
        && (original === commandName || !entries.some(item => item.name === commandName))
    readonly property bool valid: validName && Array.from(symbol.value).length <= 4 && script.value.trim().length > 0
        && (editing || entries.length < Settings.cfg.command_limit)
        && !/[\u0000-\u001f\u007f-\u009f\u061c\u200e\u200f\u202a-\u202e\u2066-\u2069]/.test(
            script.value + description.value + symbol.value)

    function selectEntry(item) {
        original = item ? item.name : ""
        nameField.value = original
        description.value = item ? item.description : ""
        symbol.value = item ? item.icon : ""
        script.value = item ? item.command : ""
        ask.checked = item ? item.confirm : true
    }

    M3ToggleRow {
        hostWindow: editor.hostWindow
        label: Settings.tr.slash_ask + "  ·  \u2066/shutdown, /reboot, /logout, /kill\u2069"
        checked: Settings.cfg.confirm_power_commands !== false
        onToggled: Settings.setBoolKey("confirm_power_commands", checked)
    }
    Repeater {
        model: editor.entries
        M3Btn {
            required property var modelData
            Layout.fillWidth: true
            hostWindow: editor.hostWindow
            kind: editor.original === modelData.name ? "filled" : "tonal"
            text: (modelData.icon || "") + "  \u2066/" + modelData.name + "\u2069  " + modelData.description
            onClicked: editor.selectEntry(modelData)
        }
    }
    RowLayout {
        Layout.fillWidth: true
        ShortcutField {
            id: nameField
            objectName: "slashName"
            hostWindow: editor.hostWindow
            label: Settings.tr.slash_name + "  /"
            limit: 33
            hint: "/demo"
        }
        ShortcutField {
            id: symbol
            objectName: "slashIcon"
            hostWindow: editor.hostWindow
            label: Settings.tr.slash_icon
            limit: 8
            hint: "★"
        }
    }
    Text {
        Layout.fillWidth: true
        visible: nameField.value !== "" && !editor.validName
        color: editor.hostWindow.look.light ? "#952139" : "#ffc3be"
        text: Settings.cfg.reserved_commands.indexOf(editor.commandName) >= 0
            || editor.entries.some(item => item.name === editor.commandName)
            ? "\u2066/" + editor.commandName + "\u2069  ·  " + Settings.tr.slash_unavailable
            : Settings.tr.slash_name + "  \u2066[a-z][a-z0-9_-]   ·   1–32\u2069"
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
    }
    ShortcutField {
        id: description
        objectName: "slashDescription"
        hostWindow: editor.hostWindow
        label: Settings.tr.slash_desc
        limit: 96
    }
    ShortcutField {
        id: script
        objectName: "slashCommand"
        hostWindow: editor.hostWindow
        label: Settings.tr.slash_script + "  ·  /bin/sh"
        limit: 512
        hint: "xdg-open ~/Documents"
    }
    M3ToggleRow {
        id: ask
        hostWindow: editor.hostWindow
        label: Settings.tr.slash_ask
        checked: true
    }
    GridLayout {
        columns: editor.hostWindow.compact ? 1 : 3
        Layout.fillWidth: true
        M3Btn {
            objectName: "slashSave"
            Layout.fillWidth: true
            Layout.preferredWidth: 1
            hostWindow: editor.hostWindow
            kind: "filled"
            enabledBtn: editor.valid
            text: editor.editing ? Settings.tr.slash_save : "+  " + Settings.tr.slash_save
            onClicked: {
                Settings.editSlash(editor.original, {name: editor.commandName, description: description.value.trim(),
                    icon: symbol.value.trim(), command: script.value, confirm: ask.checked})
                editor.selectEntry(null)
            }
        }
        M3Btn {
            Layout.fillWidth: true
            Layout.preferredWidth: 1
            hostWindow: editor.hostWindow
            text: Settings.tr.btn_cancel
            onClicked: editor.selectEntry(null)
        }
        M3Btn {
            objectName: "slashDelete"
            Layout.fillWidth: true
            Layout.preferredWidth: 1
            hostWindow: editor.hostWindow
            visible: editor.editing
            text: Settings.tr.slash_delete
            kind: "error"
            onClicked: {
                Settings.editSlash(editor.original, {})
                editor.selectEntry(null)
            }
        }
    }
}
