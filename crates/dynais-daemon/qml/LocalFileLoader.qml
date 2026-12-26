import QtQuick
Loader {
    id: picker
    signal chosen(url path, bool writing)
    signal failed()
    function pick(extension, writing) {
        setSource("LocalFileChooser.qml", {extension: extension, writing: writing})
    }
    onStatusChanged: if (status === Loader.Error) { failed(); source = "" }
    Connections {
        target: picker.item
        function onAccepted() {
            const url = picker.item.selectedFile
            if (url.toString().length) picker.chosen(url, picker.item.writing)
            picker.source = ""
        }
        function onRejected() { picker.source = "" }
    }
}
