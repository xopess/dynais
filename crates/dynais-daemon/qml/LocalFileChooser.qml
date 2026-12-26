import QtQuick
import QtQuick.Dialogs
FileDialog {
    property bool writing: false
    property string extension: "ics"
    fileMode: writing ? FileDialog.SaveFile : FileDialog.OpenFile
    defaultSuffix: extension
    nameFilters: extension === "" ? [] : [extension === "ics" ? "iCalendar (*.ics *.ICS)" : "PCM 16 bit ≤ 10 s (*.wav *.WAV)"]
    Component.onCompleted: open()
}
