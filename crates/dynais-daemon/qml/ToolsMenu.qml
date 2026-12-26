import QtQuick

Column {
    id: pane
    objectName: "toolsPanel"
    required property var hostWindow
    readonly property real u: hostWindow.s
    readonly property var info: Bridge.desktopTools
    readonly property var pinnedList: info.pinned || []
    readonly property string page: Bridge.ccSubMenu
    readonly property var pages: ["note","mixer","shot","picker","qr","weather","focus","sleep","battery","sounds"]
        .filter(id => id !== "battery" || info.hasBattery)
    function profileSummary(power, light, volume, night) {
        const parts = []
        if (info.hasPowerProfiles) parts.push(power)
        if (Bridge.canAdjustBrightness) parts.push("☀ " + hostWindow.percent(light))
        parts.push("♪ " + hostWindow.percent(volume), night ? "☾" : Bridge.tr.dnd)
        return parts.join(" · ")
    }
    function isPinned(key) { return pinnedList.indexOf(key) >= 0 }
    function title(key) {
        if (key === "note") return Bridge.tr.notes
        if (key === "sounds") return Bridge.tr.sound_fx
        return Bridge.tr[key] || ""
    }
    function iconFor(key) {
        switch (key) {
        case "note": return "edit"
        case "mixer": return "volume"
        case "shot": return "bt-camera"
        case "picker": return "eye"
        case "qr": return "hotspot"
        case "weather": return "brightness"
        case "focus": return "dnd"
        case "sleep": return "music"
        case "battery": return "battery"
        case "sounds": return "bell"
        default: return "widgets"
        }
    }
    function cleanPlayerName(raw) {
        let name = String(raw || "").replace("org.mpris.MediaPlayer2.", "")
        const inst = name.indexOf(".instance")
        if (inst > 0) name = name.slice(0, inst)
        return name ? name.charAt(0).toUpperCase() + name.slice(1) : ""
    }
    width: parent.width
    spacing: 8*u
    component Action: LiveButton {
        hostWindow: pane.hostWindow
        width: pane.width
    }
    component Line: Text {
        width: pane.width
        textFormat: Text.PlainText
        font.pixelSize: 11*pane.u
        elide: Text.ElideRight
        color: Bridge.textColor
        horizontalAlignment: Text.AlignHCenter
    }
    component SubLabel: Text {
        width: pane.width
        textFormat: Text.PlainText
        font.pixelSize: 9.5*pane.u
        font.bold: true
        elide: Text.ElideRight
        color: Bridge.autoLight ? "#43546a" : "#94a3b8"
    }
    Item {
        width: pane.width
        height: 28 * pane.u
        DeskHeader {
            anchors.left: parent.left
            anchors.right: pinHeaderBtn.left
            anchors.rightMargin: 6 * pane.u
            anchors.verticalCenter: parent.verticalCenter
            hostWindow: pane.hostWindow
            title: pane.title(pane.page)
            backMenu: pane.page === "tools" ? "" : "tools"
            action: ["battery","mixer"].includes(pane.page) ? Bridge.tr.scan : ""
            onClicked: Bridge.toolAction("refresh","")
        }
        Rectangle {
            id: pinHeaderBtn
            objectName: "pinToolHeader"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            width: 26 * pane.u
            height: 26 * pane.u
            radius: pane.hostWindow.look.corner(13) * pane.u
            readonly property bool pinned: pane.isPinned(pane.page)
            color: pinned
                ? pane.hostWindow.accentCol
                : (pinHdrMa.containsMouse ? Qt.rgba(1, 1, 1, 0.18) : Qt.rgba(1, 1, 1, 0.09))
            Text {
                anchors.centerIn: parent
                text: "★"
                color: pinHeaderBtn.pinned ? pane.hostWindow.look.inkOn(pane.hostWindow.accentCol) : Bridge.textColor
                font.pixelSize: 11.5 * pane.u
            }
            PointerReveal { shell: pane.hostWindow }
            MouseArea {
                id: pinHdrMa
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: Bridge.toolAction("pin", pane.page)
            }
        }
    }
    Loader {
        width: pane.width
        sourceComponent: {
            switch(pane.page) {
            case "tools": return directory
            case "focus": return profiles
            case "battery": return health
            case "mixer": return mixer
            case "note": return notes
            case "sleep": return music
            case "sounds": return sounds
            case "picker": case "shot": case "qr": return studio
            default: return null
            }
        }
    }
    Component {
        id: directory
        EqualRows {
            columns: 2
            spacing: 6*pane.u
            entries: pane.pages
            cell: Rectangle {
                id: tile
                readonly property string modelData: parent.entry || ""
                objectName: "tool_" + modelData
                height: 40*pane.u
                radius: pane.hostWindow.look.corner(10)*pane.u
                color: tileMouse.containsMouse
                    ? Qt.rgba(pane.hostWindow.accentCol.r, pane.hostWindow.accentCol.g, pane.hostWindow.accentCol.b, 0.22)
                    : Qt.rgba(1, 1, 1, Bridge.autoLight ? 0.45 : 0.09)
                border.width: activeFocus ? pane.u : 1
                border.color: activeFocus ? pane.hostWindow.accentCol : Qt.rgba(1, 1, 1, Bridge.autoLight ? 0.25 : 0.08)
                activeFocusOnTab: true
                Accessible.role: Accessible.Button
                Accessible.name: pane.title(modelData)
                Accessible.onPressAction: Bridge.openSubMenu(modelData)
                Keys.onReturnPressed: Bridge.openSubMenu(modelData)
                Keys.onSpacePressed: Bridge.openSubMenu(modelData)
                Row {
                    anchors.fill: parent
                    anchors.leftMargin: 10*pane.u
                    anchors.rightMargin: 6*pane.u
                    spacing: 7*pane.u
                    SysIcon {
                        hostWindow: pane.hostWindow
                        anchors.verticalCenter: parent.verticalCenter
                        width: 15*pane.u
                        height: width
                        kind: pane.iconFor(tile.modelData)
                        iconColor: pane.hostWindow.accentCol
                    }
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - 49*pane.u
                        textFormat: Text.PlainText
                        text: pane.title(tile.modelData)
                        color: Bridge.textColor
                        font.pixelSize: 10.5*pane.u
                        font.bold: true
                        elide: Text.ElideRight
                    }
                    Rectangle {
                        id: tilePin
                        z: 3
                        objectName: "pin_" + tile.modelData
                        anchors.verticalCenter: parent.verticalCenter
                        width: 20*pane.u
                        height: 20*pane.u
                        radius: pane.hostWindow.look.corner(10)*pane.u
                        readonly property bool pinned: pane.isPinned(tile.modelData)
                        color: pinned
                            ? pane.hostWindow.accentCol
                            : (tilePinMa.containsMouse ? Qt.rgba(1,1,1,0.18) : "transparent")
                        Text {
                            anchors.centerIn: parent
                            text: "★"
                            color: tilePin.pinned ? pane.hostWindow.look.inkOn(pane.hostWindow.accentCol) : (Bridge.autoLight ? "#64748b" : "#94a3b8")
                            opacity: tilePin.pinned || tilePinMa.containsMouse ? 1.0 : 0.55
                            font.pixelSize: 10*pane.u
                        }
                        PointerReveal { shell: pane.hostWindow }
                        MouseArea {
                            id: tilePinMa
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Bridge.toolAction("pin", tile.modelData)
                        }
                    }
                }
                PointerReveal { shell: pane.hostWindow }
                MouseArea {
                    id: tileMouse
                    anchors.left: parent.left
                    anchors.top: parent.top
                    anchors.bottom: parent.bottom
                    anchors.right: parent.right
                    anchors.rightMargin: 26*pane.u
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Bridge.openSubMenu(tile.modelData)
                }
            }
        }
    }
    Component {
        id: profiles
        Column {
            spacing: 6*pane.u
            Repeater {
                model: [
                    { k: "game", name: Bridge.tr.game_mode, sub: pane.profileSummary(Bridge.tr.power_perf, 85, 65, false) },
                    { k: "meeting", name: Bridge.tr.meeting, sub: pane.profileSummary(Bridge.tr.power_balanced, 70, 50, false) },
                    { k: "study", name: Bridge.tr.study, sub: pane.profileSummary(Bridge.tr.power_balanced, 55, 25, false) },
                    { k: "night", name: Bridge.tr.night, sub: pane.profileSummary(Bridge.tr.power_saver, 20, 10, true) }
                ]
                Rectangle {
                    id: profCard
                    required property var modelData
                    readonly property bool active: pane.info.focus === modelData.k
                    objectName: "profile_" + modelData.k
                    width: pane.width
                    height: 44*pane.u
                    radius: pane.hostWindow.look.corner(10)*pane.u
                    color: active ? pane.hostWindow.accentCol
                        : (profMouse.containsMouse ? Qt.rgba(1,1,1,0.16) : Qt.rgba(1,1,1,0.09))
                    border.width: activeFocus ? pane.u : 0
                    border.color: Bridge.textColor
                    activeFocusOnTab: true
                    Accessible.role: Accessible.Button
                    Accessible.name: modelData.name
                    Accessible.onPressAction: Bridge.toolAction("profile", modelData.k)
                    Keys.onReturnPressed: Bridge.toolAction("profile", modelData.k)
                    Keys.onSpacePressed: Bridge.toolAction("profile", modelData.k)
                    Column {
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.leftMargin: 11*pane.u
                        anchors.rightMargin: 11*pane.u
                        spacing: 2*pane.u
                        Text {
                            width: parent.width
                            textFormat: Text.PlainText
                            text: profCard.modelData.name
                            color: profCard.active ? pane.hostWindow.look.inkOn(pane.hostWindow.accentCol) : Bridge.textColor
                            font.pixelSize: 11*pane.u
                            font.bold: true
                            elide: Text.ElideRight
                        }
                        Text {
                            width: parent.width
                            textFormat: Text.PlainText
                            text: profCard.modelData.sub
                            color: profCard.active ? pane.hostWindow.look.inkOn(pane.hostWindow.accentCol) : (Bridge.autoLight ? "#43546a" : "#94a3b8")
                            opacity: profCard.active ? 0.85 : 1.0
                            font.pixelSize: 9*pane.u
                            elide: Text.ElideRight
                        }
                    }
                    PointerReveal { shell: pane.hostWindow }
                    MouseArea {
                        id: profMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Bridge.toolAction("profile", profCard.modelData.k)
                    }
                }
            }
            Action {
                visible: !!pane.info.focus
                objectName: "restoreFocus"
                label: Bridge.tr.off + "  ·  " + Bridge.tr.live_reset
                onClicked: Bridge.toolAction("profile","restore")
            }
        }
    }
    Component {
        id: sounds
        Column {
            spacing: 8*pane.u
            Repeater {
                model: [
                    ["mic", Bridge.tr.audio_mic, pane.info.mic],
                    ["notice", Bridge.tr.notifications_title, pane.info.notice],
                    ["timer", Bridge.tr.live_timer, Bridge.timerSound]
                ]
                Rectangle {
                    id: soundRow
                    required property var modelData
                    readonly property bool isOn: !!modelData[2]
                    objectName: "sound_" + modelData[0]
                    width: pane.width
                    height: 36*pane.u
                    radius: pane.hostWindow.look.corner(10)*pane.u
                    color: Qt.rgba(1, 1, 1, Bridge.autoLight ? 0.45 : 0.08)
                    function flip() {
                        if (modelData[0] === "timer") Bridge.timerAction("sound", isOn ? 0 : 1)
                        else Bridge.toolAction(modelData[0], "")
                    }
                    Text {
                        textFormat: Text.PlainText
                        anchors.left: parent.left
                        anchors.leftMargin: 11*pane.u
                        anchors.right: sw.left
                        anchors.rightMargin: 8*pane.u
                        anchors.verticalCenter: parent.verticalCenter
                        text: soundRow.modelData[1]
                        color: Bridge.textColor
                        font.pixelSize: 11*pane.u
                        font.bold: true
                        elide: Text.ElideRight
                    }
                    MiniSwitch {
                        id: sw
                        hostWindow: pane.hostWindow
                        anchors.right: parent.right
                        anchors.rightMargin: 10*pane.u
                        anchors.verticalCenter: parent.verticalCenter
                        checked: soundRow.isOn
                        Accessible.name: soundRow.modelData[1]
                        onToggled: soundRow.flip()
                    }
                    PointerReveal { shell: pane.hostWindow }
                    MouseArea {
                        anchors.left: parent.left
                        anchors.top: parent.top
                        anchors.bottom: parent.bottom
                        anchors.right: sw.left
                        cursorShape: Qt.PointingHandCursor
                        onClicked: soundRow.flip()
                    }
                }
            }
            Line { visible: !!pane.info.soundsFailed; text: Bridge.tr.live_error }
        }
    }
    Component {
        id: music
        Column {
            spacing: 7*pane.u
            Line { visible: !players.count; text: Bridge.tr.live_unavailable }
            ListView {
                id: players
                model: Bridge.playerChoices
                width: pane.width
                height: Math.min(count,4)*34*pane.u
                spacing: 4*pane.u
                clip: true
                delegate: Action {
                    required property var modelData
                    objectName: "player_" + modelData.name
                    height: 30*pane.u
                    label: (modelData.playing ? "▶  " : "⏸  ") + pane.cleanPlayerName(modelData.name) + (modelData.title ? "  ·  " + modelData.title : "")
                    highlighted: modelData.current
                    onClicked: if (!modelData.current || !modelData.playing) Bridge.toolAction("handoff",modelData.service)
                }
            }
            SubLabel {
                visible: players.count > 0
                text: Bridge.tr.sleep
            }
            Row {
                spacing: 6*pane.u
                Repeater {
                    model: [15,30,60,90]
                    Action {
                        required property int modelData
                        objectName: "sleep_" + modelData
                        enabled: players.count > 0
                        label: modelData + " " + Bridge.tr.unit_min
                        width: (pane.width-18*pane.u)/4
                        onClicked: Bridge.toolAction("sleep",String(modelData))
                    }
                }
            }
            Action {
                objectName: "sleepCancel"
                visible: !!pane.info.sleep
                highlighted: true
                label: Qt.formatTime(new Date(Number(pane.info.sleep || 0)*1000),"HH:mm")
                    + "  ·  " + pane.cleanPlayerName(pane.info.sleepPlayer) + "  ·  " + Bridge.tr.btn_cancel
                onClicked: Bridge.toolAction("sleep","0")
            }
            Line { visible: !!pane.info.sleepFailed; text: Bridge.tr.live_error }
        }
    }
    Component {
        id: health
        Column {
            readonly property var battery: pane.info.battery || {}
            spacing: 7*pane.u
            Component.onCompleted: Bridge.toolAction("refresh","")
            Line { visible: !cells.count; text: parent.battery.busy ? "…" : Bridge.tr.live_unavailable }
            Line { visible: !!parent.battery.failed; text: Bridge.tr.live_error }
            ListView {
                id: cells
                width: pane.width
                model: parent.battery.rows || []
                height: Math.min(count,3)*92*pane.u
                spacing: 6*pane.u
                clip: true
                delegate: Rectangle {
                    required property var modelData
                    width: pane.width
                    height: (modelData.limit != null ? 86 : 52)*pane.u
                    radius: pane.hostWindow.look.corner(10)*pane.u
                    color: Qt.rgba(1, 1, 1, Bridge.autoLight ? 0.45 : 0.08)
                    Column {
                        anchors.fill: parent
                        anchors.margins: 9*pane.u
                        spacing: 4*pane.u
                        Row {
                            width: parent.width
                            Text {
                                width: parent.width * 0.55
                                textFormat: Text.PlainText
                                text: (modelData.level == null ? "—" : "%" + modelData.level)
                                    + (modelData.status === "Charging" || (modelData.status == null && modelData.charging) ? "  ↑" : modelData.status === "Discharging" || (modelData.status == null && !modelData.charging) ? "  ↓" : "  ·")
                                    + (modelData.minutes == null ? "" : "  " + Math.floor(modelData.minutes/60) + " " + Bridge.tr.unit_hr + " " + modelData.minutes%60 + " " + Bridge.tr.unit_min)
                                color: Bridge.textColor
                                font.pixelSize: 12*pane.u
                                font.bold: true
                                elide: Text.ElideRight
                            }
                            Text {
                                width: parent.width * 0.45
                                textFormat: Text.PlainText
                                horizontalAlignment: Text.AlignRight
                                text: Bridge.tr.battery + " " + (modelData.health == null ? "—" : "%" + modelData.health)
                                color: pane.hostWindow.accentCol
                                font.pixelSize: 10.5*pane.u
                                font.bold: true
                                elide: Text.ElideRight
                            }
                        }
                        Action {
                            visible: modelData.limit != null
                            width: parent.width
                            height: 28*pane.u
                            highlighted: modelData.limit === 80
                            label: "⚡  %" + modelData.limit + (modelData.writable ? "  →  %" + (modelData.limit===80 ? "100" : "80") : "  ·  " + Bridge.tr.live_unavailable)
                            enabled: modelData.writable
                            onClicked: Bridge.toolAction("limit",modelData.name)
                        }
                    }
                }
            }
        }
    }
    Component {
        id: mixer
        Column {
            readonly property var mix: pane.info.mixer || {}
            spacing: 5*pane.u
            Line { visible: !apps.count; text: parent.mix.busy ? "…" : parent.mix.failed ? Bridge.tr.live_error : Bridge.tr.live_unavailable }
            ListView {
                id: apps
                width: pane.width
                model: parent.mix.rows || []
                height: Math.min(count,5)*58*pane.u
                spacing: 4*pane.u
                clip: true
                delegate: Column {
                    id: application
                    required property var modelData
                    width: pane.width
                    height: 54*pane.u
                    spacing: 4*pane.u
                    Row {
                        width: pane.width
                        Text {
                            width: pane.width - 42*pane.u
                            textFormat: Text.PlainText
                            text: application.modelData.name
                            color: Bridge.textColor
                            font.pixelSize: 10.5*pane.u
                            font.bold: true
                            elide: Text.ElideRight
                        }
                        Text {
                            width: 42*pane.u
                            textFormat: Text.PlainText
                            horizontalAlignment: Text.AlignRight
                            text: application.modelData.muted ? "×" : "%" + slider.level
                            color: application.modelData.muted ? "#f87171" : pane.hostWindow.accentCol
                            font.pixelSize: 10.5*pane.u
                            font.bold: true
                        }
                    }
                    Row {
                        spacing: 6*pane.u
                        Rectangle {
                            id: slider
                            objectName: "appSlider"
                            width: pane.width-88*pane.u
                            height: 26*pane.u
                            radius: pane.hostWindow.look.corner(8)*pane.u
                            color: Qt.rgba(0.5,0.55,0.67,0.35)
                            readonly property int level: drag.pressed ? Math.round(Math.max(0,Math.min(100,(Bridge.rtl ? 1-drag.mouseX/width : drag.mouseX/width)*100))) : application.modelData.volume
                            Accessible.role: Accessible.Slider
                            Accessible.name: application.modelData.name
                            activeFocusOnTab: true
                            function setLevel(value) { Bridge.toolAction("level",application.modelData.token+":"+Math.max(0,Math.min(100,value))) }
                            Keys.onLeftPressed: setLevel(level+(Bridge.rtl ? 5 : -5))
                            Keys.onRightPressed: setLevel(level+(Bridge.rtl ? -5 : 5))
                            Accessible.onIncreaseAction: setLevel(level+5)
                            Accessible.onDecreaseAction: setLevel(level-5)
                            Rectangle {
                                height: parent.height
                                anchors.left: parent.left
                                width: slider.level/100 * parent.width
                                radius: Math.min(parent.radius,width/2)
                                color: application.modelData.muted ? Qt.rgba(0.5,0.55,0.67,0.55) : pane.hostWindow.accentCol
                            }
                            MouseArea {
                                id: drag
                                anchors.fill: parent
                                preventStealing: true
                                cursorShape: Qt.PointingHandCursor
                                onReleased: function(mouse) { slider.setLevel(Math.round((Bridge.rtl ? 1-mouse.x/width : mouse.x/width)*100)) }
                            }
                        }
                        Action {
                            width: 82*pane.u
                            height: 26*pane.u
                            objectName: "appMute"
                            label: application.modelData.muted ? Bridge.tr.notif_unmute_app : Bridge.tr.live_mute
                            highlighted: application.modelData.muted
                            onClicked: Bridge.toolAction("mute",application.modelData.token+":"+(highlighted ? 0 : 1))
                        }
                    }
                }
            }
        }
    }
    Component {
        id: notes
        Column {
            id: notebook
            readonly property var dataSet: Bridge.quickNotes
            readonly property var allRows: dataSet.rows || []
            property double selectedId: 0
            property bool loading: false
            property bool removing: false
            spacing: 6*pane.u
            function sync() {
                const n = dataSet.selected || 0
                if (n === selectedId) return
                loading = true
                selectedId = n
                const row = allRows.find(entry => entry.id === n)
                editor.text = row ? row.text : ""
                removing = false
                loading = false
            }
            Component.onCompleted: { sync(); Bridge.toolAction("show","") }
            Connections { target: Bridge; function onToolsChanged() { notebook.sync() } }
            Row {
                spacing: 6*pane.u
                ToolSearch { id: search; objectName: "noteSearch"; hostWindow: pane.hostWindow; width: pane.width-38*pane.u }
                Action {
                    objectName: "newNote"
                    label: "+"
                    highlighted: notebook.allRows.length === 0
                    Accessible.name: Bridge.tr.notes + " +"
                    enabled: !!notebook.dataSet.ready && notebook.allRows.length < 100
                    width: 32*pane.u
                    onClicked: { search.text = ""; Bridge.toolAction("new",""); editor.forceActiveFocus() }
                }
            }
            ListView {
                visible: notebook.allRows.length > 0
                width: pane.width
                model: notebook.allRows.filter(row => row.text.toLocaleLowerCase().includes(search.text.toLocaleLowerCase()))
                height: Math.min(Math.max(count, 1), 3)*30*pane.u
                spacing: 3*pane.u
                clip: true
                delegate: Action {
                    required property var modelData
                    height: 27*pane.u
                    label: modelData.text.split("\n")[0] || "…"
                    highlighted: modelData.id === notebook.selectedId
                    onClicked: Bridge.toolAction("select",String(modelData.id))
                }
            }
            Rectangle {
                visible: !!notebook.selectedId
                width: pane.width
                height: 112*pane.u
                radius: pane.hostWindow.look.corner(9)*pane.u
                color: Qt.rgba(0.5,0.55,0.67,0.15)
                border.width: editor.activeFocus ? pane.u : 0
                border.color: pane.hostWindow.accentCol
                Flickable {
                    anchors.fill: parent
                    anchors.margins: 7*pane.u
                    contentHeight: editor.height
                    clip: true
                    TextEdit {
                        id: editor
                        objectName: "noteEditor"
                        width: parent.width
                        enabled: !!notebook.selectedId
                        height: Math.max(implicitHeight,98*pane.u)
                        textFormat: TextEdit.PlainText
                        font.pixelSize: 12*pane.u
                        color: Bridge.textColor
                        wrapMode: TextEdit.Wrap
                        selectByMouse: true
                        Accessible.name: Bridge.tr.notes
                        onActiveFocusChanged: Bridge.setHotspotInputActive(activeFocus)
                        Component.onDestruction: if (activeFocus) Bridge.setHotspotInputActive(false)
                        onCursorRectangleChanged: {
                            const flick = parent.parent
                            if (cursorRectangle.y < flick.contentY) flick.contentY = cursorRectangle.y
                            else if (cursorRectangle.y + cursorRectangle.height > flick.contentY + flick.height)
                                flick.contentY = cursorRectangle.y + cursorRectangle.height - flick.height
                        }
                        onTextChanged: {
                            if (notebook.loading || !notebook.selectedId) return
                            notebook.removing = false
                            if (text.length <= 4096) Bridge.toolAction("edit",String(notebook.selectedId)+":"+text)
                            else remove(4096,length)
                        }
                    }
                }
            }
            Row {
                visible: !!notebook.selectedId
                width: pane.width
                spacing: 6*pane.u
                Action {
                    width: (pane.width - 6*pane.u) / 2
                    enabled: editor.length > 0
                    label: Bridge.tr.desk_copy
                    onClicked: Bridge.copyText(editor.text)
                }
                Action {
                    width: (pane.width - 6*pane.u) / 2
                    highlighted: notebook.removing
                    label: (notebook.dataSet.error ? Bridge.tr.live_error + " · " : "") + Bridge.tr.widget_remove + (notebook.removing ? " ?" : "")
                    onClicked: {
                        if (notebook.removing) Bridge.toolAction("delete",String(notebook.selectedId))
                        else notebook.removing = true
                    }
                }
            }
        }
    }
    CcPinnedNav {
        visible: pane.isPinned(pane.page)
        width: pane.width
        hostWindow: pane.hostWindow
    }
    Component {
        id: studio
        StudioMenu { hostWindow: pane.hostWindow }
    }
}
