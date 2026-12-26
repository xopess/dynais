import QtQuick

Item {
    id: control
    required property var hostWindow
    required property bool volume
    readonly property var look: hostWindow.look
    readonly property real u: hostWindow.s
    readonly property int pct: volume ? Bridge.volPct : Bridge.briPct
    readonly property string menu: volume ? "audio" : "display"
    readonly property string label: volume ? Bridge.tr.sec_volume : Bridge.tr.sec_brightness
    readonly property real edge: look.hyper ? 0 : 34*u
    readonly property bool menuFocused: menuButton.activeFocus
    readonly property bool live: !hostWindow.ccEditMode
    objectName: "level-" + menu
    implicitHeight: look.sliderHeight * u
    activeFocusOnTab: live
    Accessible.role: Accessible.Slider
    Accessible.name: label
    Accessible.description: hostWindow.percent(pct)
    Accessible.onIncreaseAction: setLevel(pct+4)
    Accessible.onDecreaseAction: setLevel(pct-4)
    Keys.onRightPressed: setLevel(pct+(Bridge.rtl ? -4 : 4))
    Keys.onLeftPressed: setLevel(pct+(Bridge.rtl ? 4 : -4))
    function setLevel(value) {
        if (!live) return
        const clamped = Math.min(100,Math.max(volume ? 0 : 5, Math.round(value)))
        if (volume) Bridge.setSystemVolume(clamped)
        else Bridge.setSystemBrightness(clamped)
    }
    ControlTrack {
        id: track
        objectName: "track-" + control.menu
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.margins: control.edge
        anchors.verticalCenter: parent.verticalCenter
        look: control.look
        unit: control.u
        fraction: control.volume && Bridge.volMuted ? 0 : control.pct/100
        accent: control.hostWindow.accentCol
        hovered: drag.containsMouse || drag.pressed || control.activeFocus
        motion: !Bridge.reduceMotion
        Behavior on fraction {
            enabled: !drag.pressed && !Bridge.reduceMotion
            NumberAnimation { duration: 100; easing.type: Easing.OutCubic }
        }
    }
    MouseArea {
        id: drag
        objectName: "drag-" + control.menu
        anchors.fill: parent
        hoverEnabled: true
        enabled: control.live
        preventStealing: true
        cursorShape: Qt.PointingHandCursor
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        function apply(mx) {
            const side = control.edge + track.thumb/2
            control.setLevel(control.hostWindow.sliderPercent((mx - side)/Math.max(control.u, width-2*side)))
        }
        onPressed: function(mouse) {
            if (mouse.button === Qt.RightButton) Bridge.openSubMenu(control.menu)
            else apply(mouse.x)
        }
        onPositionChanged: function(mouse) { if (pressedButtons & Qt.LeftButton) apply(mouse.x) }
        onWheel: function(event) { control.setLevel(control.pct + (event.angleDelta.y > 0 ? 4 : -4)); event.accepted = true }
    }
    MouseArea {
        anchors.left: parent.left
        width: (control.look.hyper ? 38 : 28)*control.u
        height: parent.height
        enabled: control.live
        cursorShape: Qt.PointingHandCursor
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        pressAndHoldInterval: 320
        onPressAndHold: Bridge.openSubMenu(control.menu)
        onClicked: function(mouse) {
            if (mouse.button === Qt.RightButton) Bridge.openSubMenu(control.menu)
            else if (control.volume) Bridge.toggleMute()
            else Bridge.toggleNightLight()
        }
        SysIcon {
            hostWindow: control.hostWindow
            anchors.centerIn: parent
            width: 17*control.u
            height: width
            kind: control.volume ? (Bridge.volMuted ? "mute" : "volume") : (Bridge.nightLightOn ? "nightlight" : "brightness")
            iconColor: control.look.hyper && track.frac*track.width > parent.width/2
                ? control.look.inkOn(control.hostWindow.accentCol)
                : Bridge.textColor
        }
    }
    MouseArea {
        id: menuButton
        objectName: "arrow-" + control.menu
        anchors.right: parent.right
        width: (control.look.hyper ? 36 : 28)*control.u
        height: parent.height
        cursorShape: Qt.PointingHandCursor
        enabled: control.live
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        activeFocusOnTab: enabled
        Keys.onSpacePressed: Bridge.openSubMenu(control.menu)
        Keys.onReturnPressed: Bridge.openSubMenu(control.menu)
        onClicked: Bridge.openSubMenu(control.menu)
        Accessible.name: control.label + " · " + Bridge.tr.settings
        Accessible.role: Accessible.Button
        Accessible.onPressAction: Bridge.openSubMenu(control.menu)
        Text {
            textFormat: Text.PlainText
            anchors.centerIn: parent
            text: Bridge.rtl ? "‹" : "›"
            color: control.look.hyper && track.frac*track.width > track.width-parent.width/2
                ? control.look.inkOn(control.hostWindow.accentCol)
                : Bridge.textColor
            font.pixelSize: 20*control.u
        }
    }
    Rectangle {
        visible: control.activeFocus || control.menuFocused
        anchors.fill: parent
        radius: control.look.corner(5)*control.u
        border.color: Bridge.textColor
        border.width: control.u
        color: "transparent"
    }
}
