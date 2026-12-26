import QtQuick
import QtQuick.Window

Column {
    required property var hostWindow
    id: dispMenuCol
    readonly property color brightnessInkBase: (Bridge.autoLight ? "#885400" : "#fbbf24")
    readonly property color nightInkBase: "#f59e0b"
    width: dispMenuCol.parent.width
    spacing: 7 * hostWindow.s

    readonly property int safeIdx: Math.max(0, Bridge.displayOutputs.findIndex(o => o.name === hostWindow.selectedDisplayName))
    readonly property var curOut: Bridge.displayOutputs.length > 0 ? Bridge.displayOutputs[safeIdx] : null

    readonly property bool layoutOptions: !!curOut && (curOut.backend === "kscreen" || curOut.backend === "mutter") && Bridge.displayOutputs.length > 1
    readonly property bool hasHdr: !!curOut && typeof curOut.hdr === "boolean" && curOut.enabled
    readonly property var primaryOutput: Bridge.displayOutputs.find(o => o.primary)
    readonly property bool extended: layoutOptions && Bridge.displayOutputs.every(o => o.enabled && o.mirrorId === 0 && !!o.position && o.logicalWidth > 0 && o.logicalHeight > 0)
    readonly property bool mirrored: layoutOptions && !!primaryOutput && Bridge.displayOutputs.every(o =>
        o.enabled && (o.primary || o.mirrorId === primaryOutput.outputId))

    // Disabled or mirrored connectors do not always produce a new Qt screen.
    Timer {
        interval: 4000
        repeat: true
        running: !topology.dragging && dispMenuCol.visible && dispMenuCol.parent.active && hostWindow.effectsVisible && Live.exposed && Bridge.displayConfirmSec === 0
        onTriggered: Bridge.refreshDisplays()
    }

    readonly property var resEntries: (curOut && curOut.resolutions) ? curOut.resolutions : []

    readonly property var hzModesForCurrentRes: {
        if (!curOut || !curOut.resolutions) return [];
        var targetRes = String(curOut.curRes || "");
        for (var i = 0; i < curOut.resolutions.length; i++) {
            if (String(curOut.resolutions[i].res || "") === targetRes) {
                return curOut.resolutions[i].rates || [];
            }
        }
        return curOut.resolutions.length > 0 ? (curOut.resolutions[0].rates || []) : [];
    }

    readonly property var curRateObj: {
        var rates = hzModesForCurrentRes;
        if (!curOut || rates.length === 0) return null;
        var curLbl = String(curOut.curHz || "");
        for (var i = 0; i < rates.length; i++) {
            if (String(rates[i].label || "") === curLbl) return rates[i];
        }
        return rates[0];
    }

    function applyRes(resEntry) {
        if (!curOut || !resEntry || !resEntry.rates || resEntry.rates.length === 0) return;
        var best = resEntry.rates[0];
        var curLbl = String(curOut.curHz || "");
        for (var i = 0; i < resEntry.rates.length; i++) {
            if (String(resEntry.rates[i].label || "") === curLbl) {
                best = resEntry.rates[i];
                break;
            }
        }
        Bridge.applyDisplayConfig(
            String(curOut.backend || ""),
            String(curOut.name || ""),
            String(resEntry.res || ""),
            Number(best.hz || 60),
            String(best.modeId || ""),
            String(curOut.curRot || "normal")
        );
    }

    function applyHzMode(rate) {
        if (!curOut || !rate) return;
        Bridge.applyDisplayConfig(
            String(curOut.backend || ""),
            String(curOut.name || ""),
            String(curOut.curRes || ""),
            Number(rate.hz || 60),
            String(rate.modeId || ""),
            String(curOut.curRot || "normal")
        );
    }

    function applyRot(rotStr) {
        if (!curOut) return;
        var r = curRateObj;
        Bridge.applyDisplayConfig(
            String(curOut.backend || ""),
            String(curOut.name || ""),
            String(curOut.curRes || ""),
            r ? Number(r.hz || 60) : 60.0,
            r ? String(r.modeId || "") : "",
            rotStr
        );
    }

    // Header Bar
    Item {
        width: parent.width
        height: 24 * hostWindow.s

        Rectangle {
            width: 58 * hostWindow.s; height: 24 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 12 * hostWindow.s
            color: Qt.rgba(1, 1, 1, 0.10)
            anchors.left: parent.left
            Text {
                textFormat: Text.PlainText
                anchors.centerIn: parent
                text: (Bridge.rtl ? "› " : "‹ ") + Bridge.tr.back
                color: Bridge.textColor
                font.pixelSize: 10 * hostWindow.s
                font.bold: true
            }
            PointerReveal { shell: hostWindow }
            MouseArea { anchors.fill: parent; onClicked: Bridge.closeSubMenu() }
        }

        Text {
            textFormat: Text.PlainText
            anchors.centerIn: parent
            text: Bridge.displayScanning
                ? (Bridge.tr.scanning || "Taranıyor...")
                : Bridge.canAdjustBrightness ? Bridge.tr.display_menu_title : Bridge.tr.display_outputs
            color: Bridge.textColor
            font.pixelSize: 11.5 * hostWindow.s
            font.bold: true
        }

        Rectangle {
            width: 50 * hostWindow.s; height: 24 * hostWindow.s; radius: hostWindow.look.win10 ? 0 : 12 * hostWindow.s
            color: Qt.rgba(1, 1, 1, 0.10)
            anchors.right: parent.right
            Text {
                textFormat: Text.PlainText
                anchors.centerIn: parent
                text: Bridge.tr.scan || "Tara"
                color: hostWindow.accentCol
                font.pixelSize: 10 * hostWindow.s
                font.bold: true
            }
            PointerReveal { shell: hostWindow }
            MouseArea { anchors.fill: parent; onClicked: Bridge.refreshDisplays() }
        }
    }

    // NVIDIA-Style 10-Second Display Change Confirmation & Auto-Revert Banner
    Rectangle {
        width: parent.width
        height: 48 * hostWindow.s
        radius: hostWindow.look.win10 ? 0 : 10 * hostWindow.s
        visible: Bridge.displayConfirmSec > 0
        color: Qt.rgba(245/255, 158/255, 11/255, 0.16)
        border.width: 1
        border.color: "#f59e0b"
        clip: true

        Rectangle {
            anchors.left: parent.left
            anchors.bottom: parent.bottom
            height: 3 * hostWindow.s
            width: parent.width * Math.max(0.0, Math.min(1.0, Bridge.displayConfirmSec / 10.0))
            color: "#f59e0b"
            Behavior on width { enabled: !Bridge.reduceMotion; NumberAnimation { duration: 950; easing.type: Easing.Linear } }
        }

        Item {
            anchors.fill: parent
            anchors.leftMargin: 10 * hostWindow.s
            anchors.rightMargin: 8 * hostWindow.s
            anchors.bottomMargin: 3 * hostWindow.s

            MarqueeText {
                hostWindow: dispMenuCol.hostWindow
                anchors.left: parent.left
                anchors.right: dispConfirmBtns.left
                anchors.rightMargin: 6 * hostWindow.s
                anchors.verticalCenter: parent.verticalCenter
                text: (Bridge.tr.display_confirm_q || "Değişiklikler kaydedilsin mi?") + " (" + Number(Bridge.displayConfirmSec).toLocaleString(Qt.locale(Bridge.localeCode), "f", 0) + " " + Bridge.tr.unit_sec + ")"
                color: Bridge.textColor
                fontPixelSize: 9.8 * hostWindow.s
                fontBold: true
            }

            Row {
                id: dispConfirmBtns
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                spacing: 5 * hostWindow.s

                Rectangle {
                    width: revDispTxt.implicitWidth + 14 * hostWindow.s
                    height: 24 * hostWindow.s
                    radius: hostWindow.look.win10 ? 0 : 8 * hostWindow.s
                    color: Qt.rgba(239/255, 68/255, 68/255, 0.25)
                    border.width: 1
                    border.color: "#ef4444"

                    Text {
                        textFormat: Text.PlainText
                        id: revDispTxt
                        anchors.centerIn: parent
                        text: Bridge.tr.display_revert || "Geri Al"
                        color: "#fca5a5"
                        font.pixelSize: 9.2 * hostWindow.s
                        font.bold: true
                    }
                    PointerReveal { shell: hostWindow }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Bridge.revertDisplayChange()
                    }
                }

                Rectangle {
                    width: keepDispTxt.implicitWidth + 14 * hostWindow.s
                    height: 24 * hostWindow.s
                    radius: hostWindow.look.win10 ? 0 : 8 * hostWindow.s
                    color: "#10b981"

                    Text {
                        textFormat: Text.PlainText
                        id: keepDispTxt
                        anchors.centerIn: parent
                        text: Bridge.tr.display_keep || "Kaydet"
                        color: hostWindow.look.inkOn(parent.color)
                        font.pixelSize: 9.2 * hostWindow.s
                        font.bold: true
                    }
                    PointerReveal { shell: hostWindow }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Bridge.confirmDisplayChange()
                    }
                }
            }
        }
    }

    // Top 2-Column Row: Dark/Light Theme + Night Light (Moved here per User Item #3!)
    Row {
        width: parent.width
        height: 32 * hostWindow.s
        spacing: 6 * hostWindow.s

        Rectangle {
            width: (parent.width - 6 * hostWindow.s) / 2
            height: 32 * hostWindow.s
            radius: hostWindow.look.win10 ? 0 : 10 * hostWindow.s
            color: Bridge.darkTheme
                ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.22)
                : Qt.rgba(251/255, 191/255, 36/255, 0.22)
            border.width: 1
            border.color: Bridge.darkTheme ? hostWindow.accentCol : (Bridge.autoLight ? "#885400" : "#fbbf24")

            Row {
                anchors.centerIn: parent
                spacing: 6 * hostWindow.s
                SysIcon {
                    hostWindow: dispMenuCol.hostWindow
                    kind: Bridge.darkTheme ? "moon" : "brightness"
                    iconColor: Bridge.darkTheme ? hostWindow.accentCol : (Bridge.autoLight ? "#885400" : "#fbbf24")
                    width: 13.5 * hostWindow.s
                    height: 13.5 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                }
                Text {
                    textFormat: Text.PlainText
                    text: Bridge.darkTheme ? (Bridge.tr.dark || "Koyu") : (Bridge.tr.light || "Açık")
                    color: Bridge.textColor
                    font.pixelSize: 10 * hostWindow.s
                    font.bold: true
                    anchors.verticalCenter: parent.verticalCenter
                }
            }
            PointerReveal { shell: hostWindow }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: Bridge.toggleDarkTheme()
            }
        }

        Rectangle {
            width: (parent.width - 6 * hostWindow.s) / 2
            height: 32 * hostWindow.s
            radius: hostWindow.look.win10 ? 0 : 10 * hostWindow.s
            color: Bridge.nightLightOn ? "#f59e0b" : Qt.rgba(1, 1, 1, 0.08)
            Behavior on color { enabled: !Bridge.reduceMotion; ColorAnimation { duration: 150; easing.type: Easing.OutCubic } }

            Row {
                anchors.centerIn: parent
                spacing: 6 * hostWindow.s
                SysIcon {
                    hostWindow: dispMenuCol.hostWindow
                    kind: "nightlight"
                    iconColor: Bridge.nightLightOn ? hostWindow.look.inkOn(dispMenuCol.nightInkBase) : (Bridge.autoLight ? "#885400" : "#fbbf24")
                    width: 13.5 * hostWindow.s
                    height: 13.5 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                }
                Text {
                    textFormat: Text.PlainText
                    text: Bridge.tr.night_light || "Gece Işığı"
                    color: Bridge.nightLightOn ? hostWindow.look.inkOn(dispMenuCol.nightInkBase) : Bridge.textColor
                    font.pixelSize: 10 * hostWindow.s
                    font.bold: true
                    anchors.verticalCenter: parent.verticalCenter
                }
            }
            PointerReveal { shell: hostWindow }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: Bridge.toggleNightLight()
            }
        }
    }

    // Brightness Slider inside Display Menu
    Rectangle {
        id: dispBriCard
        visible: Bridge.canAdjustBrightness
        width: parent.width
        height: 28 * hostWindow.s
        radius: hostWindow.look.win10 ? 0 : 9 * hostWindow.s
        color: Qt.rgba(1, 1, 1, 0.08)
        readonly property bool isFill: Bridge.osdStyle === "fill"
        property bool dragging: false
        property real animFrac: Math.max(0.0, Math.min(1.0, Bridge.briPct / 100.0))
        Behavior on animFrac {
            enabled: !Bridge.reduceMotion && !dispBriCard.dragging
            NumberAnimation { duration: 100; easing.type: Easing.OutCubic }
        }

        FillGaugeCanvas {
            hostWindow: dispMenuCol.hostWindow
            anchors.fill: parent
            visible: dispBriCard.isFill
            frac: dispBriCard.animFrac
            fillColor: (Bridge.autoLight ? "#885400" : "#fbbf24")
            cornerRadius: dispBriCard.radius
        }

        MouseArea {
            anchors.fill: parent
            enabled: dispBriCard.isFill
            preventStealing: true
            cursorShape: Qt.PointingHandCursor
            function applyBri(mx) {
                var pct = hostWindow.sliderPercent(mx / Math.max(1, width));
                Bridge.setSystemBrightness(pct);
            }
            onPressed: function(mouse) { dispBriCard.dragging = true; applyBri(mouse.x); }
            onPositionChanged: function(mouse) { if (pressed) applyBri(mouse.x); }
            onReleased: dispBriCard.dragging = false
            onCanceled: dispBriCard.dragging = false
            onWheel: function(wheel) {
                Bridge.setSystemBrightness(Math.max(5, Math.min(100, Bridge.briPct + (wheel.angleDelta.y > 0 ? 4 : -4))));
                wheel.accepted = true;
            }
        }

        Row {
            anchors.fill: parent
            anchors.leftMargin: 10 * hostWindow.s
            anchors.rightMargin: 10 * hostWindow.s
            spacing: 8 * hostWindow.s

            SysIcon {
                hostWindow: dispMenuCol.hostWindow
                kind: "brightness"
                iconColor: (dispBriCard.isFill && dispBriCard.animFrac > 0.08) ? hostWindow.look.inkOn(dispMenuCol.brightnessInkBase) : (Bridge.autoLight ? "#885400" : "#fbbf24")
                Behavior on iconColor { enabled: !Bridge.reduceMotion; ColorAnimation { duration: 90 } }
                width: 13.5 * hostWindow.s
                height: 13.5 * hostWindow.s
                anchors.verticalCenter: parent.verticalCenter
            }

            Item {
                width: parent.width - 68 * hostWindow.s
                height: parent.height
                anchors.verticalCenter: parent.verticalCenter

                Rectangle {
                    visible: !dispBriCard.isFill
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width
                    height: 5.5 * hostWindow.s
                    radius: hostWindow.look.win10 ? 0 : 2.75 * hostWindow.s
                    color: Qt.rgba(1, 1, 1, 0.16)

                    Rectangle {
                        anchors.left: parent.left
                        width: parent.width * dispBriCard.animFrac
                        height: parent.height
                        radius: parent.radius
                        color: (Bridge.autoLight ? "#885400" : "#fbbf24")
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    enabled: !dispBriCard.isFill
                    preventStealing: true
                    cursorShape: Qt.PointingHandCursor
                    onPressed: function(mouse) {
                        dispBriCard.dragging = true;
                        Bridge.setSystemBrightness(hostWindow.sliderPercent(mouse.x / Math.max(1, width)));
                    }
                    onPositionChanged: function(mouse) {
                        if (pressed) {
                            Bridge.setSystemBrightness(hostWindow.sliderPercent(mouse.x / Math.max(1, width)));
                        }
                    }
                    onReleased: dispBriCard.dragging = false
                    onCanceled: dispBriCard.dragging = false
                    onWheel: function(wheel) {
                        Bridge.setSystemBrightness(Math.max(5, Math.min(100, Bridge.briPct + (wheel.angleDelta.y > 0 ? 4 : -4))));
                        wheel.accepted = true;
                    }
                }
            }

            Text {
                textFormat: Text.PlainText
                text: hostWindow.percent(Bridge.briPct)
                color: (dispBriCard.isFill && dispBriCard.animFrac > 0.80) ? hostWindow.look.inkOn(dispMenuCol.brightnessInkBase) : Bridge.textColor
                Behavior on color { enabled: !Bridge.reduceMotion; ColorAnimation { duration: 90 } }
                font.pixelSize: 10 * hostWindow.s
                font.bold: true
                width: 32 * hostWindow.s
                horizontalAlignment: Text.AlignRight
                anchors.verticalCenter: parent.verticalCenter
            }
        }
    }

    Text {
        textFormat: Text.PlainText
        visible: !dispMenuCol.curOut
        width: parent.width
        height: 70 * hostWindow.s
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        text: Bridge.displayScanning ? Bridge.tr.scanning : Bridge.tr.display_empty
        color: Bridge.textColor
        wrapMode: Text.Wrap
        font.pixelSize: 12 * hostWindow.s
    }
    // Scrollable Resolution, Refresh Rate & Orientation Controls
    Flickable {
        id: dispFlick
        objectName: "displayScroll"
        visible: !!dispMenuCol.curOut
        width: parent.width
        height: 186 * hostWindow.s
        contentWidth: width
        contentHeight: dispCfgCol.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        WheelHandler {
            target: null
            acceptedDevices: PointerDevice.AllDevices
            orientation: Qt.Vertical
            onWheel: function(event) {
                var dy = event.pixelDelta && event.pixelDelta.y !== 0 ? -event.pixelDelta.y : -(event.angleDelta.y * 0.45);
                var maxY = Math.max(0, dispFlick.contentHeight - dispFlick.height);
                dispFlick.contentY = Math.max(0, Math.min(maxY, dispFlick.contentY + dy));
                event.accepted = true;
            }
        }

        Column {
            id: dispCfgCol
            enabled: !Bridge.displayScanning && Bridge.displayConfirmSec === 0
            width: parent.width
            spacing: 6 * hostWindow.s

            SettingsHeading {  hostWindow: dispMenuCol.hostWindow; text: Bridge.tr.display_outputs; visible: Bridge.displayOutputs.length > 1 }
            // Monitor Selector (shown when multi-monitor)
            Row {
                width: parent.width
                spacing: 5 * hostWindow.s
                visible: Bridge.displayOutputs.length > 1

                Repeater {
                    model: Bridge.displayOutputs
                    Rectangle {
                        readonly property bool sel: index === dispMenuCol.safeIdx
                        width: monTxt.implicitWidth + 14 * hostWindow.s
                        height: 22 * hostWindow.s
                        radius: hostWindow.look.win10 ? 0 : 8 * hostWindow.s
                        color: sel ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.09)
                        Text {
                            textFormat: Text.PlainText
                            id: monTxt
                            anchors.centerIn: parent
                            text: modelData.name || ("Ekran " + (index + 1))
                            color: sel ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                            font.pixelSize: 9.2 * hostWindow.s
                            font.bold: true
                        }
                        PointerReveal { shell: hostWindow }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: hostWindow.selectedDisplayName = modelData.name
                        }
                    }
                }
            }

            Row {
                visible: !!dispMenuCol.curOut?.enabled && (typeof dispMenuCol.curOut?.vrr === "number" || typeof dispMenuCol.curOut?.variableRefresh === "boolean")
                width: parent.width
                spacing: 4 * hostWindow.s
                Repeater {
                    id: vrrButtons
                    model: typeof dispMenuCol.curOut?.vrr === "number" ? 3 : 2
                    LiveButton {
                        required property int index
                        objectName: "vrr" + index
                        hostWindow: dispMenuCol.hostWindow
                        width: (parent.width - parent.spacing * (vrrButtons.model-1))/vrrButtons.model
                        label: "VRR · " + [Bridge.tr.off,Bridge.tr.on,"Auto"][index]
                        highlighted: dispMenuCol.curOut?.vrr === index || (typeof dispMenuCol.curOut?.variableRefresh === "boolean" && Number(dispMenuCol.curOut.variableRefresh)===index)
                        onClicked: if(!highlighted) Bridge.setDisplayOption(dispMenuCol.curOut.name,["vrr-off","vrr-on","vrr-auto"][index])
                    }
                }
            }
            DisplayGroupHeader {  hostWindow: dispMenuCol.hostWindow; id: profileGroup; objectName: "profileHeader"; title: Bridge.tr.monitor_profiles; visible: dispMenuCol.extended; expanded: false }
            Column {
                width: parent.width
                spacing: 5 * hostWindow.s
                visible: profileGroup.visible && profileGroup.expanded
                Item {
                    id: topology
                    // Coordinates are physical. Mirroring them would swap the real screens.
                    LayoutMirroring.enabled: false
                    LayoutMirroring.childrenInherit: true
                    width: parent.width
                    height: 112 * hostWindow.s
                    property bool dragging: false
                    readonly property var outputs: dispMenuCol.extended ? Bridge.displayOutputs : []
                    readonly property real endX: Math.max(1,...outputs.map(o=>o.position.x+o.logicalWidth))
                    readonly property real endY: Math.max(1,...outputs.map(o=>o.position.y+o.logicalHeight))
                    readonly property real ratio: Math.min(width*0.74/endX,height*0.72/endY)
                    readonly property real leftEdge: (width-ratio*endX)/2
                    readonly property real topEdge: (height-ratio*endY)/2
                    function place(panel, row) {
                        const x=(panel.x-leftEdge)/ratio, y=(panel.y-topEdge)/ratio
                        let best=Infinity, px=row.position.x, py=row.position.y
                        for (let o of outputs) {
                            if(o.name===row.name) continue
                            const p=o.position
                            const ax=Math.round(Math.max(p.x-row.logicalWidth+1,Math.min(x,p.x+o.logicalWidth-1)))
                            const ay=Math.round(Math.max(p.y-row.logicalHeight+1,Math.min(y,p.y+o.logicalHeight-1)))
                            const sx=Math.abs(ax-p.x)<120 ? p.x : ax
                            const sy=Math.abs(ay-p.y)<120 ? p.y : ay
                            for (let pair of [[p.x-row.logicalWidth,sy],[p.x+o.logicalWidth,sy],[sx,p.y-row.logicalHeight],[sx,p.y+o.logicalHeight]]) {
                                const dist=Math.hypot(x-pair[0],y-pair[1])
                                if(dist<best){best=dist;px=pair[0];py=pair[1]}
                            }
                        }
                        if(px!==row.position.x || py!==row.position.y) Bridge.setDisplayOption(row.name,"move:"+px+","+py)
                    }
                    Repeater {
                        model: topology.outputs
                        Rectangle {
                            id: panel
                            objectName: "monitor"+index
                            width: Math.max(1,modelData.logicalWidth*topology.ratio-1)
                            height: Math.max(1,modelData.logicalHeight*topology.ratio-1)
                            x: topology.leftEdge+modelData.position.x*topology.ratio+grab.dragOffset.x
                            y: topology.topEdge+modelData.position.y*topology.ratio+grab.dragOffset.y
                            z: grab.active ? 2 : 0
                            color: grab.active ? "#374366" : "#26334a"
                            border.color: modelData.primary ? hostWindow.accentCol : "#afbfda"
                            radius: hostWindow.look.win10 ? 0 : 4*hostWindow.s
                            Text {
                                anchors.centerIn: parent
                                width: parent.width - 4
                                textFormat: Text.PlainText
                                text: modelData.name
                                font.pixelSize: 9*hostWindow.s
                                color: "white"
                                elide: Text.ElideRight
                                horizontalAlignment: Text.AlignHCenter
                            }
                            DragHandler {
                                id: grab
                                target: null
                                property point dragOffset: Qt.point(0,0)
                                onActiveTranslationChanged: if(active) dragOffset=activeTranslation
                                onCanceled: {dragOffset=Qt.point(0,0);topology.dragging=false}
                                onActiveChanged: {
                                    if(!active && topology.dragging){
                                        topology.place(panel,modelData)
                                        dragOffset=Qt.point(0,0)
                                    }
                                    topology.dragging=active
                                }
                            }
                        }
                    }
                }
                Row {
                    width: parent.width
                    spacing: 4 * hostWindow.s
                    ToolSearch {
                        id: profileName
                        objectName: "profileName"
                        hostWindow: dispMenuCol.hostWindow
                        hint: Bridge.tr.monitor_profiles
                        width: parent.width*0.62
                        input.maximumLength: 32
                        onSubmitted: {
                            const name = profileName.text.trim()
                            if (name && Bridge.monitorProfiles.indexOf(name) < 0) {
                                Bridge.setDisplayOption(name, "profile-save")
                                profileName.text = ""
                            }
                        }
                    }
                    LiveButton {
                        objectName: "saveProfile"
                        hostWindow: dispMenuCol.hostWindow
                        width: parent.width-profileName.width-parent.spacing
                        enabled: !!profileName.text.trim() && Bridge.monitorProfiles.indexOf(profileName.text.trim())<0
                        label: Bridge.tr.btn_save_edit
                        onClicked: {Bridge.setDisplayOption(profileName.text.trim(),"profile-save");profileName.text=""}
                    }
                }
                Repeater {
                    model: Bridge.monitorProfiles
                    Row {
                        width: parent.width
                        spacing: 4*hostWindow.s
                        property bool deleting: false
                        LiveButton {
                            hostWindow: dispMenuCol.hostWindow
                            width: parent.width*0.7
                            label: parent.deleting ? Bridge.tr.btn_cancel : modelData
                            onClicked: if(parent.deleting) parent.deleting=false; else Bridge.setDisplayOption(modelData,"profile-load")
                        }
                        LiveButton {
                            hostWindow: dispMenuCol.hostWindow
                            width: parent.width*0.3-parent.spacing
                            label: parent.deleting ? Bridge.tr.slash_confirm : "×"
                            onClicked: if(parent.deleting) Bridge.setDisplayOption(modelData,"profile-remove"); else parent.deleting=true
                        }
                    }
                }
            }
            DisplayGroupHeader {  hostWindow: dispMenuCol.hostWindow; id: layoutGroup; title: Bridge.tr.display_layout; visible: dispMenuCol.layoutOptions; expanded: true }

            Flow {
                width: parent.width
                spacing: 5 * hostWindow.s
                visible: layoutGroup.visible && layoutGroup.expanded
                Repeater {
                    model: [
                        { option: "primary", label: Bridge.tr.display_primary, show: dispMenuCol.layoutOptions,
                          selected: !!dispMenuCol.curOut?.primary, available: !!dispMenuCol.curOut?.enabled && dispMenuCol.curOut.mirrorId === 0 },
                        { option: "extend", label: Bridge.tr.display_extend, show: dispMenuCol.layoutOptions,
                          selected: dispMenuCol.extended, available: !!dispMenuCol.primaryOutput },
                        { option: "mirror", label: Bridge.tr.display_mirror, show: dispMenuCol.layoutOptions,
                          selected: dispMenuCol.mirrored, available: !!dispMenuCol.primaryOutput && dispMenuCol.curOut?.canMirror !== false }
                    ]
                    delegate: Rectangle {
                        visible: modelData.show
                        width: optionText.implicitWidth + 16 * hostWindow.s
                        height: 23 * hostWindow.s
                        radius: hostWindow.look.win10 ? 0 : 8 * hostWindow.s
                        color: modelData.selected ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.1)
                        opacity: modelData.available ? 1 : 0.5
                        Text {
                            textFormat: Text.PlainText
                            id: optionText
                            anchors.centerIn: parent
                            text: modelData.label
                            font.pixelSize: 10 * hostWindow.s
                            color: modelData.selected ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                        }
                        PointerReveal { shell: hostWindow }
                        MouseArea {
                            anchors.fill: parent
                            enabled: modelData.available && (!modelData.selected || modelData.option === "hdr-off")
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Bridge.setDisplayOption(dispMenuCol.curOut.name, modelData.option)
                        }
                    }
                }
            }

            Text {
                textFormat: Text.PlainText
                visible: layoutGroup.visible && layoutGroup.expanded && dispMenuCol.curOut?.canMirror === false
                width: parent.width
                wrapMode: Text.Wrap
                color: Bridge.textColor
                font.pixelSize: 10 * hostWindow.s
                text: dispMenuCol.curOut?.mirrorUnsupported ? Bridge.tr.display_no_clone_support : Bridge.tr.display_no_clone_mode
            }

            Text {
                textFormat: Text.PlainText
                visible: Bridge.displayChangeFailed
                text: Bridge.tr.display_change_failed
                width: parent.width
                wrapMode: Text.Wrap
                color: "#fca5a5"
                font.pixelSize: 10 * hostWindow.s
            }

            DisplayGroupHeader {  hostWindow: dispMenuCol.hostWindow; id: colorGroup; title: Bridge.tr.display_color; visible: dispMenuCol.hasHdr; expanded: dispMenuCol.curOut?.backend === "mutter" }
            Item {
                visible: colorGroup.visible && colorGroup.expanded
                width: parent.width
                height: 23 * hostWindow.s
                Text { anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter; text: "HDR"; color: Bridge.textColor; font.pixelSize: 11 * hostWindow.s }
                MiniSwitch {
                    hostWindow: dispMenuCol.hostWindow
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    Accessible.name: "HDR"
                    enabled: !!dispMenuCol.curOut
                    checked: dispMenuCol.curOut?.hdr === true
                    onToggled: Bridge.setDisplayOption(dispMenuCol.curOut.name, checked ? "hdr-off" : "hdr-on")
                }
            }
            DisplayGroupHeader {  hostWindow: dispMenuCol.hostWindow; id: modeGroup; title: Bridge.tr.display_mode; visible: !!dispMenuCol.curOut && dispMenuCol.curOut.enabled !== false; expanded: !dispMenuCol.layoutOptions }

            // 1. Resolution (Screen Size)
            Text {
                textFormat: Text.PlainText
                visible: modeGroup.visible && modeGroup.expanded
                text: (Bridge.tr.display_res || "Çözünürlük (Boyut)") + (dispMenuCol.curOut ? (" • " + dispMenuCol.curOut.name) : "")
                color: Bridge.autoLight ? "#43546a" : Qt.rgba(1, 1, 1, 0.65)
                font.pixelSize: 9.2 * hostWindow.s
                font.bold: true
            }

            Flow {
                width: parent.width
                spacing: 5 * hostWindow.s
                visible: modeGroup.visible && modeGroup.expanded

                Repeater {
                    model: dispMenuCol.resEntries
                    Rectangle {
                        readonly property bool sel: dispMenuCol.curOut && String(dispMenuCol.curOut.curRes) === String(modelData.res)
                        width: resPillTxt.implicitWidth + 14 * hostWindow.s
                        height: 23 * hostWindow.s
                        radius: hostWindow.look.win10 ? 0 : 8 * hostWindow.s
                        color: sel ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.08)
                        border.width: sel ? 0 : 1
                        border.color: Qt.rgba(1, 1, 1, 0.12)

                        Text {
                            textFormat: Text.PlainText
                            id: resPillTxt
                            anchors.centerIn: parent
                            text: String(modelData.res)
                            color: sel ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                            font.pixelSize: 9.2 * hostWindow.s
                            font.bold: true
                        }
                        PointerReveal { shell: hostWindow }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: dispMenuCol.applyRes(modelData)
                        }
                    }
                }
            }

            // 2. Refresh Rate (Hz)
            Text {
                textFormat: Text.PlainText
                visible: modeGroup.visible && modeGroup.expanded && dispMenuCol.hzModesForCurrentRes.length > 0
                text: Bridge.tr.display_hz || "Tazeleme Oranı"
                color: Bridge.autoLight ? "#43546a" : Qt.rgba(1, 1, 1, 0.65)
                font.pixelSize: 9.2 * hostWindow.s
                font.bold: true
                topPadding: 2 * hostWindow.s
            }

            Flow {
                width: parent.width
                spacing: 5 * hostWindow.s
                visible: modeGroup.visible && modeGroup.expanded && dispMenuCol.hzModesForCurrentRes.length > 0

                Repeater {
                    model: dispMenuCol.hzModesForCurrentRes
                    Rectangle {
                        readonly property bool sel: dispMenuCol.curOut && String(dispMenuCol.curOut.curHz) === String(modelData.label)
                        width: hzPillTxt.implicitWidth + 16 * hostWindow.s
                        height: 23 * hostWindow.s
                        radius: hostWindow.look.win10 ? 0 : 8 * hostWindow.s
                        color: sel ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.08)
                        border.width: sel ? 0 : 1
                        border.color: Qt.rgba(1, 1, 1, 0.12)

                        Text {
                            textFormat: Text.PlainText
                            id: hzPillTxt
                            anchors.centerIn: parent
                            text: String(modelData.label)
                            color: sel ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                            font.pixelSize: 9.2 * hostWindow.s
                            font.bold: true
                        }
                        PointerReveal { shell: hostWindow }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: dispMenuCol.applyHzMode(modelData)
                        }
                    }
                }
            }

            // 3. Screen Orientation (Rotation)
            Text {
                textFormat: Text.PlainText
                visible: modeGroup.visible && modeGroup.expanded
                text: Bridge.tr.display_rot || "Ekran Yönü"
                color: Bridge.autoLight ? "#43546a" : Qt.rgba(1, 1, 1, 0.65)
                font.pixelSize: 9.2 * hostWindow.s
                font.bold: true
                topPadding: 2 * hostWindow.s
            }

            Row {
                width: parent.width
                spacing: 5 * hostWindow.s
                visible: modeGroup.visible && modeGroup.expanded

                Repeater {
                    model: [
                        { k: "normal", lbl: Bridge.tr.rot_normal || "Normal" },
                        { k: "left", lbl: Bridge.tr.rot_left || "90° Sol" },
                        { k: "right", lbl: Bridge.tr.rot_right || "90° Sağ" },
                        { k: "inverted", lbl: Bridge.tr.rot_inverted || "180° Ters" }
                    ]
                    Rectangle {
                        readonly property bool sel: dispMenuCol.curOut && String(dispMenuCol.curOut.curRot || "normal") === modelData.k
                        width: (parent.width - 15 * hostWindow.s) / 4
                        height: 24 * hostWindow.s
                        radius: hostWindow.look.win10 ? 0 : 8 * hostWindow.s
                        color: sel ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.08)
                        border.width: sel ? 0 : 1
                        border.color: Qt.rgba(1, 1, 1, 0.12)

                        Text {
                            textFormat: Text.PlainText
                            anchors.centerIn: parent
                            text: modelData.lbl
                            color: sel ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                            font.pixelSize: 8.8 * hostWindow.s
                            font.bold: true
                        }
                        PointerReveal { shell: hostWindow }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: dispMenuCol.applyRot(modelData.k)
                        }
                    }
                }
            }
        }
    }
}
