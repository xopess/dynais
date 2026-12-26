import QtQuick
import QtQuick.Window

Item {
    required property var hostWindow
    id: card
    readonly property var task: Bridge.progressTask
    readonly property bool expanded: hostWindow.mode === "media_expanded"
    readonly property bool transfer: task.kind === "transfer"
    readonly property string phase: task.phase || ""
    readonly property string control: task.control || ""
    readonly property string currentKey: task.key || ""
    readonly property bool withActions: expanded && !!control && !!task.ticket
    readonly property bool restart: control === "restart" || control === "confirm"
    property bool details: false
    onCurrentKeyChanged: details = false
    onControlChanged: details = false
    onExpandedChanged: details = false
    readonly property bool finished: ["completed", "failed", "cancelled", "ended"].indexOf(phase) >= 0
    readonly property string phaseLabel: control === "failed" && task.reported_title === "progress_exists"
        ? Bridge.tr.progress_exists
        : phase === "operation" && task.reported_title ? task.reported_title
        : Bridge.tr["progress_" + phase]
        || (transfer ? Bridge.tr.progress_transfer : Bridge.tr.progress_update)
    readonly property string heading: (task.manager ? task.manager + " · " : "") + phaseLabel
    readonly property real percentage: hostWindow.progressPercentage(task)
    readonly property string percentLabel: percentage >= 0 ? hostWindow.percent(Math.floor(percentage)) : ""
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

    function send(action) {
        if (withActions) Bridge.progressAction(currentKey, task.ticket, action)
    }
    Accessible.role: withActions ? Accessible.Grouping : Accessible.ProgressBar
    Accessible.name: heading
    Accessible.description: [task.name, task.destination, percentLabel, quantity, itemCount, speed,
        remaining ? Bridge.tr.progress_remaining + " " + remaining : ""].filter(Boolean).join(", ")

    // Keep labels readable over the brightest point of an animated fill.
    Rectangle {
        anchors.fill: parent
        radius: hostWindow.islandPill.radius
        color: "#bd09101c"
    }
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
            textFormat: Text.PlainText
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
        text: card.restart ? Bridge.tr.update_restart
            : card.task.name || (card.transfer && !card.finished ? Bridge.tr.progress_calculating : "")
        textFormat: Text.PlainText
        elide: card.expanded ? Text.ElideMiddle : Text.ElideRight
        color: "#f2f4f8"
        font.pixelSize: (card.expanded ? 12 : 11) * hostWindow.s
        font.bold: true
    }

    Loader {
        anchors.fill: parent
        active: card.expanded && (!card.withActions || card.details)
        sourceComponent: Item {
            anchors.fill: parent
            anchors.leftMargin: 20 * hostWindow.s
            anchors.rightMargin: card.withActions
                ? Math.max(36 * hostWindow.s, (card.width - 236 * hostWindow.s) / 2 + 36 * hostWindow.s)
                : 20 * hostWindow.s
            Text {
                anchors.left: parent.left
                anchors.right: parent.right
                y: 38 * hostWindow.s
                text: card.task.destination || card.task.manager || ""
                textFormat: Text.PlainText
                elide: Text.ElideMiddle
                color: "#e3ecfa"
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
    Loader {
        active: card.withActions
        anchors.horizontalCenter: parent.horizontalCenter
        width: 236 * hostWindow.s
        y: 42 * hostWindow.s
        sourceComponent: Row {
            // A second click in the same spot must never confirm a reboot.
            layoutDirection: card.control === "confirm" ? Qt.RightToLeft : Qt.LeftToRight
            spacing: 5 * hostWindow.s
            LiveButton {
                hostWindow: card.hostWindow
                objectName: "progressPrimary"
                visible: !card.details
                width: 107 * hostWindow.s
                height: 25 * hostWindow.s
                highlighted: true
                label: card.control === "running" ? Bridge.tr.pause_task
                    : card.control === "paused" ? Bridge.tr.resume_task
                    : card.control === "failed" ? Bridge.tr.progress_retry
                    : card.control === "confirm" ? Bridge.tr.slash_confirm : Bridge.tr.reboot
                onClicked: card.send(card.control === "running" ? "pause"
                    : card.control === "paused" ? "resume"
                    : card.control === "failed" ? "retry" : card.control)
            }
            LiveButton {
                hostWindow: card.hostWindow
                objectName: "progressCancel"
                ink: "#f5f8ff"
                color: "#29374c"
                border.width: hostWindow.s
                border.color: activeFocus ? ink : "#a8bcdb"
                visible: !card.details
                width: (card.restart ? 124 : 90) * hostWindow.s
                height: 25 * hostWindow.s
                label: Bridge.tr.btn_cancel
                onClicked: card.send(card.restart || card.control === "failed" ? "dismiss" : "cancel")
            }
            Item {
                visible: card.details
                width: 202 * hostWindow.s
                height: 25 * hostWindow.s
            }
            LiveButton {
                hostWindow: card.hostWindow
                objectName: "progressDetails"
                ink: "#f5f8ff"
                color: "#29374c"
                border.width: hostWindow.s
                border.color: activeFocus ? ink : "#a8bcdb"
                visible: !card.restart
                width: 29 * hostWindow.s
                height: 25 * hostWindow.s
                label: card.details ? "×" : "…"
                Accessible.name: card.details ? Bridge.tr.btn_cancel : Bridge.tr.progress_details
                onClicked: card.details = !card.details
            }
        }
    }
}
