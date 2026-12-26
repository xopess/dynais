import QtQuick

Column {
    id: menu
    required property var hostWindow
    readonly property real u: hostWindow.s
    readonly property int firstRow: Math.max(0, Math.floor((list.contentY - list.originY) / (74 * u)))
    readonly property int lastRow: Math.min(16, Math.ceil((list.contentY - list.originY) / (74 * u)) + 3)
    spacing: 7 * u
    DeskHeader {
        width: parent.width
        hostWindow: menu.hostWindow
        action: Bridge.tr.refresh
        busy: Live.widgets.some(row => row.busy)
        onClicked: Live.refreshWidgets()
        title: Bridge.tr.widgets + (list.count ? "  ·  " + list.count : "")
    }
    Text {
        visible: list.count === 0
        width: menu.width
        height: 72 * menu.u
        text: Bridge.tr.widgets_empty + "\n" + Bridge.tr.settings + "  ·  " + Bridge.tr.widgets
        textFormat: Text.PlainText
        color: Bridge.textColor
        opacity: 0.8
        font.pixelSize: 12 * menu.u
        wrapMode: Text.Wrap
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
    }
    ListView {
        id: list
        width: parent.width
        visible: count > 0
        height: Math.min(count, 3) * 74 * menu.u
        model: Live.widgets
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        delegate: DataCard {
            id: entry
            required property var modelData
            width: list.width
            hostWindow: menu.hostWindow
            sourceLabel: "◇  " + modelData.id + "   ·   " + modelData.domain + (modelData.busy ? "  …" : "")
            readonly property string info: modelData.needsSecret ? Bridge.tr.widget_secret :
                modelData.error ? Bridge.tr.widget_retry : modelData.ipc ? "IPC  …" : "…"
            dataRow: modelData.card ? (modelData.error ? Object.assign({}, modelData.card, { badge: Bridge.tr.widget_stale }) : modelData.card) :
                ({ title: modelData.needsSecret ? entry.info : modelData.name,
                   subtitle: modelData.needsSecret ? "dynais-ctl widget secret " + modelData.id + " < …" : entry.info })
        }
    }
}
