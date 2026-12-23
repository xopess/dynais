import QtQuick
import QtQuick.Window

Column {
    required property var hostWindow
    id: dispMenuCol
    width: dispMenuCol.parent.width
    spacing: 7 * hostWindow.s

    readonly property int safeIdx: Math.max(0, Bridge.displayOutputs.findIndex(o => o.name === hostWindow.selectedDisplayName))
    readonly property var curOut: Bridge.displayOutputs.length > 0 ? Bridge.displayOutputs[safeIdx] : null

    readonly property bool layoutOptions: !!curOut && (curOut.backend === "kscreen" || curOut.backend === "mutter") && Bridge.displayOutputs.length > 1
    readonly property bool hasHdr: !!curOut && typeof curOut.hdr === "boolean" && curOut.enabled
    readonly property var primaryOutput: Bridge.displayOutputs.find(o => o.primary)
    readonly property bool extended: layoutOptions && Bridge.displayOutputs.every(o => o.enabled && o.mirrorId === 0)
    readonly property bool mirrored: layoutOptions && !!primaryOutput && Bridge.displayOutputs.every(o =>
        o.enabled && (o.primary || o.mirrorId === primaryOutput.outputId))

    // Disabled or mirrored connectors do not always produce a new Qt screen.
    Timer {
        interval: 4000
        repeat: true
        running: dispMenuCol.parent.active && Bridge.displayConfirmSec === 0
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
            width: 58 * hostWindow.s; height: 24 * hostWindow.s; radius: 12 * hostWindow.s
            color: Qt.rgba(1, 1, 1, 0.10)
            anchors.left: parent.left
            Text {
                anchors.centerIn: parent
                text: "‹ " + (Bridge.tr.back || "Geri")
                color: Bridge.textColor
                font.pixelSize: 10 * hostWindow.s
                font.bold: true
            }
            MouseArea { anchors.fill: parent; onClicked: Bridge.closeSubMenu() }
        }

        Text {
            anchors.centerIn: parent
            text: Bridge.displayScanning
                ? (Bridge.tr.scanning || "Taranıyor...")
                : (Bridge.tr.display_menu_title || "Ekran & Parlaklık")
            color: Bridge.textColor
            font.pixelSize: 11.5 * hostWindow.s
            font.bold: true
        }

        Rectangle {
            width: 50 * hostWindow.s; height: 24 * hostWindow.s; radius: 12 * hostWindow.s
            color: Qt.rgba(1, 1, 1, 0.10)
            anchors.right: parent.right
            Text {
                anchors.centerIn: parent
                text: Bridge.tr.scan || "Tara"
                color: hostWindow.accentCol
                font.pixelSize: 10 * hostWindow.s
                font.bold: true
            }
            MouseArea { anchors.fill: parent; onClicked: Bridge.refreshDisplays() }
        }
    }

    // NVIDIA-Style 10-Second Display Change Confirmation & Auto-Revert Banner
    Rectangle {
        width: parent.width
        height: 48 * hostWindow.s
        radius: 10 * hostWindow.s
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
                text: (Bridge.tr.display_confirm_q || "Değişiklikler kaydedilsin mi?") + " (" + Bridge.displayConfirmSec + " sn)"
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
                    radius: 8 * hostWindow.s
                    color: Qt.rgba(239/255, 68/255, 68/255, 0.25)
                    border.width: 1
                    border.color: "#ef4444"

                    Text {
                        id: revDispTxt
                        anchors.centerIn: parent
                        text: Bridge.tr.display_revert || "Geri Al"
                        color: "#fca5a5"
                        font.pixelSize: 9.2 * hostWindow.s
                        font.bold: true
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Bridge.revertDisplayChange()
                    }
                }

                Rectangle {
                    width: keepDispTxt.implicitWidth + 14 * hostWindow.s
                    height: 24 * hostWindow.s
                    radius: 8 * hostWindow.s
                    color: "#10b981"

                    Text {
                        id: keepDispTxt
                        anchors.centerIn: parent
                        text: Bridge.tr.display_keep || "Kaydet"
                        color: "#0d0e13"
                        font.pixelSize: 9.2 * hostWindow.s
                        font.bold: true
                    }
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
            radius: 10 * hostWindow.s
            color: Bridge.darkTheme
                ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.22)
                : Qt.rgba(251/255, 191/255, 36/255, 0.22)
            border.width: 1
            border.color: Bridge.darkTheme ? hostWindow.accentCol : "#fbbf24"

            Row {
                anchors.centerIn: parent
                spacing: 6 * hostWindow.s
                SysIcon {
                    hostWindow: dispMenuCol.hostWindow
                    kind: Bridge.darkTheme ? "moon" : "brightness"
                    iconColor: Bridge.darkTheme ? hostWindow.accentCol : "#fbbf24"
                    width: 13.5 * hostWindow.s
                    height: 13.5 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                }
                Text {
                    text: Bridge.darkTheme ? (Bridge.tr.dark || "Koyu") : (Bridge.tr.light || "Açık")
                    color: Bridge.textColor
                    font.pixelSize: 10 * hostWindow.s
                    font.bold: true
                    anchors.verticalCenter: parent.verticalCenter
                }
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: Bridge.toggleDarkTheme()
            }
        }

        Rectangle {
            width: (parent.width - 6 * hostWindow.s) / 2
            height: 32 * hostWindow.s
            radius: 10 * hostWindow.s
            color: Bridge.nightLightOn ? "#f59e0b" : Qt.rgba(1, 1, 1, 0.08)
            Behavior on color { enabled: !Bridge.reduceMotion; ColorAnimation { duration: 150; easing.type: Easing.OutCubic } }

            Row {
                anchors.centerIn: parent
                spacing: 6 * hostWindow.s
                SysIcon {
                    hostWindow: dispMenuCol.hostWindow
                    kind: "nightlight"
                    iconColor: Bridge.nightLightOn ? "#0d0e13" : "#fbbf24"
                    width: 13.5 * hostWindow.s
                    height: 13.5 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                }
                Text {
                    text: Bridge.tr.night_light || "Gece Işığı"
                    color: Bridge.nightLightOn ? "#0d0e13" : Bridge.textColor
                    font.pixelSize: 10 * hostWindow.s
                    font.bold: true
                    anchors.verticalCenter: parent.verticalCenter
                }
            }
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
        width: parent.width
        height: 28 * hostWindow.s
        radius: 9 * hostWindow.s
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
            fillColor: "#fbbf24"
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
                iconColor: (dispBriCard.isFill && dispBriCard.animFrac > 0.08) ? "#0d0e13" : "#fbbf24"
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
                    radius: 2.75 * hostWindow.s
                    color: Qt.rgba(1, 1, 1, 0.16)

                    Rectangle {
                        anchors.left: parent.left
                        width: parent.width * dispBriCard.animFrac
                        height: parent.height
                        radius: parent.radius
                        color: "#fbbf24"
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
                text: Bridge.briPct + "%"
                color: (dispBriCard.isFill && dispBriCard.animFrac > 0.80) ? "#0d0e13" : Bridge.textColor
                Behavior on color { enabled: !Bridge.reduceMotion; ColorAnimation { duration: 90 } }
                font.pixelSize: 10 * hostWindow.s
                font.bold: true
                width: 32 * hostWindow.s
                horizontalAlignment: Text.AlignRight
                anchors.verticalCenter: parent.verticalCenter
            }
        }
    }

    // Scrollable Resolution, Refresh Rate & Orientation Controls
    Flickable {
        id: dispFlick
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
                        radius: 8 * hostWindow.s
                        color: sel ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.09)
                        Text {
                            id: monTxt
                            anchors.centerIn: parent
                            text: modelData.name || ("Ekran " + (index + 1))
                            color: sel ? "#0d0e13" : Bridge.textColor
                            font.pixelSize: 9.2 * hostWindow.s
                            font.bold: true
                        }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: hostWindow.selectedDisplayName = modelData.name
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
                        radius: 8 * hostWindow.s
                        color: modelData.selected ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.1)
                        opacity: modelData.available ? 1 : 0.5
                        Text {
                            id: optionText
                            anchors.centerIn: parent
                            text: modelData.label
                            font.pixelSize: 10 * hostWindow.s
                            color: modelData.selected ? "#0d0e13" : Bridge.textColor
                        }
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
                visible: layoutGroup.visible && layoutGroup.expanded && dispMenuCol.curOut?.canMirror === false
                width: parent.width
                wrapMode: Text.Wrap
                color: Bridge.textColor
                font.pixelSize: 10 * hostWindow.s
                text: dispMenuCol.curOut?.mirrorUnsupported ? Bridge.tr.display_no_clone_support : Bridge.tr.display_no_clone_mode
            }

            Text {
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
                    checked: dispMenuCol.curOut?.hdr === true
                    onToggled: Bridge.setDisplayOption(dispMenuCol.curOut.name, checked ? "hdr-off" : "hdr-on")
                }
            }
            DisplayGroupHeader {  hostWindow: dispMenuCol.hostWindow; id: modeGroup; title: Bridge.tr.display_mode; visible: !!dispMenuCol.curOut && dispMenuCol.curOut.enabled !== false; expanded: !dispMenuCol.layoutOptions }

            // 1. Resolution (Screen Size)
            Text {
                visible: modeGroup.visible && modeGroup.expanded
                text: (Bridge.tr.display_res || "Çözünürlük (Boyut)") + (dispMenuCol.curOut ? (" • " + dispMenuCol.curOut.name) : "")
                color: Qt.rgba(1, 1, 1, 0.65)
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
                        radius: 8 * hostWindow.s
                        color: sel ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.08)
                        border.width: sel ? 0 : 1
                        border.color: Qt.rgba(1, 1, 1, 0.12)

                        Text {
                            id: resPillTxt
                            anchors.centerIn: parent
                            text: String(modelData.res)
                            color: sel ? "#0d0e13" : Bridge.textColor
                            font.pixelSize: 9.2 * hostWindow.s
                            font.bold: true
                        }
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
                visible: modeGroup.visible && modeGroup.expanded && dispMenuCol.hzModesForCurrentRes.length > 0
                text: Bridge.tr.display_hz || "Tazeleme Oranı"
                color: Qt.rgba(1, 1, 1, 0.65)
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
                        radius: 8 * hostWindow.s
                        color: sel ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.08)
                        border.width: sel ? 0 : 1
                        border.color: Qt.rgba(1, 1, 1, 0.12)

                        Text {
                            id: hzPillTxt
                            anchors.centerIn: parent
                            text: String(modelData.label)
                            color: sel ? "#0d0e13" : Bridge.textColor
                            font.pixelSize: 9.2 * hostWindow.s
                            font.bold: true
                        }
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
                visible: modeGroup.visible && modeGroup.expanded
                text: Bridge.tr.display_rot || "Ekran Yönü"
                color: Qt.rgba(1, 1, 1, 0.65)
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
                        radius: 8 * hostWindow.s
                        color: sel ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.08)
                        border.width: sel ? 0 : 1
                        border.color: Qt.rgba(1, 1, 1, 0.12)

                        Text {
                            anchors.centerIn: parent
                            text: modelData.lbl
                            color: sel ? "#0d0e13" : Bridge.textColor
                            font.pixelSize: 8.8 * hostWindow.s
                            font.bold: true
                        }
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
