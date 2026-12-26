import QtQuick

// Avoid resolving popup, delegate and list controls for two-option fields
// and for the hidden narrow-window navigation menu.
Loader {
    id: field
    required property var hostWindow
    required property var options
    required property int selection
    required property string label
    property string role: "label"
    property string emptyText: ""
    signal picked(int index)

    visible: active
    property bool ready: false
    function sync() {
        if (!active) {
            source = ""
            return
        }
        setSource("SettingsCombo.qml", {
            hostWindow: field.hostWindow,
            model: Qt.binding(() => field.options),
            textRole: Qt.binding(() => field.role),
            selection: Qt.binding(() => field.selection),
            fieldLabel: Qt.binding(() => field.label),
            emptyText: Qt.binding(() => field.emptyText)
        })
    }
    Component.onCompleted: {
        ready = true
        sync()
    }
    onActiveChanged: if (ready) sync()
    Connections {
        target: field.item
        function onActivated(index) { field.picked(index) }
    }
}
