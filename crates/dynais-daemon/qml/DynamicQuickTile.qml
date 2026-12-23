import QtQuick
import QtQuick.Window

Rectangle {
    required property var hostWindow
    id: dqt
    required property string modelData
    required property int index
    readonly property string tileId: dqt.modelData
    property string tileStyle: "normal"
    property string pageKey: "controls"
    readonly property int tileIndex: dqt.index
    property int tileCount: 4
    property int gridCols: 4
    property real cellW: 72 * hostWindow.s

    readonly property bool showLabel: Bridge.showCcTileLabels || hostWindow.ccEditMode
    readonly property bool wiredTile: tileId === "wifi" && (Bridge.wiredConnected || (!Bridge.wifiPresent && Bridge.wiredAvailable))
    readonly property bool usable: tileId === "bluetooth" ? Bridge.btPresent : tileId !== "wifi" || Bridge.wifiPresent || Bridge.wiredAvailable
    readonly property bool tileHidden: Bridge.ccHiddenTiles.indexOf(tileId) >= 0
    opacity: tileHidden || !usable ? 0.52 : 1
    readonly property bool hasBtBat: tileId === "bluetooth" && Bridge.btOn && Bridge.btConnectedCount > 0 && Bridge.btBatteryPct >= 0
    readonly property int animMs: Math.max(80, Math.min(800, Bridge.ccBtnAnimSpeedMs || 240))
    readonly property string animStyle: Bridge.reduceMotion ? "none" : (Bridge.ccBtnAnim || "bounce")

    property real animScale: 1.0
    property real animFlipX: 1.0
    property real animOffsetX: 0.0
    property real animGlowAlpha: 0.0
    property real animPulseProg: 0.0
    property real iconRot: 0.0
    property real iconScale: 1.0
    property real iconOffsetY: 0.0

    readonly property bool isActive: {
        if (tileId === "wifi") return wiredTile ? Bridge.wiredConnected : Bridge.wifiOn;
        if (tileId === "bluetooth") return Bridge.btOn;
        if (tileId === "powerprofile") return Bridge.powerProfile === "performance" || Bridge.powerProfile === "power-saver";
        if (tileId === "caffeine") return Bridge.caffeineOn;
        if (tileId === "hotspot") return Bridge.hotspotOn;
        if (tileId === "nightlight") return Bridge.nightLightOn;
        if (tileId === "airplane") return Bridge.airplaneOn;
        if (tileId === "dnd") return Bridge.dndOn;
        return false;
    }

    property bool initialized: false
    Component.onCompleted: initialized = true
    onIsActiveChanged: {
        if (initialized && !Bridge.reduceMotion && hostWindow.mode === "control_center") {
            playIcon();
        }
    }

    readonly property string iconKind: {
        if (tileId === "wifi") {
            if (wiredTile) return "ethernet";
            if (!Bridge.wifiOn) return "wifi-off";
            if (Bridge.wifiSsid === "") return "wifi-0";
            if (Bridge.wifiSignalPct >= 67) return "wifi-3";
            if (Bridge.wifiSignalPct >= 34) return "wifi-2";
            return "wifi-1";
        }
        if (tileId === "bluetooth") return "bluetooth";
        if (tileId === "powerprofile") {
            if (Bridge.powerProfile === "power-saver") return "power-saver";
            if (Bridge.powerProfile === "performance") return "power-perf";
            return "power-balanced";
        }
        if (tileId === "caffeine") return "caffeine";
        if (tileId === "hotspot") return "hotspot";
        if (tileId === "nightlight") return "nightlight";
        if (tileId === "airplane") return "airplane";
        if (tileId === "dnd") return "dnd";
        return "wifi";
    }

    readonly property string tileLabel: {
        if (tileId === "wifi") {
            if (wiredTile) return Bridge.tr.wired_connection + (Bridge.wifiPresent ? " ▾" : "");
            var wLbl = (Bridge.wifiOn && Bridge.wifiSsid !== "") ? Bridge.wifiSsid : (Bridge.tr.wifi || "Wi-Fi");
            return wLbl + " ▾";
        }
        if (tileId === "bluetooth") {
            if (!Bridge.btOn || Bridge.btConnectedCount <= 0) return (Bridge.tr.bluetooth || "Bluetooth") + " ▾";
            if (Bridge.btConnectedCount === 1 && Bridge.btConnectedName !== "") return Bridge.btConnectedName + " ▾";
            return Bridge.btConnectedCount + " " + (Bridge.tr.devices_suffix || "Cihaz") + " ▾";
        }
        if (tileId === "powerprofile") {
            if (Bridge.powerProfile === "power-saver") return Bridge.tr.power_saver || "Tasarruf";
            if (Bridge.powerProfile === "performance") return Bridge.tr.power_perf || "Performans";
            return Bridge.tr.power_balanced || "Dengeli";
        }
        if (tileId === "caffeine") {
            if (Bridge.caffeineOn && Bridge.caffeineRemainingMin > 0)
                return Bridge.caffeineRemainingMin + " " + (Bridge.tr.unit_min || "dk");
            return Bridge.tr.caffeine || "Uyanık Tut";
        }
        if (tileId === "hotspot") return Bridge.tr.hotspot || "Hotspot";
        if (tileId === "nightlight") return Bridge.tr.night_light || "Gece Işığı";
        if (tileId === "airplane") return Bridge.tr.airplane || "Uçak Modu";
        if (tileId === "dnd") {
            if (Bridge.dndOn && Bridge.dndRemainingMin > 0)
                return Bridge.dndRemainingMin + " " + (Bridge.tr.unit_min || "dk");
            return Bridge.tr.dnd || "Rahatsız Etme";
        }
        return tileId;
    }

    readonly property color fgColor: {
        if (tileId === "powerprofile" && Bridge.powerProfile === "balanced") return Bridge.textColor;
        return isActive ? "#0d0e13" : Bridge.textColor;
    }

    readonly property color icColor: {
        if (tileId === "powerprofile" && Bridge.powerProfile === "balanced") return hostWindow.accentCol;
        return isActive ? "#0d0e13" : Bridge.textColor;
    }

    width: Math.max(40 * hostWindow.s, dqt.cellW)
    height: (dqt.showLabel
        ? (tileStyle === "compact" ? 34 : (tileStyle === "large" ? 40 : 44))
        : (tileStyle === "compact" ? 30 : 36)) * hostWindow.s + (hostWindow.ccEditMode ? 16 * hostWindow.s : 0)
    radius: 11 * hostWindow.s
    color: {
        if (tileId === "powerprofile") {
            if (Bridge.powerProfile === "power-saver") return "#10b981";
            if (Bridge.powerProfile === "performance") return hostWindow.accentCol;
            return Qt.rgba(1, 1, 1, 0.08);
        }
        return isActive ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.08);
    }
    Behavior on color { enabled: !Bridge.reduceMotion; ColorAnimation { duration: 170 } }
    border.width: hostWindow.ccEditMode ? 1 : 0
    border.color: Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.45)

    transform: [
        Scale {
            origin.x: dqt.width * 0.5
            origin.y: dqt.height * 0.5
            xScale: dqt.animScale * dqt.animFlipX
            yScale: dqt.animScale
        },
        Translate {
            x: dqt.animOffsetX
        }
    ]

    property var iconMotion: null
    property var buttonMotion: null
    property string buttonMotionStyle: ""
    function releaseMotion(animation) {
        if (buttonMotion === animation) buttonMotion = null;
        if (iconMotion === animation) iconMotion = null;
    }

    function resetMotionState() {
        animScale = 1.0;
        animFlipX = 1.0;
        animOffsetX = 0.0;
        animGlowAlpha = 0.0;
        animPulseProg = 0.0;
    }

    function playIcon() {
        if (Bridge.reduceMotion) return;
        if (!iconMotion) iconMotion = hostWindow.tilePopAnimation.createObject(dqt, {tile: dqt});
        iconMotion.restart();
    }

    function playClickAnim() {
        if (Bridge.reduceMotion) return;
        playIcon();
        const effect = hostWindow.tileAnimations[dqt.animStyle];
        if (!effect) {
            if (buttonMotion) {
                buttonMotion.stop();
                buttonMotion.destroy();
                buttonMotion = null;
                buttonMotionStyle = "";
            }
            resetMotionState();
            return;
        }
        if (buttonMotion && buttonMotionStyle !== dqt.animStyle) {
            buttonMotion.stop();
            buttonMotion.destroy();
            buttonMotion = null;
            resetMotionState();
        }
        if (!buttonMotion) {
            buttonMotion = effect.createObject(dqt, {tile: dqt});
            buttonMotionStyle = dqt.animStyle;
        }
        buttonMotion.restart();
    }

    // Visual overlay for Glow & Pulse animations
    Rectangle {
        anchors.fill: parent
        radius: parent.radius
        color: "#ffffff"
        opacity: dqt.animGlowAlpha
        visible: opacity > 0.01
    }
    Rectangle {
        anchors.centerIn: parent
        width: parent.width * (0.72 + 0.42 * dqt.animPulseProg)
        height: parent.height * (0.72 + 0.42 * dqt.animPulseProg)
        radius: parent.radius * (0.8 + 0.35 * dqt.animPulseProg)
        color: "transparent"
        border.width: 2 * hostWindow.s
        border.color: hostWindow.accentCol
        opacity: (dqt.animPulseProg > 0.005 && dqt.animPulseProg < 0.995) ? (1.0 - dqt.animPulseProg) * 0.90 : 0.0
        visible: opacity > 0.01
    }

    function triggerTile(isRightOrHold) {
        if (hostWindow.ccEditMode) return;
        dqt.playClickAnim();
        if (tileId === "wifi") {
            if (isRightOrHold) {
                if (Bridge.wifiPresent) Bridge.openSubMenu("wifi");
            } else if (wiredTile) Bridge.toggleWired();
            else Bridge.toggleWifi();
        } else if (tileId === "bluetooth") {
            if (isRightOrHold) Bridge.openSubMenu("bluetooth");
            else Bridge.toggleBluetooth();
        } else if (tileId === "powerprofile") {
            if (isRightOrHold) Bridge.openSubMenu("powerprofile");
            else Bridge.cyclePowerProfile();
        } else if (tileId === "caffeine") {
            if (isRightOrHold) Bridge.openSubMenu("caffeine");
            else Bridge.toggleCaffeine();
        } else if (tileId === "hotspot") {
            if (isRightOrHold) Bridge.openSubMenu("hotspot");
            else Bridge.toggleHotspot();
        } else if (tileId === "nightlight") {
            if (isRightOrHold) Bridge.openSubMenu("display");
            else Bridge.toggleNightLight();
        } else if (tileId === "airplane") {
            if (isRightOrHold) Bridge.openSubMenu("airplane");
            else Bridge.toggleAirplaneMode();
        } else if (tileId === "dnd") {
            if (isRightOrHold) Bridge.openSubMenu("dnd");
            else Bridge.toggleDnd();
        }
    }

    // Wide Android 2-Column Pill Layout
    Loader {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.leftMargin: 10 * hostWindow.s
        anchors.rightMargin: 8 * hostWindow.s
        height: (dqt.showLabel ? 40 : 36) * hostWindow.s
        visible: active
        asynchronous: false
        active: dqt.tileStyle === "large"
        sourceComponent: Item {

            SysIcon {
                hostWindow: dqt.hostWindow
                id: lgIcon
                anchors.left: dqt.showLabel ? parent.left : undefined
                anchors.horizontalCenter: dqt.showLabel ? undefined : parent.horizontalCenter
                anchors.verticalCenter: parent.verticalCenter
                anchors.verticalCenterOffset: dqt.iconOffsetY
                kind: dqt.iconKind
                iconColor: dqt.icColor
                width: 15 * hostWindow.s
                height: 15 * hostWindow.s
                rotation: dqt.iconRot
                scale: dqt.iconScale
            }

            Rectangle {
                id: lgBtBatPill
                visible: dqt.hasBtBat
                width: lgBtBatTxt.implicitWidth + 8 * hostWindow.s
                height: 15 * hostWindow.s
                radius: 7.5 * hostWindow.s
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                color: dqt.isActive ? Qt.rgba(0, 0, 0, 0.22) : Qt.rgba(1, 1, 1, 0.14)

                Text {
                    id: lgBtBatTxt
                    anchors.centerIn: parent
                    text: Bridge.btBatteryPct + "%"
                    color: dqt.fgColor
                    font.pixelSize: 8.2 * hostWindow.s
                    font.bold: true
                }
            }

            MarqueeText {
                hostWindow: dqt.hostWindow
                visible: dqt.showLabel
                anchors.left: lgIcon.right
                anchors.right: dqt.hasBtBat ? lgBtBatPill.left : parent.right
                anchors.leftMargin: 8 * hostWindow.s
                anchors.rightMargin: dqt.hasBtBat ? (5 * hostWindow.s) : 0
                anchors.verticalCenter: parent.verticalCenter
                text: dqt.tileLabel
                color: dqt.fgColor
                fontPixelSize: 9.8 * hostWindow.s
                fontBold: true
            }
        }
    }

    // Standard & Compact 4-Column Layout
    Loader {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: parent.height - (hostWindow.ccEditMode ? 16 * hostWindow.s : 0)
        visible: active
        asynchronous: false
        active: dqt.tileStyle !== "large"
        sourceComponent: Item {

            // Connected Bluetooth battery badge on right side
            Rectangle {
                visible: dqt.hasBtBat
                width: smBtBatTxt.implicitWidth + 5 * hostWindow.s
                height: 12 * hostWindow.s
                radius: 6 * hostWindow.s
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.rightMargin: 3 * hostWindow.s
                anchors.topMargin: 3 * hostWindow.s
                color: dqt.isActive ? Qt.rgba(0, 0, 0, 0.22) : Qt.rgba(1, 1, 1, 0.16)

                Text {
                    id: smBtBatTxt
                    anchors.centerIn: parent
                    text: Bridge.btBatteryPct + "%"
                    color: dqt.fgColor
                    font.pixelSize: 7.2 * hostWindow.s
                    font.bold: true
                }
            }

            Column {
                anchors.centerIn: parent
                spacing: (dqt.tileStyle === "compact" ? 1.5 : 3) * hostWindow.s

                SysIcon {
                    hostWindow: dqt.hostWindow
                    anchors.horizontalCenter: parent.horizontalCenter
                    kind: dqt.iconKind
                    iconColor: dqt.icColor
                    width: (dqt.tileStyle === "compact" ? 13.5 : 15.5) * hostWindow.s
                    height: (dqt.tileStyle === "compact" ? 13.5 : 15.5) * hostWindow.s
                    rotation: dqt.iconRot
                    scale: dqt.iconScale
                    transform: Translate { y: dqt.iconOffsetY }
                }
                MarqueeText {
                    hostWindow: dqt.hostWindow
                    visible: dqt.showLabel
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: dqt.width - 6 * hostWindow.s
                    horizontalAlignment: Text.AlignHCenter
                    text: dqt.tileLabel
                    color: dqt.fgColor
                    fontPixelSize: (dqt.tileStyle === "compact" ? 8.2 : 9) * hostWindow.s
                    fontBold: true
                }
            }
        }
    }

    MouseArea {
        anchors.fill: parent
        enabled: !hostWindow.ccEditMode && dqt.usable
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        pressAndHoldInterval: 320
        property bool _held: false
        onPressed: _held = false
        onClicked: function(mouse) {
            if (_held) {
                _held = false;
                return;
            }
            dqt.triggerTile(mouse.button === Qt.RightButton);
        }
        onPressAndHold: {
            _held = true;
            dqt.triggerTile(true);
        }
    }

    // Edit Mode Action Strip: Clean Left ‹ and Right › Buttons (Zero Overlap!)
    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: 16 * hostWindow.s
        radius: 6 * hostWindow.s
        color: Qt.rgba(0, 0, 0, 0.58)
        visible: hostWindow.ccEditMode

        Row {
            anchors.centerIn: parent
            spacing: 3 * hostWindow.s

            Rectangle {
                width: 17 * hostWindow.s
                height: 13 * hostWindow.s
                radius: 4 * hostWindow.s
                color: dqt.tileIndex > 0 ? Qt.rgba(1, 1, 1, 0.16) : "transparent"
                Text {
                    anchors.centerIn: parent
                    text: Bridge.rtl ? "›" : "‹"
                    color: dqt.tileIndex > 0 ? "#ffffff" : "#64748b"
                    font.pixelSize: 11 * hostWindow.s
                    font.bold: true
                }
                MouseArea {
                    anchors.fill: parent
                    onClicked: if (dqt.tileIndex > 0) Bridge.moveCcTile(dqt.pageKey, dqt.tileIndex, -1)
                }
            }

            Rectangle {
                width: 22 * hostWindow.s
                height: 13 * hostWindow.s
                radius: 4 * hostWindow.s
                color: Qt.rgba(1, 1, 1, 0.14)
                SysIcon {  hostWindow: dqt.hostWindow; anchors.centerIn: parent; kind: dqt.tileHidden ? "eye-off" : "eye"; width: 12 * hostWindow.s; height: width }
                Accessible.role: Accessible.Button
                Accessible.name: dqt.tileLabel + " · " + (dqt.tileHidden ? Bridge.tr.sec_hide : Bridge.tr.sec_show)
                MouseArea { anchors.fill: parent; onClicked: Bridge.toggleCcTileVisibility(dqt.tileId) }
            }

            Rectangle {
                width: 17 * hostWindow.s
                height: 13 * hostWindow.s
                radius: 4 * hostWindow.s
                color: dqt.tileIndex < dqt.tileCount - 1 ? Qt.rgba(1, 1, 1, 0.16) : "transparent"
                Text {
                    anchors.centerIn: parent
                    text: Bridge.rtl ? "‹" : "›"
                    color: dqt.tileIndex < dqt.tileCount - 1 ? "#ffffff" : "#64748b"
                    font.pixelSize: 11 * hostWindow.s
                    font.bold: true
                }
                MouseArea {
                    anchors.fill: parent
                    onClicked: if (dqt.tileIndex < dqt.tileCount - 1) Bridge.moveCcTile(dqt.pageKey, dqt.tileIndex, 1)
                }
            }
        }
    }
}
