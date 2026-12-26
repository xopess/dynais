import QtQuick

ListView {
    id: jobs
    required property var hostWindow
    readonly property real u: hostWindow.s
    readonly property bool exposed: visible && Live.exposed && hostWindow.effectsVisible && !hostWindow.isSearching
    property double now: Live.bootMs()
    model: Live.commands
    height: Math.min(count, 3) * 42 * u
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    onModelChanged: { now = Live.bootMs(); positionViewAtBeginning() }
    function elapsed(ms, precise) {
        const sec = Math.floor(ms / 1000)
        return Math.floor(sec / 60).toString().padStart(2, "0") + ":" +
            (sec % 60).toString().padStart(2, "0") +
            (precise ? "." + (Math.floor(ms / 10) % 100).toString().padStart(2, "0") : "")
    }
    Timer {
        running: jobs.exposed && Live.commands.some(c => !c.kind)
        interval: 1000
        repeat: true
        onTriggered: jobs.now = Live.bootMs()
    }
    delegate: Item {
        id: row
        required property var modelData
        width: jobs.width
        height: 42 * jobs.u
        readonly property bool complete: !!modelData.kind
        readonly property bool ok: modelData.kind === 1 && modelData.code === 0
        readonly property color tint: complete ? (ok ? "#56df92" : "#ff747c") : jobs.hostWindow.accentCol
        Rectangle {
            width: row.width
            height: 38 * jobs.u
            radius: jobs.hostWindow.look.win10 ? 0 : 13 * jobs.u
            color: Bridge.bgColor
            border.color: Qt.rgba(row.tint.r, row.tint.g, row.tint.b, 0.55)
            Text {
                id: name
                anchors.left: parent.left
                anchors.leftMargin: 11 * jobs.u
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - result.width - 29 * jobs.u
                text: jobs.hostWindow.prefixed(row.complete ? (row.ok ? "✓" : "×") : "›_", row.modelData.label)
                textFormat: Text.PlainText
                color: row.tint
                font.pixelSize: 12 * jobs.u
                font.bold: true
                elide: Text.ElideRight
            }
            Text {
                id: result
                anchors.right: parent.right
                anchors.rightMargin: 10 * jobs.u
                anchors.verticalCenter: parent.verticalCenter
                width: Math.min(implicitWidth, 173 * jobs.u)
                text: row.complete ? (row.modelData.kind === 2 ? Bridge.tr.cmd_signal :
                       row.modelData.kind === 3 ? Bridge.tr.live_error : Bridge.tr.cmd_exit) +
                       " " + row.modelData.code + "   ·   " + jobs.elapsed(row.modelData.elapsed, true)
                    : jobs.elapsed(Math.max(0, jobs.now - row.modelData.start), false)
                textFormat: Text.PlainText
                color: row.tint
                font.pixelSize: 11 * jobs.u
                minimumPixelSize: 8
                fontSizeMode: Text.Fit
                horizontalAlignment: Text.AlignRight
            }
            MouseArea {
                anchors.fill: parent
                enabled: row.complete
                onClicked: Live.dismissCommand(row.modelData.id)
            }
        }
        Timer {
            interval: 6000
            running: row.complete && jobs.exposed && row.visible
            onTriggered: Live.dismissCommand(row.modelData.id)
        }
    }
}
