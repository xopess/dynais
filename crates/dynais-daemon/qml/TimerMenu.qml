import QtQuick

Column {
    id: menu
    required property var hostWindow
    readonly property real u: hostWindow.s
    readonly property int tab: Bridge.timing.selected
    readonly property var counter: Bridge.timing.counters[tab]
    readonly property bool running: counter.start != null
    spacing: 8 * u
    Row {
        width: parent.width
        spacing: 4 * menu.u
        LiveButton {
            hostWindow: menu.hostWindow
            label: Bridge.rtl ? "›" : "‹"
            Accessible.name: Bridge.tr.back
            width: 26 * menu.u
            onClicked: Bridge.closeSubMenu()
        }
        Repeater {
            model: [Bridge.tr.live_timer, Bridge.tr.live_pomo, Bridge.tr.live_watch]
            LiveButton {
                required property string modelData
                required property int index
                hostWindow: menu.hostWindow
                width: (menu.width - 38 * menu.u) / 3
                label: modelData
                highlighted: menu.tab === index
                onClicked: Bridge.timerAction("tab", index)
            }
        }
    }
    Rectangle {
        width: parent.width
        height: 75 * menu.u
        radius: hostWindow.look.win10 ? 0 : 14 * menu.u
        color: Qt.rgba(menu.hostWindow.accentCol.r, menu.hostWindow.accentCol.g, menu.hostWindow.accentCol.b, 0.1)
        TimeReadout {
            id: face
            hostWindow: menu.hostWindow
            modeIndex: menu.tab
            width: parent.width
            height: 49 * menu.u
            anchors.verticalCenter: parent.verticalCenter
            anchors.verticalCenterOffset: status.text ? -8 * menu.u : 0
            font.pixelSize: 32 * menu.u
        }
        Text {
            textFormat: Text.PlainText
            id: status
            width: parent.width - 12 * menu.u
            horizontalAlignment: Text.AlignHCenter
            fontSizeMode: Text.Fit
            minimumPixelSize: 9 * menu.u
            elide: Text.ElideRight
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 8 * menu.u
            text: (menu.counter.finished ? Bridge.tr.live_done : "") +
                  (menu.tab === 1 ? (menu.counter.finished ? " · " : "") +
                   (Bridge.timing.rest ? Bridge.tr.live_break : Bridge.tr.live_focus) + "  " +
                   (Bridge.timing.round + (Bridge.timing.rest ? 0 : 1)) +
                   "   ·   ✓ " + Bridge.timing.round : "")
            color: menu.hostWindow.accentCol
            font.pixelSize: 11 * menu.u
        }
    }
    Row {
        visible: menu.tab === 0
        enabled: !menu.running
        width: parent.width
        spacing: 4 * menu.u
        Repeater {
            model: [1,5,10,15,30]
            LiveButton {
                required property int modelData
                width: (menu.width - 16 * menu.u)/5
                hostWindow: menu.hostWindow
                label: modelData + " " + Bridge.tr.live_minute
                highlighted: menu.counter.duration === modelData * 60000
                onClicked: Bridge.timerAction("duration",modelData*60)
            }
        }
    }
    Row {
        visible: menu.tab === 0
        enabled: !menu.running
        width: parent.width
        spacing: 4 * menu.u
        Repeater {
            model: [-60,-1,1,60]
            LiveButton {
                required property int modelData
                hostWindow: menu.hostWindow
                width: (menu.width - 12 * menu.u)/4
                label: (modelData < 0 ? "−" : "+") + (Math.abs(modelData) === 60 ? "01:00" : "00:01")
                onClicked: Bridge.timerAction("duration",Math.max(1, Math.min(86400, menu.counter.duration/1000 + modelData)))
            }
        }
    }
    Row {
        spacing: 6 * menu.u
        width: parent.width
        property real buttonWidth: menu.tab === 2 ? (width-12*menu.u)/3 : (width-6*menu.u)/2
        LiveButton {
            hostWindow: menu.hostWindow
            width: parent.buttonWidth
            highlighted: true
            label: menu.running ? Bridge.tr.pause_task : menu.counter.elapsed && !menu.counter.finished ? Bridge.tr.resume_task : Bridge.tr.live_start
            onClicked: Bridge.timerAction("toggle",0)
        }
        LiveButton {
            hostWindow: menu.hostWindow
            width: parent.buttonWidth
            visible: menu.tab === 2
            enabled: menu.running
            label: Bridge.tr.live_lap
            onClicked: Bridge.timerAction("lap",0)
        }
        LiveButton {
            hostWindow: menu.hostWindow
            width: parent.buttonWidth
            label: Bridge.tr.live_reset
            onClicked: Bridge.timerAction("reset",0)
        }
    }
    Repeater {
        model: [Bridge.tr.live_cs,Bridge.tr.live_sound]
        Item {
            required property string modelData
            required property int index
            width: menu.width
            height: 21 * menu.u
            Text {
                textFormat: Text.PlainText
                anchors.left: parent.left
                anchors.right: toggle.left
                anchors.verticalCenter: parent.verticalCenter
                color: Bridge.textColor
                font.pixelSize: 11 * menu.u
                elide: Text.ElideRight
                text: parent.modelData
            }
            MiniSwitch {
                id: toggle
                hostWindow: menu.hostWindow
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                checked: parent.index === 0 ? Bridge.timerCs : Bridge.timerSound
                Accessible.name: parent.modelData
                onToggled: Bridge.timerAction(parent.index === 0 ? "cs" : "sound", checked ? 0 : 1)
            }
        }
    }
    Row {
        visible: Bridge.timerSound
        width: menu.width
        spacing: 6 * menu.u
        LiveButton {
            objectName: "pickTimerAudio"
            hostWindow: menu.hostWindow
            width: menu.width - (resetSound.visible ? resetSound.width + 6 * menu.u : 0)
            property bool unavailable: false
            label: unavailable || Bridge.timing.wavError
                ? Bridge.tr.progress_failed + " · WAV 16 bit ≤ 10 s"
                : (Bridge.timing.wav ? "✓ " : "") + Bridge.tr.live_sound + " · WAV …"
            id: chooseAudio
            onClicked: { unavailable = false; audioFile.pick("wav", false) }
            LocalFileLoader {
                id: audioFile
                onFailed: chooseAudio.unavailable = true
                onChosen: function(path, writing) { Bridge.timerAudio(path) }
            }
        }
        LiveButton {
            id: resetSound
            visible: !!Bridge.timing.wav
            width: menu.width * 0.3
            hostWindow: menu.hostWindow
            label: Bridge.tr.live_reset
            onClicked: Bridge.timerAudio("")
        }
    }
    LiveButton {
        objectName: "copyTimerLaps"
        hostWindow: menu.hostWindow
        visible: menu.tab === 2 && laps.count > 0
        width: menu.width
        label: Bridge.tr.desk_copy + " · " + Bridge.tr.live_lap + " (" + laps.count + ")"
        onClicked: {
            const rows = Bridge.timing.laps.map(function(lap) {
                return "#" + lap[0] + "\t" + face.format(lap[1],true,false) + "\t+" + face.format(lap[2],true,false)
            })
            Bridge.copyText(rows.join("\n"))
        }
    }
    ListView {
        visible: menu.tab === 2 && count > 0
        width: parent.width
        id: laps
        readonly property real lineHeightPx: Math.ceil(lapMetrics.height + 6 * menu.u)
        FontMetrics { id: lapMetrics; font.family: "monospace"; font.pixelSize: 11 * menu.u }
        height: Math.min(4, count) * lineHeightPx
        clip: true
        model: Bridge.timing.laps.slice().reverse()
        delegate: Text {
            textFormat: Text.PlainText
            required property var modelData
            width: menu.width
            height: laps.lineHeightPx
            Component.onCompleted: if (font.features !== undefined) font.features = { "tnum": 1 }
            verticalAlignment: Text.AlignVCenter
            font.pixelSize: 11 * menu.u
            font.family: "monospace"
            color: Bridge.textColor
            horizontalAlignment: Text.AlignHCenter
            text: "#" + modelData[0] + "    " + face.format(modelData[1],true,false) + "    +" + face.format(modelData[2],true,false)
        }
    }
}
