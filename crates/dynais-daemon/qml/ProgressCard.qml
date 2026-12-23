import QtQuick
import QtQuick.Window

Item {
    required property var hostWindow
    id: card
    readonly property var task: Bridge.progressTask
    readonly property bool expanded: hostWindow.mode === "media_expanded"
    readonly property bool transfer: task.kind === "transfer"
    readonly property string phase: task.phase || ""
    readonly property bool finished: ["completed", "failed", "cancelled", "ended"].indexOf(phase) >= 0
    readonly property string phaseLabel: phase === "operation" && task.reported_title ? task.reported_title
        : Bridge.tr["progress_" + phase]
        || (transfer ? Bridge.tr.progress_transfer : Bridge.tr.progress_update)
    readonly property string heading: (task.manager ? task.manager + " · " : "") + phaseLabel
    readonly property real percentage: hostWindow.progressPercentage(task)
    readonly property string percentLabel: percentage >= 0 ? Math.floor(percentage) + "%" : ""
    readonly property string quantity: pair(task.done_bytes, task.total_bytes, true)
    readonly property string itemCount: {
        const count = pair(task.done_items, task.total_items, false);
        return count ? count + " " + (transfer ? Bridge.tr.progress_files : Bridge.tr.progress_packages) : "";
    }
    readonly property string speed: valid(task.rate) ? bytes(task.rate) + "/s" : ""
    readonly property string remaining: valid(task.eta) ? duration(task.eta) : ""

    function valid(n) {
        return typeof n === "number" && isFinite(n) && n >= 0;
    }
    function bytes(n) {
        const units = ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"];
        let i = 0;
        while (n >= 1024 && i < units.length - 1) {
            n /= 1024;
            i++;
        }
        return n.toLocaleString(Qt.locale(), "f", i && n < 10 && n % 1 > 0.05 ? 1 : 0) + " " + units[i];
    }
    function pair(done, total, size) {
        const a = valid(done) ? (size ? bytes(done) : String(done)) : "";
        const b = valid(total) ? (size ? bytes(total) : String(total)) : "";
        if (b) return (a || "…") + "/" + b;
        return a;
    }
    function duration(seconds) {
        const whole = Math.ceil(seconds);
        const hours = Math.floor(whole / 3600);
        const mins = Math.floor(whole % 3600 / 60);
        const secs = whole % 60;
        return (hours ? hours + ":" + ("0" + mins).slice(-2) : mins) + ":" + ("0" + secs).slice(-2);
    }

    Accessible.role: Accessible.ProgressBar
    Accessible.name: heading
    Accessible.description: [task.name, task.destination, percentLabel, quantity, itemCount, speed,
        remaining ? Bridge.tr.progress_remaining + " " + remaining : ""].filter(Boolean).join(", ")

    Row {
        id: header
        height: (card.expanded ? 13 : 14) * hostWindow.s
        anchors.left: parent.left
        anchors.leftMargin: (card.expanded ? 20 : 9) * hostWindow.s
        anchors.right: parent.right
        anchors.rightMargin: anchors.leftMargin
        anchors.verticalCenter: card.expanded || hostWindow.compactUpdate ? undefined : parent.verticalCenter
        y: card.expanded ? 7 * hostWindow.s : 5 * hostWindow.s
        spacing: 5 * hostWindow.s
        SysIcon {
            hostWindow: card.hostWindow
            width: (card.expanded ? 13 : 14) * hostWindow.s
            height: width
            anchors.verticalCenter: parent.verticalCenter
            kind: card.task.kind || "transfer"
            iconColor: "#ffffff"
        }
        Text {
            anchors.verticalCenter: parent.verticalCenter
            width: Math.max(0, header.width - (card.expanded ? 13 : 14) * hostWindow.s - share.width - header.spacing * 2)
            text: card.heading
            textFormat: Text.PlainText
            elide: Text.ElideRight
            color: "#ffffff"
            style: Text.Outline
            styleColor: "#262a32"
            font.pixelSize: (card.expanded ? 10.5 : hostWindow.compactUpdate ? 11 : Bridge.fontSize) * hostWindow.s
            font.bold: true
        }
        Text {
            id: share
            anchors.verticalCenter: parent.verticalCenter
            text: card.percentLabel || (card.finished ? "" : "…")
            color: "#ffffff"
            style: Text.Outline
            styleColor: "#262a32"
            font.pixelSize: (card.expanded || hostWindow.compactUpdate ? 11 : Bridge.fontSize) * hostWindow.s
            font.bold: true
        }
    }

    Text {
        visible: card.expanded || hostWindow.compactUpdate
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.margins: (card.expanded ? 20 : 16) * hostWindow.s
        y: 22 * hostWindow.s
        horizontalAlignment: card.expanded ? Text.AlignLeft : Text.AlignHCenter
        text: card.task.name || (card.transfer && !card.finished ? Bridge.tr.progress_calculating : "")
        textFormat: Text.PlainText
        elide: card.expanded ? Text.ElideMiddle : Text.ElideRight
        color: "#f2f4f8"
        font.pixelSize: (card.expanded ? 12 : 11) * hostWindow.s
        font.bold: true
    }

    Loader {
        anchors.fill: parent
        active: card.expanded
        sourceComponent: Item {
            anchors.fill: parent
            anchors.leftMargin: 20 * hostWindow.s
            anchors.rightMargin: 20 * hostWindow.s
            Text {
                anchors.left: parent.left
                anchors.right: parent.right
                y: 38 * hostWindow.s
                text: card.task.destination || ""
                textFormat: Text.PlainText
                elide: Text.ElideMiddle
                color: "#b8c1cd"
                font.pixelSize: 10 * hostWindow.s
            }
            Row {
                y: 53 * hostWindow.s
                anchors.left: parent.left
                anchors.right: parent.right
                spacing: 0
                Text {
                    width: Math.max(0, parent.width - counters.width - 4 * hostWindow.s)
                    text: [card.quantity, card.speed].filter(Boolean).join("  ·  ")
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    color: "#e2e8f0"
                    font.pixelSize: 9 * hostWindow.s
                }
                Text {
                    id: counters
                    width: Math.min(implicitWidth, parent.width * 0.52)
                    text: [card.itemCount, card.remaining ? Bridge.tr.progress_remaining + " " + card.remaining : ""].filter(Boolean).join("  ·  ")
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    color: "#cbd5e1"
                    font.pixelSize: 9 * hostWindow.s
                    horizontalAlignment: Text.AlignRight
                }
            }
        }
    }
}
