import QtQuick

Item {
    id: nav
    required property var hostWindow
    property bool overMedia: false
    readonly property var root: hostWindow
    readonly property real u: root.s
    readonly property var pinned: Bridge.desktopTools.pinned || []
    readonly property string activeMenu: Bridge.ccSubMenu
    readonly property var tabs: Bridge.ccTabOrder || []
    readonly property int totalCount: tabs.length + pinned.length
    readonly property real btnWidth: Math.min(44 * u, Math.floor((width - 8 * u) / Math.max(1, totalCount)))
    readonly property int activePinIdx: pinned.indexOf(activeMenu)
    readonly property int activeSlotIdx: activePinIdx >= 0 ? tabs.length + activePinIdx : -1
    height: 36 * u

    function toolIcon(key) {
        switch (key) {
        case "tools": return "widgets"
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

    function toolTitle(key) {
        if (key === "note") return Bridge.tr.notes
        if (key === "sounds") return Bridge.tr.sound_fx
        return Bridge.tr[key] || key
    }

    Rectangle {
        id: pinnedDock
        anchors.centerIn: parent
        width: pinnedRow.implicitWidth + 6 * nav.u
        height: 34 * nav.u
        radius: nav.root.look.win10 ? 0 : height / 2
        color: nav.overMedia
            ? Qt.rgba(0, 0, 0, 0.28)
            : (nav.root.look.glass ? nav.root.look.glassFill : nav.root.look.tile)
        border.width: nav.u
        border.color: nav.overMedia
            ? Qt.rgba(1, 1, 1, 0.30)
            : (nav.root.look.glass ? nav.root.look.glassRim : nav.root.look.hairline)

        Rectangle {
            anchors.fill: parent
            visible: nav.root.look.glass
            radius: parent.radius
            gradient: Gradient {
                GradientStop { position: 0.0; color: nav.root.look.glassTopSheen }
                GradientStop { position: 0.40; color: nav.root.look.glassMidSheen }
                GradientStop { position: 0.72; color: "transparent" }
                GradientStop { position: 1.0; color: nav.root.look.glassBottomSheen }
            }
        }

        // Sliding iOS 26 Liquid Glass lens pill over the active pinned menu
        Item {
            visible: nav.activeSlotIdx >= 0
            x: Bridge.rtl
                ? (pinnedDock.width - 3 * nav.u - (Math.max(0, nav.activeSlotIdx) + 1) * nav.btnWidth)
                : (3 * nav.u + Math.max(0, nav.activeSlotIdx) * nav.btnWidth)
            y: 2 * nav.u
            width: nav.btnWidth
            height: pinnedDock.height - 4 * nav.u
            z: 2
            Behavior on x {
                enabled: !Bridge.reduceMotion
                NumberAnimation { duration: 240; easing.type: Easing.OutBack; easing.overshoot: 0.42 }
            }

            Rectangle {
                anchors.fill: parent
                anchors.margins: -1.5 * nav.u
                visible: nav.root.look.glass
                radius: nav.root.look.win10 ? 0 : height / 2
                color: Qt.rgba(nav.root.accentCol.r, nav.root.accentCol.g, nav.root.accentCol.b, 0.18)
            }

            Rectangle {
                anchors.fill: parent
                radius: nav.root.look.win10 ? 0 : height / 2
                color: nav.root.look.glass
                    ? Qt.rgba(nav.root.accentCol.r, nav.root.accentCol.g, nav.root.accentCol.b, nav.overMedia ? 0.32 : 0.24)
                    : (nav.overMedia ? Qt.rgba(1, 1, 1, 0.24) : Qt.rgba(nav.root.accentCol.r, nav.root.accentCol.g, nav.root.accentCol.b, 0.16))
                border.width: nav.root.look.glass ? 1.5 * nav.u : 0
                border.color: nav.root.look.mixColor("#ffffff", nav.root.accentCol, 0.58, 0.92)

                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 2 * nav.u
                    visible: nav.root.look.glass
                    radius: nav.root.look.win10 ? 0 : Math.max(0, height / 2)
                    border.width: nav.u
                    border.color: Qt.rgba(1, 1, 1, 0.42)
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, 0.38) }
                        GradientStop { position: 0.40; color: Qt.rgba(1, 1, 1, 0.05) }
                        GradientStop { position: 0.68; color: "transparent" }
                        GradientStop { position: 1.0; color: Qt.rgba(nav.root.accentCol.r, nav.root.accentCol.g, nav.root.accentCol.b, 0.34) }
                    }
                }

                Rectangle {
                    visible: nav.root.look.glass
                    anchors.top: parent.top
                    anchors.topMargin: 1.5 * nav.u
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: Math.max(0, parent.width - 8 * nav.u)
                    height: parent.height * 0.34
                    radius: nav.root.look.win10 ? 0 : height / 2
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, 0.46) }
                        GradientStop { position: 1.0; color: "transparent" }
                    }
                }
            }
        }

        Row {
            id: pinnedRow
            anchors.centerIn: parent
            spacing: 0
            z: 4

            Repeater {
                model: nav.tabs
                Rectangle {
                    id: tabBtn
                    required property string modelData
                    required property int index
                    width: nav.btnWidth
                    height: 28 * nav.u
                    radius: nav.root.look.win10 ? 0 : height / 2
                    color: tabMa.containsMouse
                        ? Qt.rgba(1, 1, 1, nav.overMedia ? 0.18 : 0.10)
                        : "transparent"
                    SysIcon {
                        hostWindow: nav.root
                        anchors.centerIn: parent
                        width: 17 * nav.u
                        height: width
                        kind: tabBtn.modelData === "notifications" ? "bell" : tabBtn.modelData
                        iconColor: nav.overMedia ? "#ffffff" : Bridge.textColor
                        opacity: tabMa.containsMouse ? 1.0 : 0.78
                    }
                    MouseArea {
                        id: tabMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            nav.root.ccPage = tabBtn.index
                            Bridge.closeSubMenu()
                        }
                    }
                }
            }

            Repeater {
                model: nav.pinned
                Rectangle {
                    id: pinBtn
                    required property string modelData
                    readonly property bool selected: nav.activeMenu === modelData
                    width: nav.btnWidth
                    height: 28 * nav.u
                    radius: nav.root.look.win10 ? 0 : height / 2
                    color: !selected && pinMa.containsMouse
                        ? Qt.rgba(1, 1, 1, nav.overMedia ? 0.18 : 0.10)
                        : "transparent"
                    SysIcon {
                        hostWindow: nav.root
                        anchors.centerIn: parent
                        width: 17 * nav.u
                        height: width
                        scale: pinBtn.selected ? 1.08 : 1.0
                        Behavior on scale { enabled: !Bridge.reduceMotion; NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
                        kind: nav.toolIcon(pinBtn.modelData)
                        iconColor: pinBtn.selected ? (nav.overMedia && !nav.root.look.glass ? "#ffffff" : nav.root.accentCol) : (nav.overMedia ? "#ffffff" : Bridge.textColor)
                        opacity: pinBtn.selected ? 1.0 : (pinMa.containsMouse ? 0.96 : 0.78)
                    }
                    MouseArea {
                        id: pinMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: if (!pinBtn.selected) Bridge.openSubMenu(pinBtn.modelData)
                    }
                }
            }
        }
    }
}
