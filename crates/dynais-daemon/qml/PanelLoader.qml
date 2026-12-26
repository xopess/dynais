import QtQuick

// A sourceComponent reference resolves every imported page at startup.
// Resolve the resource only while visible, then release the component too.
Loader {
    required property var hostWindow
    required property url panel
    property bool initialized: false

    function updatePanel() {
        if (active) {
            if (source.toString() === "")
                setSource(panel, { "hostWindow": hostWindow })
        } else if (source.toString() !== "") {
            source = ""
        }
    }

    Component.onCompleted: {
        initialized = true
        updatePanel()
    }
    onActiveChanged: if (initialized) updatePanel()
}
