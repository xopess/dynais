import QtQuick

ListView {
    id: list
    required property var hostWindow
    height: Math.min(count, 2) * 74 * hostWindow.s
    model: Live.activities
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    delegate: DataCard {
        required property var modelData
        width: list.width
        hostWindow: list.hostWindow
        local: true
        finished: modelData.finished
        dataRow: modelData
        sourceLabel: "dynais-ctl  ·  " + modelData.id.slice(0, 8)
    }
}
