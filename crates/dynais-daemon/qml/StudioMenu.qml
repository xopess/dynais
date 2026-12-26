import QtQuick

Column {
    id: panel
    required property var hostWindow
    readonly property real u: hostWindow.s
    readonly property bool qr: Bridge.ccSubMenu === "qr"
    readonly property bool picker: Bridge.ccSubMenu === "picker"
    property string route: Studio.routes[0]
    property string scope: "fullscreen"
    property string format: "png"
    property int delay: 0
    property bool showRoute: false
    property string bits: ""
    property bool missing: false
    width: parent.width
    spacing: 7*u
    component Press: LiveButton {
        hostWindow: panel.hostWindow
        width: panel.width
    }
    component Choices: Row {
        id: choices
        required property var options
        required property string selected
        signal chosen(string value)
        spacing: 5*panel.u
        Repeater {
            model: choices.options
            Press {
                required property string modelData
                objectName: "option_" + modelData
                width: (panel.width - (choices.options.length-1)*choices.spacing)/choices.options.length
                label: Bridge.tr[modelData] || (isNaN(Number(modelData)) ? modelData.toUpperCase() : (modelData === "0" ? "0 " + Bridge.tr.unit_sec : modelData + " " + Bridge.tr.unit_sec))
                highlighted: modelData === choices.selected
                onClicked: choices.chosen(modelData)
            }
        }
    }
    Choices {
        visible: !panel.qr && !panel.picker
        options: ["region","window","fullscreen"]
        selected: panel.scope
        onChosen: value => panel.scope = value
    }
    Choices {
        visible: !panel.qr && !panel.picker
        options: ["png","gif","webm"]
        selected: panel.format
        onChosen: value => panel.format = value
    }
    Choices {
        visible: !panel.qr && !panel.picker
        options: ["0","3","5","10"]
        selected: String(panel.delay)
        onChosen: value => panel.delay = Number(value)
    }
    Press {
        visible: !panel.qr
        objectName: "captureStart"
        height: 34*panel.u
        label: Studio.busy ? (Studio.recording ? "■  " + Bridge.tr.btn_cancel : Bridge.tr.btn_cancel)
            : (panel.picker ? Bridge.tr.picker : Bridge.tr.live_start)
        highlighted: true
        enabled: !Live.locked
        onClicked: {
            if (Studio.busy) Studio.stop()
            else {
                Studio.start(panel.route, panel.picker ? "fullscreen" : panel.scope, panel.picker ? "picker" : panel.format, panel.picker ? 0 : panel.delay)
                Bridge.closeControlCenter()
            }
        }
    }
    Text {
        width: parent.width
        textFormat: Text.PlainText
        color: Bridge.textColor
        font.pixelSize: 11*panel.u
        wrapMode: Text.WrapAnywhere
        horizontalAlignment: Text.AlignHCenter
        visible: (panel.qr ? panel.missing : Studio.failed)
        text: Bridge.tr.live_unavailable
    }
    Press {
        visible: !panel.picker && !panel.qr && !!Studio.result
        label: Bridge.tr.desk_copy + "  ·  " + Studio.result.split("/").pop()
        onClicked: Bridge.copyText(Studio.result)
    }
    Rectangle {
        visible: panel.picker && Studio.colors.length > 0
        width: parent.width
        height: 36*panel.u
        radius: panel.hostWindow.look.corner(10)*panel.u
        color: Studio.colors[0] || "transparent"
        border.width: 1
        border.color: Qt.rgba(1, 1, 1, 0.2)
    }
    Repeater {
        model: panel.picker ? Studio.colors : []
        Press {
            required property string modelData
            label: Bridge.tr.desk_copy + "  ·  " + modelData
            onClicked: Bridge.copyText(modelData)
        }
    }
    ToolSearch {
        id: qrInput
        visible: panel.qr && !panel.bits
        objectName: "qrTextInput"
        hostWindow: panel.hostWindow
        width: panel.width
        hint: Bridge.tr.desk_clip + " / https://…"
        input.maximumLength: 2048
        onSubmitted: if (text.trim().length > 0 && Live.exposed) Studio.textCode(text)
    }
    Press {
        visible: panel.qr
        objectName: "clipboardQr"
        enabled: Live.exposed
        label: panel.bits
            ? Bridge.tr.btn_cancel
            : (qrInput.text.trim().length > 0 ? "QR  ·  " + Bridge.tr.live_start : Bridge.tr.desk_clip + "  →  QR")
        highlighted: !panel.bits
        onClicked: {
            if (panel.bits) panel.bits = ""
            else if (qrInput.text.trim().length > 0) Studio.textCode(qrInput.text)
            else Studio.clipboardCode()
        }
    }
    Press {
        visible: panel.qr && !panel.bits
        label: "Wi-Fi  ·  " + Bridge.tr.share_wifi
        onClicked: Bridge.openSubMenu("wifi")
    }
    Connections {
        target: Studio
        function onQrReady(bitmap) {
            if (panel.qr && Live.exposed) {
                panel.bits = bitmap
                panel.missing = !bitmap
                expiry.restart()
            }
        }
    }
    Connections {
        target: Live
        function onExposureChanged() { if (!Live.exposed) panel.bits = "" }
    }
    onQrChanged: bits = ""
    Timer { id: expiry; interval: 30000; onTriggered: panel.bits = "" }
    Loader {
        visible: active
        active: panel.qr && !!panel.bits && Live.exposed
        anchors.horizontalCenter: parent.horizontalCenter
        sourceComponent: Canvas {
            objectName: "localQr"
            width: Math.floor(228*panel.u)
            height: width
            onPaint: {
                const n = Math.sqrt(panel.bits.length)
                const intSize = Math.floor(width/(n+8))
                const size = intSize > 0 ? intSize : Math.max(0.5, (width - 4) / Math.max(1, n))
                const offset = (width-size*n)/2
                const ctx = getContext("2d")
                ctx.fillStyle = "white"
                ctx.fillRect(0,0,width,height)
                ctx.fillStyle = "black"
                const cell = intSize > 0 ? size : size + 0.2
                for (let i=0; i<panel.bits.length; ++i)
                    if (panel.bits[i] === "1") ctx.fillRect(offset+i%n*size,offset+Math.floor(i/n)*size,cell,cell)
            }
        }
    }
    Text {
        visible: !panel.qr && Studio.routes.length > 1
        objectName: "toggleRoute"
        width: parent.width
        horizontalAlignment: Text.AlignHCenter
        textFormat: Text.PlainText
        text: (panel.showRoute ? "▴  " : "▾  ") + panel.route
        color: Bridge.autoLight ? "#43546a" : "#94a3b8"
        font.pixelSize: 9.2*panel.u
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: panel.showRoute = !panel.showRoute
        }
    }
    Choices {
        visible: !panel.qr && panel.showRoute && Studio.routes.length > 1
        options: Studio.routes
        selected: panel.route
        onChosen: value => { panel.route = value; panel.showRoute = false }
    }
}
