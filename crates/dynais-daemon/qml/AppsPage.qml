import QtQuick
import QtQuick.Window

Column {
    required property var hostWindow
    id: viewRoot
    spacing: hostWindow.look.sectionGap * hostWindow.s

    Repeater {
        model: Bridge.ccAppsSections
        Column {
            id: appsSecCol
            readonly property string secId: modelData.id
            readonly property bool secVis: Boolean(modelData.visible)
            width: viewRoot.parent.width
            spacing: 4 * hostWindow.s
            opacity: (!secVis && hostWindow.ccEditMode) ? 0.48 : 1.0
            visible: hostWindow.ccEditMode || secVis

            SectionEditHeader {
                hostWindow: viewRoot.hostWindow
                pageKey: "apps"
                secId: appsSecCol.secId
                secLabel: modelData.label || ""
                secVisible: appsSecCol.secVis
                secIndex: index
                secCount: Bridge.ccAppsSections.length
            }

            // Extra Quick Toggles Grid
            Loader {
                width: parent.width
                visible: active
                asynchronous: false
                active: (appsSecCol.secVis || hostWindow.ccEditMode) && appsSecCol.secId === "tiles" && hostWindow.visibleAppsTiles.length > 0
                sourceComponent: QuickGrid {
                    look: viewRoot.hostWindow.look
                    unit: viewRoot.hostWindow.s
                    tiles: viewRoot.hostWindow.visibleAppsTiles
                    density: Bridge.ccAppsTileStyle
                    cell: DynamicQuickTile {
                        hostWindow: viewRoot.hostWindow
                        index: parent.slotIndex
                        modelData: parent.entry || ""
                        hero: parent.hero
                        tileStyle: Bridge.ccAppsTileStyle
                        pageKey: "apps"
                        tileCount: Bridge.ccAppsTiles.length
                        gridCols: parent.cols
                        cellW: parent.width
                    }
                }
            }

            // Customizable Quick Application Shortcuts Row
            Loader {
                width: parent.width
                visible: active
                asynchronous: false
                active: (appsSecCol.secVis || hostWindow.ccEditMode) && appsSecCol.secId === "shortcuts" && hostWindow.visibleShortcuts.length > 0
                sourceComponent: EqualRows {
                    id: shortcutGrid
                    columns: Math.max(1, Math.min(hostWindow.visibleShortcuts.length, Math.floor((width + spacing)/(58 * hostWindow.s))))
                    readonly property real baseScH: Bridge.ccShortcutSize === "compact"
                        ? (Bridge.showShortcutLabels ? 36 : 30)
                        : (Bridge.ccShortcutSize === "large" ? (Bridge.showShortcutLabels ? 54 : 46) : (Bridge.showShortcutLabels ? 44 : 38))
                    readonly property real cellHeight: (baseScH + (hostWindow.ccEditMode ? 14 : 0)) * hostWindow.s
                    spacing: 6 * hostWindow.s

                    entries: hostWindow.visibleShortcuts
                    cell: Rectangle {
                        id: scItemRect
                        readonly property var modelData: parent.entry || ({})
                        readonly property int index: parent.slotIndex
                        opacity: modelData.hidden ? 0.52 : 1
                        property int count: Math.max(1, hostWindow.visibleShortcuts.length)
                        property bool isCtxOpen: hostWindow.ctxAppIdx === index
                        readonly property real icSz: Bridge.ccShortcutSize === "compact"
                            ? (Bridge.showShortcutLabels ? 16 : 18)
                            : (Bridge.ccShortcutSize === "large" ? (Bridge.showShortcutLabels ? 25 : 28) : (Bridge.showShortcutLabels ? 20 : 23))
                        height: shortcutGrid.cellHeight
                        radius: hostWindow.look.corner(10) * hostWindow.s
                        color: isCtxOpen ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.24) : Qt.rgba(1, 1, 1, 0.08)
                        border.width: 1
                        border.color: hostWindow.ccEditMode
                            ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.45)
                            : (isCtxOpen ? hostWindow.accentCol : Qt.rgba(1, 1, 1, 0.08))

                        Column {
                            anchors.horizontalCenter: parent.horizontalCenter
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.verticalCenterOffset: hostWindow.ccEditMode ? (-7 * hostWindow.s) : 0
                            spacing: 2 * hostWindow.s

                            Image {
                                anchors.horizontalCenter: parent.horizontalCenter
                                source: modelData.iconUrl || ""
                                width: scItemRect.icSz * hostWindow.s
                                height: scItemRect.icSz * hostWindow.s
                                asynchronous: true
                                sourceSize: Qt.size(Math.max(1, Math.ceil(width * Screen.devicePixelRatio)),
                                                    Math.max(1, Math.ceil(height * Screen.devicePixelRatio)))
                                fillMode: Image.PreserveAspectFit
                                smooth: true
                            }

                            MarqueeText {
                                hostWindow: viewRoot.hostWindow
                                anchors.horizontalCenter: parent.horizontalCenter
                                text: modelData.name || "Uygulama"
                                color: Bridge.textColor
                                fontPixelSize: (Bridge.ccShortcutSize === "compact" ? 8.2 : 9) * hostWindow.s
                                fontBold: true
                                width: scItemRect.width - 6 * hostWindow.s
                                horizontalAlignment: Text.AlignHCenter
                                visible: Bridge.showShortcutLabels
                            }
                        }

                        PointerReveal { shell: hostWindow }
                        MouseArea {
                            anchors.fill: parent
                            enabled: !hostWindow.ccEditMode
                            acceptedButtons: Qt.LeftButton | Qt.RightButton
                            pressAndHoldInterval: 320
                            onClicked: function(mouse) {
                                if (mouse.button === Qt.RightButton) {
                                    if (hostWindow.ctxAppIdx === index) {
                                        hostWindow.ctxAppIdx = -1;
                                    } else {
                                        hostWindow.ctxAppIdx = index;
                                        hostWindow.ctxAppActions = modelData.actions || [];
                                        hostWindow.ctxAppName = modelData.name || "Uygulama";
                                        hostWindow.ctxAppIconUrl = modelData.iconUrl || "";
                                    }
                                } else {
                                    hostWindow.ctxAppIdx = -1;
                                    Bridge.launchShortcut(modelData.cmd);
                                }
                            }
                            onPressAndHold: {
                                hostWindow.ctxAppIdx = index;
                                hostWindow.ctxAppActions = modelData.actions || [];
                                hostWindow.ctxAppName = modelData.name || "Uygulama";
                                hostWindow.ctxAppIconUrl = modelData.iconUrl || "";
                            }
                        }

                        // Reorder App Shortcuts ‹ › in Edit Mode
                        Rectangle {
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.bottom: parent.bottom
                            height: 14 * hostWindow.s
                            radius: hostWindow.look.corner(6) * hostWindow.s
                            color: Qt.rgba(0, 0, 0, 0.55)
                            visible: hostWindow.ccEditMode

                            Row {
                                anchors.centerIn: parent
                                spacing: 8 * hostWindow.s
                                Text {
                                    textFormat: Text.PlainText
                                    text: Bridge.rtl ? "›" : "‹"
                                    color: index > 0 ? "#ffffff" : "#64748b"
                                    font.pixelSize: 10.5 * hostWindow.s
                                    font.bold: true
                                    MouseArea {
                                        anchors.fill: parent
                                        anchors.margins: -4
                                        onClicked: if (index > 0) Bridge.moveAppShortcut(index, -1)
                                    }
                                }
                                SysIcon {
                                    hostWindow: viewRoot.hostWindow
                                    kind: modelData.hidden ? "eye-off" : "eye"
                                    width: 12 * hostWindow.s; height: width
                                    Accessible.role: Accessible.Button
                                    Accessible.name: modelData.name + " · " + (modelData.hidden ? Bridge.tr.sec_hide : Bridge.tr.sec_show)
                                    MouseArea { anchors.fill: parent; onClicked: Bridge.toggleShortcutVisibility(index) }
                                }
                                Text {
                                    textFormat: Text.PlainText
                                    text: Bridge.rtl ? "‹" : "›"
                                    color: index < scItemRect.count - 1 ? "#ffffff" : "#64748b"
                                    font.pixelSize: 10.5 * hostWindow.s
                                    font.bold: true
                                    MouseArea {
                                        anchors.fill: parent
                                        anchors.margins: -4
                                        onClicked: if (index < scItemRect.count - 1) Bridge.moveAppShortcut(index, 1)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // In-Island Right-Click Application Context Menu (e.g. Chrome: Yeni Sekme Aç, Yeni Pencere Aç, Yeni Gizli Pencere Aç)
    Loader {
        width: parent.width
        visible: active
        asynchronous: false
        active: hostWindow.ctxAppIdx >= 0 && hostWindow.ctxAppActions.length > 0
        sourceComponent: Rectangle {
            height: (hostWindow.ctxAppActions.length * 30 + 30) * hostWindow.s
            radius: hostWindow.look.corner(11) * hostWindow.s
            color: Qt.rgba(1, 1, 1, 0.08)
            border.width: 1
            border.color: Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.38)
            clip: true

            Column {
                anchors.fill: parent
                anchors.margins: 6 * hostWindow.s
                spacing: 4 * hostWindow.s

                // Context Menu Header
                Item {
                    width: parent.width
                    height: 20 * hostWindow.s

                    Row {
                        anchors.left: parent.left
                        anchors.leftMargin: 4 * hostWindow.s
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 6 * hostWindow.s

                        Image {
                            width: 14 * hostWindow.s
                            height: 14 * hostWindow.s
                            source: hostWindow.ctxAppIconUrl
                            asynchronous: true
                            sourceSize: Qt.size(Math.max(1, Math.ceil(width * Screen.devicePixelRatio)),
                                                Math.max(1, Math.ceil(height * Screen.devicePixelRatio)))
                            fillMode: Image.PreserveAspectFit
                            smooth: true
                            anchors.verticalCenter: parent.verticalCenter
                            visible: status === Image.Ready && hostWindow.ctxAppIconUrl !== ""
                        }

                        Text {
                            textFormat: Text.PlainText
                            text: hostWindow.ctxAppName + " " + (Bridge.tr.options_suffix || "Seçenekleri")
                            color: hostWindow.accentCol
                            font.pixelSize: 9.5 * hostWindow.s
                            font.bold: true
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }

                    Rectangle {
                        width: 18 * hostWindow.s
                        height: 18 * hostWindow.s
                        radius: hostWindow.look.corner(9) * hostWindow.s
                        color: Qt.rgba(1, 1, 1, 0.12)
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        SysIcon {
                            hostWindow: viewRoot.hostWindow
                            anchors.centerIn: parent
                            kind: "close"
                            iconColor: Bridge.textColor
                            width: 9 * hostWindow.s
                            height: 9 * hostWindow.s
                        }
                        PointerReveal { shell: hostWindow }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: hostWindow.ctxAppIdx = -1
                        }
                    }
                }

                // Context Action Items
                Repeater {
                    model: hostWindow.ctxAppActions
                    Rectangle {
                        width: parent.width
                        height: 26 * hostWindow.s
                        radius: hostWindow.look.win10 ? 0 : 7 * hostWindow.s
                        color: actHover.containsMouse
                            ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.24)
                            : Qt.rgba(1, 1, 1, 0.05)

                        MarqueeText {
                            hostWindow: viewRoot.hostWindow
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.leftMargin: 10 * hostWindow.s
                            anchors.rightMargin: 10 * hostWindow.s
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData.label
                            color: Bridge.textColor
                            fontPixelSize: 10 * hostWindow.s
                            fontBold: actHover.containsMouse
                        }

                        PointerReveal { shell: hostWindow }
                        MouseArea {
                            id: actHover
                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: {
                                var targetCmd = modelData.cmd;
                                hostWindow.ctxAppIdx = -1;
                                Bridge.launchShortcut(targetCmd);
                            }
                        }
                    }
                }
            }
        }
    }
}
