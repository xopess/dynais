import QtQuick
import QtQuick.Window

// Resolve the editor, navigation and tab hosts only while the panel is open.
Column {
    required property var hostWindow
    readonly property var root: hostWindow
    property alias searchInput: ccSearchTop.input
    readonly property bool scrollableTiles: ccPagesBox.interactive
    spacing: 8 * root.s

    // Top Header: stats (or the search box when every stat is hidden) + Power + Settings
    Item {
        id: ccHeader
        width: parent.width
        height: 28 * root.s

        WheelHandler {
            target: null
            acceptedDevices: PointerDevice.AllDevices
            orientation: Qt.Vertical | Qt.Horizontal
            onWheel: function(event) {
                root.switchPageByWheel(event);
                event.accepted = true;
            }
        }

        CcSearchBar {
            hostWindow: root
            id: ccSearchTop
            anchors.left: parent.left
            anchors.right: topActionBtns.left
            anchors.rightMargin: 8 * root.s
            anchors.verticalCenter: parent.verticalCenter
            height: 28 * root.s
        }

        Row {
            id: topActionBtns
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: 6 * root.s

            // The brightness slider normally owns the display submenu arrow.
            LiveButton {
                objectName: "desktopDisplayButton"
                visible: !Bridge.canAdjustBrightness
                hostWindow: root
                label: ""
                Accessible.name: Bridge.tr.display_outputs
                width: 24 * root.s
                height: width
                color: root.look.glass ? root.look.glassFill : "transparent"
                SysIcon {
                    hostWindow: root
                    anchors.centerIn: parent
                    kind: "bt-computer"
                    iconColor: Bridge.textColor
                    width: 16 * root.s
                    height: width
                }
                onClicked: {
                    root.powerMenuOpen = false
                    Bridge.openSubMenu("display")
                }
            }

            LiveButton {
                objectName: "desktopToolsButton"
                hostWindow: root
                label: ""
                Accessible.name: Bridge.tr.tools
                width: 24 * root.s
                height: width
                radius: root.look.corner(12) * root.s
                color: root.look.glass ? root.look.glassFill : "transparent"
                SysIcon {
                    hostWindow: root
                    anchors.centerIn: parent
                    kind: "widgets"
                    iconColor: Bridge.textColor
                    width: 16 * root.s
                    height: width
                }
                onClicked: {
                    root.powerMenuOpen = false
                    Bridge.openSubMenu("tools")
                }
            }

            Rectangle {
                width: 24 * root.s; height: 24 * root.s; radius: root.look.corner(12) * root.s
                color: root.powerMenuOpen ? root.look.glassTint("#ef4444", 0.85)
                    : root.look.glass ? Qt.rgba(239/255, 68/255, 68/255, 0.24)
                    : (root.look.one || root.look.win10 || root.look.win11) ? "transparent" : Qt.rgba(239/255, 68/255, 68/255, 0.22)
                activeFocusOnTab: visible
                Accessible.role: Accessible.Button
                Accessible.name: Bridge.tr.settings_power_menu
                Accessible.onPressAction: root.powerMenuOpen = !root.powerMenuOpen
                Keys.onSpacePressed: root.powerMenuOpen = !root.powerMenuOpen
                Keys.onReturnPressed: root.powerMenuOpen = !root.powerMenuOpen
                border.width: activeFocus ? root.s : 0
                border.color: Bridge.textColor
                visible: Bridge.powerButtons.length > 0
                SysIcon {
                    hostWindow: root
                    anchors.centerIn: parent
                    kind: "power"
                    iconColor: Bridge.autoLight && !root.powerMenuOpen ? "#941c27" : "#ffffff"
                    width: (root.look.classic ? 12 : 16) * root.s
                    height: width
                }
                PointerReveal { shell: root }
                MouseArea {
                    anchors.fill: parent
                    onClicked: root.powerMenuOpen = !root.powerMenuOpen
                }
            }

            Loader {
                active: !root.look.win11
                visible: active
                sourceComponent: actionGroup
            }
        }
    }

    Component {
        id: actionGroup
        Row {
            spacing: 6 * root.s
            Rectangle {
                width: (root.look.win11 ? 30 : 24) * root.s; height: width; radius: root.look.corner(12) * root.s
                objectName: "customize"
                Accessible.role: Accessible.Button
                Accessible.name: Bridge.tr.edit_mode_title
                activeFocusOnTab: visible
                Accessible.onPressAction: toggleEdit()
                Keys.onSpacePressed: toggleEdit()
                Keys.onReturnPressed: toggleEdit()
                border.width: activeFocus ? root.s : 0
                border.color: root.ccEditMode ? root.look.inkOn(root.accentCol) : Bridge.textColor
                color: root.ccEditMode ? root.look.glassTint(root.accentCol)
                    : root.look.glass ? root.look.glassFill
                    : root.look.classic || root.look.hyper ? Qt.rgba(1,1,1,0.1) : "transparent"
                visible: root.activeTabId === "controls" || root.activeTabId === "apps" || root.ccEditMode
                SysIcon {
                    hostWindow: root
                    anchors.centerIn: parent
                    kind: "edit"
                    iconColor: root.ccEditMode ? root.look.inkOn(root.accentCol) : Bridge.textColor
                    width: (root.look.classic ? 12 : 16) * root.s
                    height: width
                }
                function toggleEdit() {
                    root.ctxAppIdx = -1;
                    if (root.ccEditMode) {
                        var kt = root.activeTabId;
                        Bridge.cancelCcEdit();
                        root.ccEditMode = false;
                        root.ccPage = root.tabIndexOf(kt);
                    } else {
                        Bridge.beginCcEdit();
                        root.ccEditMode = true;
                    }
                }
                PointerReveal { shell: root }
                MouseArea {
                    anchors.fill: parent
                    onClicked: parent.toggleEdit()
                }
            }

            Rectangle {
                width: (root.look.win11 ? 30 : 24) * root.s; height: width; radius: root.look.corner(12) * root.s
                color: root.look.classic || root.look.hyper ? Qt.rgba(1,1,1,0.1) : "transparent"
                Accessible.role: Accessible.Button
                Accessible.name: Bridge.tr.settings
                activeFocusOnTab: visible
                Accessible.onPressAction: Bridge.openGuiSettings()
                Keys.onSpacePressed: Bridge.openGuiSettings()
                Keys.onReturnPressed: Bridge.openGuiSettings()
                border.width: activeFocus ? root.s : 0
                border.color: Bridge.textColor
                SysIcon {
                    hostWindow: root
                    anchors.centerIn: parent
                    kind: "settings"
                    iconColor: Bridge.textColor
                    width: (root.look.classic ? 12 : 16) * root.s
                    height: width
                }
                PointerReveal { shell: root }
                MouseArea {
                    anchors.fill: parent
                    onClicked: Bridge.openGuiSettings()
                }
            }
        }
    }

    // Customizable Dynamic Power Menu Row
    Loader {
        width: parent.width
        visible: active
        asynchronous: false
        active: root.powerMenuOpen && Bridge.powerButtons.length > 0
        sourceComponent: Row {
            height: (Bridge.powerCompact ? 32 : 40) * root.s
            spacing: 6 * root.s

            Repeater {
                model: Bridge.powerButtons
                Rectangle {
                    id: pwrBtnItem
                    property int cnt: Math.max(1, Bridge.powerButtons.length)
                    width: (parent.width - (cnt - 1) * 6 * root.s) / cnt
                    height: (Bridge.powerCompact ? 32 : 40) * root.s
                    radius: root.look.corner(9) * root.s
                    color: modelData.tone === "danger"
                        ? Qt.rgba(239/255, 68/255, 68/255, 0.25)
                        : (modelData.tone === "warn" ? Qt.rgba(245/255, 158/255, 11/255, 0.22) : Qt.rgba(1, 1, 1, 0.09))
                    border.width: (modelData.tone === "danger" || modelData.tone === "warn") ? 1 : 0
                    border.color: modelData.tone === "danger"
                        ? Qt.rgba(239/255, 68/255, 68/255, 0.5)
                        : Qt.rgba(245/255, 158/255, 11/255, 0.45)

                    property color itemFg: modelData.tone === "danger"
                        ? "#f87171"
                        : (modelData.tone === "warn" ? "#fbbf24" : Bridge.textColor)

                    SysIcon {
                        hostWindow: root
                        anchors.centerIn: parent
                        kind: modelData.icon
                        iconColor: pwrBtnItem.itemFg
                        width: 14 * root.s
                        height: 14 * root.s
                        visible: Bridge.powerCompact
                    }

                    Column {
                        anchors.centerIn: parent
                        width: parent.width - 6 * root.s
                        spacing: 3 * root.s
                        visible: !Bridge.powerCompact

                        SysIcon {
                            hostWindow: root
                            kind: modelData.icon
                            iconColor: pwrBtnItem.itemFg
                            width: 12 * root.s
                            height: 12 * root.s
                            anchors.horizontalCenter: parent.horizontalCenter
                        }
                        Text {
                            textFormat: Text.PlainText
                            width: parent.width
                            text: modelData.label
                            color: pwrBtnItem.itemFg
                            font.pixelSize: 8.5 * root.s
                            font.bold: true
                            horizontalAlignment: Text.AlignHCenter
                            elide: Text.ElideRight
                        }
                    }

                    PointerReveal { shell: root }
                    MouseArea {
                        anchors.fill: parent
                        onClicked: Bridge.powerAction(modelData.action)
                    }
                }
            }
        }
    }

    Loader {
        width: parent.width
        visible: active
        asynchronous: false
        active: Bridge.searchResults.length > 0
        sourceComponent: SearchResultsList {
            hostWindow: root
        }
    }

    // Control center layout editor
    Loader {
        width: parent.width
        visible: active
        asynchronous: false
        active: root.ccEditMode
        sourceComponent: Rectangle {
            height: editToolbarCol.implicitHeight + 14 * root.s
            radius: root.look.corner(11) * root.s
            color: Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.09)
            border.width: 1
            border.color: Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.38)

            Column {
                id: editToolbarCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.margins: 7 * root.s
                spacing: 6 * root.s

                // Row 1: Title + Reset + Done
                Item {
                    width: parent.width
                    height: 20 * root.s

                    Row {
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 5 * root.s
                        SysIcon {
                            hostWindow: root
                            kind: "edit"
                            iconColor: root.accentCol
                            width: 11 * root.s
                            height: 11 * root.s
                            anchors.verticalCenter: parent.verticalCenter
                        }
                        Text {
                            textFormat: Text.PlainText
                            text: Bridge.tr.edit_mode_title || "Düzenleme Modu"
                            color: root.editInk
                            font.pixelSize: 9.8 * root.s
                            font.bold: true
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }

                    Row {
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 4 * root.s

                        Rectangle {
                            width: rstEditTxt.implicitWidth + 11 * root.s
                            height: 19 * root.s
                            radius: root.look.corner(9.5) * root.s
                            color: Qt.rgba(1, 1, 1, 0.11)
                            Text {
                                textFormat: Text.PlainText
                                objectName: "reset-layout"
                                id: rstEditTxt
                                anchors.centerIn: parent
                                text: Bridge.tr.btn_reset_layout || "Sıfırla"
                                color: Bridge.textColor
                                font.pixelSize: 8.3 * root.s
                                font.bold: true
                            }
                            PointerReveal { shell: root }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: {
                                    var keepTab = root.activeTabId;
                                    Bridge.resetCcLayout();
                                    root.ccPage = root.tabIndexOf(keepTab);
                                }
                            }
                        }

                        Rectangle {
                            width: cancelEditTxt.implicitWidth + 11 * root.s
                            height: 19 * root.s
                            radius: root.look.corner(9.5) * root.s
                            color: Qt.rgba(239/255, 68/255, 68/255, 0.24)
                            Text {
                                textFormat: Text.PlainText
                                id: cancelEditTxt
                                anchors.centerIn: parent
                                text: Bridge.tr.btn_cancel_edit || "İptal"
                                color: "#ffaaaa"
                                font.pixelSize: 8.3 * root.s
                                font.bold: true
                            }
                            PointerReveal { shell: root }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: {
                                    var keepTab = root.activeTabId;
                                    Bridge.cancelCcEdit();
                                    root.ccEditMode = false;
                                    root.ccPage = root.tabIndexOf(keepTab);
                                }
                            }
                        }

                        Rectangle {
                            width: saveEditTxt.implicitWidth + 13 * root.s
                            height: 19 * root.s
                            radius: root.look.corner(9.5) * root.s
                            color: root.accentCol
                            Text {
                                textFormat: Text.PlainText
                                objectName: "save-layout"
                                id: saveEditTxt
                                anchors.centerIn: parent
                                text: Bridge.tr.btn_save_edit || "Kaydet"
                                color: root.look.inkOn(root.accentCol)
                                font.pixelSize: 8.6 * root.s
                                font.bold: true
                            }
                            PointerReveal { shell: root }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: {
                                    var keepTab = root.activeTabId;
                                    Bridge.saveCcEdit();
                                    root.ccEditMode = false;
                                    root.ccPage = root.tabIndexOf(keepTab);
                                }
                            }
                        }
                    }
                }

                // Row 2: Reorder Menus / Tabs
                Column {
                    width: parent.width
                    spacing: 3 * root.s

                    Text {
                        textFormat: Text.PlainText
                        text: Bridge.tr.lbl_menu_order || "Menü Sırası"
                        color: (Bridge.autoLight ? "#43546a" : "#94a3b8")
                        font.pixelSize: 8.2 * root.s
                        font.bold: true
                    }

                    Row {
                        width: parent.width
                        spacing: 4 * root.s
                        Repeater {
                            model: Bridge.ccTabOrder
                            Rectangle {
                                readonly property bool isCur: modelData === root.activeTabId
                                width: (parent.width - 16 * root.s) / 5
                                height: 22 * root.s
                                radius: root.look.corner(7) * root.s
                                color: isCur ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.26) : Qt.rgba(1, 1, 1, 0.08)
                                border.width: isCur ? 1 : 0
                                border.color: root.accentCol

                                Text {
                                    textFormat: Text.PlainText
                                    anchors.left: parent.left
                                    anchors.leftMargin: 3 * root.s
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: Bridge.rtl ? "›" : "‹"
                                    color: index > 0 ? Bridge.textColor : "#475569"
                                    font.pixelSize: 10 * root.s
                                    font.bold: true
                                    MouseArea {
                                        anchors.fill: parent
                                        anchors.margins: -3
                                        onClicked: {
                                            if (index > 0) {
                                                var keepTab = root.activeTabId;
                                                Bridge.moveCcTab(index, -1);
                                                root.ccPage = root.tabIndexOf(keepTab);
                                            }
                                        }
                                    }
                                }

                                Text {
                                    textFormat: Text.PlainText
                                    anchors.centerIn: parent
                                    width: parent.width - 20 * root.s
                                    horizontalAlignment: Text.AlignHCenter
                                    elide: Text.ElideRight
                                    text: root.tabShortLabel(modelData)
                                    color: Bridge.textColor
                                    font.pixelSize: 7.8 * root.s
                                    font.bold: true
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: {
                                            if (modelData === "controls" || modelData === "apps") {
                                                root.ccPage = index;
                                            }
                                        }
                                    }
                                }

                                Text {
                                    textFormat: Text.PlainText
                                    anchors.right: parent.right
                                    anchors.rightMargin: 3 * root.s
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: Bridge.rtl ? "‹" : "›"
                                    color: index < 4 ? Bridge.textColor : "#475569"
                                    font.pixelSize: 10 * root.s
                                    font.bold: true
                                    MouseArea {
                                        anchors.fill: parent
                                        anchors.margins: -3
                                        onClicked: {
                                            if (index < 4) {
                                                var keepTab = root.activeTabId;
                                                Bridge.moveCcTab(index, 1);
                                                root.ccPage = root.tabIndexOf(keepTab);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Row 3: Tile Size Selector for Current Page
                Row {
                    width: parent.width
                    height: 20 * root.s
                    spacing: 5 * root.s

                    Text {
                        textFormat: Text.PlainText
                        anchors.verticalCenter: parent.verticalCenter
                        text: (Bridge.tr.lbl_tile_size || "Buton Boyutu") + ":"
                        color: Bridge.textColor
                        font.pixelSize: 8.6 * root.s
                        font.bold: true
                    }

                    Repeater {
                        model: [
                            { k: "compact", lbl: Bridge.tr.size_compact || "Küçük" },
                            { k: "normal", lbl: Bridge.tr.size_normal || "Normal" },
                            { k: "large", lbl: Bridge.tr.size_large || "Geniş" }
                        ]
                        Rectangle {
                            readonly property string curStyle: root.activeTabId === "controls" ? Bridge.ccControlsTileStyle : Bridge.ccAppsTileStyle
                            readonly property bool sel: curStyle === modelData.k
                            width: szTxt.implicitWidth + 14 * root.s
                            height: 19 * root.s
                            radius: root.look.corner(9.5) * root.s
                            anchors.verticalCenter: parent.verticalCenter
                            color: sel ? root.accentCol : Qt.rgba(1, 1, 1, 0.10)

                            Text {
                                textFormat: Text.PlainText
                                id: szTxt
                                anchors.centerIn: parent
                                text: modelData.lbl
                                color: sel ? root.look.inkOn(root.accentCol) : Bridge.textColor
                                font.pixelSize: 8.4 * root.s
                                font.bold: true
                            }
                            PointerReveal { shell: root }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: Bridge.setCcTileStyle(root.activeTabId === "controls" ? "controls" : "apps", modelData.k)
                            }
                        }
                    }

                    Rectangle {
                        width: tileLblToggleTxt.implicitWidth + 12 * root.s
                        height: 19 * root.s
                        radius: root.look.corner(9.5) * root.s
                        anchors.verticalCenter: parent.verticalCenter
                        color: Bridge.showCcTileLabels ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.25) : Qt.rgba(1, 1, 1, 0.10)
                        Text {
                            textFormat: Text.PlainText
                            id: tileLblToggleTxt
                            anchors.centerIn: parent
                            text: Bridge.tr.btn_sc_labels || "İsimler"
                            color: Bridge.showCcTileLabels ? root.editInk : (Bridge.autoLight ? "#43546a" : "#cbd5e1")
                            font.pixelSize: 8.2 * root.s
                            font.bold: true
                        }
                        PointerReveal { shell: root }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: Bridge.toggleCcTileLabels()
                        }
                    }
                }

                // Row 4 (Apps Page Only): Shortcut Size & Label Toggle
                Row {
                    width: parent.width
                    height: 20 * root.s
                    spacing: 5 * root.s
                    visible: root.activeTabId === "apps"

                    Text {
                        textFormat: Text.PlainText
                        anchors.verticalCenter: parent.verticalCenter
                        text: (Bridge.tr.lbl_sc_size || "Kısayol Boyutu") + ":"
                        color: Bridge.textColor
                        font.pixelSize: 8.6 * root.s
                        font.bold: true
                    }

                    Repeater {
                        model: [
                            { k: "compact", lbl: Bridge.tr.size_compact || "Küçük" },
                            { k: "normal", lbl: Bridge.tr.size_normal || "Normal" },
                            { k: "large", lbl: Bridge.tr.size_large || "Geniş" }
                        ]
                        Rectangle {
                            readonly property bool sel: Bridge.ccShortcutSize === modelData.k
                            width: scSzTxt.implicitWidth + 12 * root.s
                            height: 19 * root.s
                            radius: root.look.corner(9.5) * root.s
                            anchors.verticalCenter: parent.verticalCenter
                            color: sel ? root.accentCol : Qt.rgba(1, 1, 1, 0.10)

                            Text {
                                textFormat: Text.PlainText
                                id: scSzTxt
                                anchors.centerIn: parent
                                text: modelData.lbl
                                color: sel ? root.look.inkOn(root.accentCol) : Bridge.textColor
                                font.pixelSize: 8.4 * root.s
                                font.bold: true
                            }
                            PointerReveal { shell: root }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: Bridge.setCcShortcutSize(modelData.k)
                            }
                        }
                    }

                    Rectangle {
                        width: scLblToggleTxt.implicitWidth + 12 * root.s
                        height: 19 * root.s
                        radius: root.look.corner(9.5) * root.s
                        anchors.verticalCenter: parent.verticalCenter
                        color: Bridge.showShortcutLabels ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.28) : Qt.rgba(1, 1, 1, 0.10)
                        border.width: Bridge.showShortcutLabels ? 1 : 0
                        border.color: root.accentCol

                        Text {
                            textFormat: Text.PlainText
                            id: scLblToggleTxt
                            anchors.centerIn: parent
                            text: Bridge.tr.sc_labels_short || "İsimler"
                            color: Bridge.showShortcutLabels ? root.accentCol : Bridge.textColor
                            font.pixelSize: 8.4 * root.s
                            font.bold: true
                        }
                        PointerReveal { shell: root }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: Bridge.toggleShortcutLabels()
                        }
                    }
                }
            }
        }
    }

    Flickable {
        id: ccPagesBox
        objectName: "controlPages"
        width: parent.width
        contentWidth: width
        readonly property bool tiles: root.activeTabId === "controls" || root.activeTabId === "apps"
        readonly property real available: Math.min(root.height, Screen.height - Bridge.screenTopInset)
            - root.islandPill.y - y - ccFooterBar.height - 36 * root.s
        height: Math.min(contentHeight, Math.max(36 * root.s, available))
        interactive: contentHeight > height
        flickableDirection: Flickable.VerticalFlick
        boundsBehavior: Flickable.StopAtBounds
        onInteractiveChanged: if (!interactive) contentY = 0
        Connections {
            target: root
            function onActiveTabIdChanged() { ccPagesBox.contentY = 0 }
        }
        Rectangle {
            visible: ccPagesBox.interactive
            z: 5
            width: 3 * root.s
            height: ccPagesBox.height * ccPagesBox.visibleArea.heightRatio
            x: Bridge.rtl ? 0 : ccPagesBox.width - width
            y: ccPagesBox.contentY + ccPagesBox.height * ccPagesBox.visibleArea.yPosition
            color: root.accentCol
            opacity: 0.8
            radius: root.look.win10 ? 0 : width / 2
        }
        contentHeight: root.activeTabId === "calendar" ? ccCalPage.implicitHeight
              : (root.activeTabId === "tasks" ? ccPage0.implicitHeight
              : (root.activeTabId === "controls" ? ccPage1.implicitHeight
              : (root.activeTabId === "apps" ? ccPage2.implicitHeight : ccPage3.implicitHeight)))
        clip: true

        // CALENDAR & PLANNER PAGE
        PanelLoader {
            id: ccCalPage
            width: parent.width
            x: (root.idxCalendar - root.ccPage) * (width + 24 * root.s)
            opacity: root.ccPage === root.idxCalendar ? 1.0 : 0.0
            visible: opacity > 0.01
            enabled: root.ccPage === root.idxCalendar
            Behavior on x { enabled: root.animateTabSwitch && !Bridge.reduceMotion; NumberAnimation { duration: Math.max(110, Bridge.animDuration); easing.type: Easing.OutCubic } }
            Behavior on opacity { enabled: root.animateTabSwitch && !Bridge.reduceMotion; NumberAnimation { duration: Math.max(90, Math.round(Bridge.animDuration * 0.8)); easing.type: Easing.OutCubic } }
            asynchronous: false
            active: root.ccPage === root.idxCalendar || opacity > 0.01
            focus: true
            hostWindow: root
            panel: "CalendarPage.qml"
        }

        // WINDOWS-STYLE TASK MANAGER (CPU, RAM, DISK, NETWORK + RIGHT-CLICK ACTIONS)
        PanelLoader {
            id: ccPage0
            width: parent.width
            x: (root.idxTasks - root.ccPage) * (width + 24 * root.s)
            opacity: root.ccPage === root.idxTasks ? 1.0 : 0.0
            visible: opacity > 0.01
            enabled: root.ccPage === root.idxTasks
            Behavior on x { enabled: root.animateTabSwitch && !Bridge.reduceMotion; NumberAnimation { duration: Math.max(110, Bridge.animDuration); easing.type: Easing.OutCubic } }
            Behavior on opacity { enabled: root.animateTabSwitch && !Bridge.reduceMotion; NumberAnimation { duration: Math.max(90, Math.round(Bridge.animDuration * 0.8)); easing.type: Easing.OutCubic } }
            asynchronous: false
            active: root.ccPage === root.idxTasks || opacity > 0.01
            focus: true
            hostWindow: root
            panel: "TasksPage.qml"
        }

        // MAIN CONTROLS + SLIDERS + INTEGRATED MEDIA PLAYER (CUSTOMIZABLE ORDER & SIZES!)
        PanelLoader {
            id: ccPage1
            width: parent.width
            x: (root.idxControls - root.ccPage) * (width + 24 * root.s)
            opacity: root.ccPage === root.idxControls ? 1.0 : 0.0
            visible: opacity > 0.01
            enabled: root.ccPage === root.idxControls
            Behavior on x { enabled: root.animateTabSwitch && !Bridge.reduceMotion; NumberAnimation { duration: Math.max(110, Bridge.animDuration); easing.type: Easing.OutCubic } }
            Behavior on opacity { enabled: root.animateTabSwitch && !Bridge.reduceMotion; NumberAnimation { duration: Math.max(90, Math.round(Bridge.animDuration * 0.8)); easing.type: Easing.OutCubic } }
            asynchronous: false
            active: root.ccPage === root.idxControls || opacity > 0.01
            focus: true
            hostWindow: root
            panel: "ControlsPage.qml"
        }

        // EXTRA TOGGLES + APP SHORTCUTS PAGE (CUSTOMIZABLE ORDER & SIZES!)
        PanelLoader {
            id: ccPage2
            width: parent.width
            x: (root.idxApps - root.ccPage) * (width + 24 * root.s)
            opacity: root.ccPage === root.idxApps ? 1.0 : 0.0
            visible: opacity > 0.01
            enabled: root.ccPage === root.idxApps
            Behavior on x { enabled: root.animateTabSwitch && !Bridge.reduceMotion; NumberAnimation { duration: Math.max(110, Bridge.animDuration); easing.type: Easing.OutCubic } }
            Behavior on opacity { enabled: root.animateTabSwitch && !Bridge.reduceMotion; NumberAnimation { duration: Math.max(90, Math.round(Bridge.animDuration * 0.8)); easing.type: Easing.OutCubic } }
            asynchronous: false
            active: root.ccPage === root.idxApps || opacity > 0.01
            focus: true
            hostWindow: root
            panel: "AppsPage.qml"
        }

        // NOTIFICATIONS PANEL PAGE
        PanelLoader {
            id: ccPage3
            width: parent.width
            x: (root.idxNotifications - root.ccPage) * (width + 24 * root.s)
            opacity: root.ccPage === root.idxNotifications ? 1.0 : 0.0
            visible: opacity > 0.01
            enabled: root.ccPage === root.idxNotifications
            Behavior on x {
                enabled: root.animateTabSwitch && !Bridge.reduceMotion
                NumberAnimation { duration: Math.max(110, Bridge.animDuration); easing.type: Easing.OutCubic }
            }
            Behavior on opacity {
                enabled: root.animateTabSwitch && !Bridge.reduceMotion
                NumberAnimation { duration: Math.max(90, Math.round(Bridge.animDuration * 0.8)); easing.type: Easing.OutCubic }
            }
            asynchronous: false
            active: root.ccPage === root.idxNotifications || opacity > 0.01
            focus: true
            hostWindow: root
            panel: "NotificationsPage.qml"
        }
    }

    // System stats and page navigation share the footer wheel handler.
    Item {
        id: ccFooterBar
        width: parent.width
        objectName: "panel-footer"
        height: root.look.footerHeight(root.iconNav, Bridge.hasSystemStats) * root.s
        readonly property var pinnedTools: Bridge.desktopTools.pinned || []
        readonly property int navBtnCount: (Bridge.ccTabOrder || []).length + pinnedTools.length + (root.hasWidgets ? 1 : 0)
        readonly property real navBtnW: Math.min(46 * root.s, Math.floor((width - 8 * root.s) / Math.max(1, navBtnCount)))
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
            visible: root.look.win11
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            anchors.bottomMargin: -11 * root.s
            height: 48 * root.s
            width: parent.width + 22 * root.s
            radius: root.look.panelRadius * root.s
            color: root.look.footer
            Rectangle {
                width: parent.width
                height: parent.radius
                color: parent.color
                Rectangle { width: parent.width; height: root.s; color: Qt.rgba(1,1,1,0.12) }
            }
        }

        Item {
            x: -12 * root.s
            y: -8 * root.s
            width: parent.width + 24 * root.s
            height: parent.height + 20 * root.s

            WheelHandler {
                target: null
                acceptedDevices: PointerDevice.AllDevices
                orientation: Qt.Vertical | Qt.Horizontal
                onWheel: function(event) {
                    root.switchPageByWheel(event);
                    event.accepted = true;
                }
            }
        }

        Component {
            id: widgetNavigation
            Rectangle {
                id: widgetButton
                objectName: "widget-navigation"
                width: (root.iconNav ? ccFooterBar.navBtnW : 24 * root.s)
                height: (root.iconNav ? 30 : 20) * root.s
                radius: Math.min(height / 2, root.look.corner(15) * root.s)
                color: root.iconNav
                    ? (widgetMouse.containsMouse ? Qt.rgba(1, 1, 1, root.look.light ? 0.20 : 0.10) : "transparent")
                    : (root.look.glass ? (widgetMouse.containsMouse ? root.look.glassHover : root.look.glassFill)
                                       : (widgetMouse.containsMouse ? Qt.lighter(root.look.tile, 1.18) : root.look.tile))
                border.width: activeFocus ? root.s : 0
                border.color: root.accentCol
                enabled: !root.ccEditMode
                opacity: enabled ? 1 : 0.5
                activeFocusOnTab: true
                Accessible.role: Accessible.Button
                Accessible.name: Bridge.tr.widgets
                function openWidgets() {
                    if (enabled && root.hasWidgets) Bridge.openSubMenu("widgets")
                }
                Accessible.onPressAction: openWidgets()
                Keys.onSpacePressed: openWidgets()
                Keys.onReturnPressed: openWidgets()
                SysIcon {
                    hostWindow: root
                    anchors.centerIn: parent
                    width: (root.iconNav ? 18 : 15) * root.s
                    height: width
                    kind: "widgets"
                    iconColor: Bridge.textColor
                    opacity: widgetMouse.containsMouse ? 1.0 : 0.78
                }
                PointerReveal { shell: root; visible: !root.iconNav }
                MouseArea {
                    id: widgetMouse
                    anchors.fill: parent
                    containmentMask: QtObject {
                        function contains(p: point): bool { return root.look.insideSurface(widgetButton, p) }
                    }
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: widgetButton.openWidgets()
                }
            }
        }

        Row {
            id: ccStatsRow
            anchors.left: root.iconNav && !root.look.win11 ? undefined : parent.left
            anchors.horizontalCenter: root.iconNav && !root.look.win11 ? parent.horizontalCenter : undefined
            anchors.verticalCenter: parent.verticalCenter
            anchors.verticalCenterOffset: (root.look.win11 ? (root.iconNav ? 22 : 6) : root.iconNav ? -18 : 0) * root.s
            spacing: 4 * root.s
            visible: Bridge.hasSystemStats

            SysIcon {
                hostWindow: root
                kind: Bridge.batCharging ? "charging" : "battery"
                iconColor: Bridge.batCharging ? "#4ade80" : root.look.win11 ? Bridge.textColor : (Bridge.autoLight ? "#43546a" : "#94a3b8")
                width: (root.look.win11 ? 16 : 11) * root.s
                height: width
                anchors.verticalCenter: parent.verticalCenter
                visible: Bridge.showBattery
            }

            Text {
                textFormat: Text.PlainText
                anchors.verticalCenter: parent.verticalCenter
                width: root.iconNav ? implicitWidth : Math.min(implicitWidth, Math.max(0,
                    ccFooterBar.width - pageDots.width - pageDots.anchors.rightMargin - (Bridge.showBattery ? 26 : 8) * root.s))
                fontSizeMode: Text.HorizontalFit
                minimumPixelSize: 8 * root.s
                elide: Text.ElideRight
                text: !root.iconNav && root.look.win11 && root.hasWidgets
                    ? Bridge.compactStatusText.replace(/  ·  /g, " · ") : Bridge.compactStatusText
                color: root.look.win11 ? Bridge.textColor : (Bridge.autoLight ? "#43546a" : "#94a3b8")
                font.pixelSize: (root.look.win11 ? 10 : 8.5) * root.s
                font.bold: !root.look.win11
            }
        }

        Loader {
            active: root.look.win11
            visible: active
            anchors.bottom: parent.bottom
            anchors.bottomMargin: -2 * root.s
            anchors.right: parent.right
            sourceComponent: actionGroup
        }
        Rectangle {
            id: navDock
            visible: root.iconNav
            anchors.bottom: parent.bottom
            anchors.bottomMargin: root.look.win11 ? 37 * root.s : 0
            anchors.horizontalCenter: parent.horizontalCenter
            width: navDockRow.implicitWidth + 6 * root.s
            height: 36 * root.s
            radius: root.look.win10 ? 0 : height / 2
            color: root.look.glass ? root.look.glassFill : root.look.tile
            border.width: root.s
            border.color: root.look.glass ? root.look.glassRim : root.look.hairline

            // Dock glass specular wash
            Rectangle {
                anchors.fill: parent
                visible: root.look.glass
                radius: parent.radius
                gradient: Gradient {
                    GradientStop { position: 0.0; color: root.look.glassTopSheen }
                    GradientStop { position: 0.40; color: root.look.glassMidSheen }
                    GradientStop { position: 0.72; color: "transparent" }
                    GradientStop { position: 1.0; color: root.look.glassBottomSheen }
                }
            }

            // Sliding active pill: iOS 26 optical refractive glass lens when Liquid Glass is ON,
            // clean accent highlight when Liquid Glass is OFF.
            Item {
                id: activeLens
                readonly property int tabCount: (Bridge.ccTabOrder || []).length
                visible: root.ccPage >= 0 && root.ccPage < tabCount
                x: Bridge.rtl
                    ? (navDock.width - 3 * root.s - (Math.max(0, root.ccPage) + 1) * ccFooterBar.navBtnW)
                    : (3 * root.s + Math.max(0, root.ccPage) * ccFooterBar.navBtnW)
                y: 2 * root.s
                width: ccFooterBar.navBtnW
                height: navDock.height - 4 * root.s
                z: 2
                Behavior on x {
                    enabled: !Bridge.reduceMotion
                    NumberAnimation { duration: 240; easing.type: Easing.OutBack; easing.overshoot: 0.42 }
                }

                // Soft outer refractive halo (Liquid Glass only)
                Rectangle {
                    anchors.fill: parent
                    anchors.margins: -1.5 * root.s
                    visible: root.look.glass
                    radius: root.look.win10 ? 0 : height / 2
                    color: Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, root.look.light ? 0.14 : 0.18)
                }

                // Primary lens body + chromatic refractive outer rim
                Rectangle {
                    anchors.fill: parent
                    radius: root.look.win10 ? 0 : height / 2
                    color: root.look.glass
                        ? Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, root.look.light ? 0.26 : 0.24)
                        : Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, 0.14)
                    border.width: root.look.glass ? 1.5 * root.s : 0
                    border.color: root.look.mixColor("#ffffff", root.accentCol, 0.58, 0.92)

                    // Inner crystal bevel ring (iOS 26 thick glass droplet look)
                    Rectangle {
                        anchors.fill: parent
                        anchors.margins: 2 * root.s
                        visible: root.look.glass
                        radius: root.look.win10 ? 0 : Math.max(0, height / 2)
                        border.width: root.s
                        border.color: Qt.rgba(1, 1, 1, root.look.light ? 0.62 : 0.36)
                        gradient: Gradient {
                            GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, root.look.light ? 0.58 : 0.34) }
                            GradientStop { position: 0.38; color: Qt.rgba(1, 1, 1, 0.05) }
                            GradientStop { position: 0.66; color: "transparent" }
                            GradientStop { position: 1.0; color: Qt.rgba(root.accentCol.r, root.accentCol.g, root.accentCol.b, root.look.light ? 0.30 : 0.36) }
                        }
                    }

                    // Top specular caustic arc
                    Rectangle {
                        visible: root.look.glass
                        anchors.top: parent.top
                        anchors.topMargin: 1.5 * root.s
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: Math.max(0, parent.width - 8 * root.s)
                        height: parent.height * 0.34
                        radius: root.look.win10 ? 0 : height / 2
                        gradient: Gradient {
                            GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, root.look.light ? 0.65 : 0.42) }
                            GradientStop { position: 1.0; color: "transparent" }
                        }
                    }
                }
            }

            Row {
                id: navDockRow
                anchors.centerIn: parent
                spacing: 0
                z: 4
                Repeater {
                    model: root.iconNav ? Bridge.ccTabOrder : []
                    Rectangle {
                        id: navButton
                        required property string modelData
                        required property int index
                        readonly property bool selected: root.ccPage === index
                        width: ccFooterBar.navBtnW
                        height: 30 * root.s
                        radius: root.look.win10 ? 0 : height / 2
                        color: !selected && navMouse.containsMouse
                            ? Qt.rgba(1, 1, 1, root.look.light ? 0.20 : 0.10)
                            : "transparent"
                        border.width: activeFocus ? 1 : 0
                        border.color: root.accentCol
                        activeFocusOnTab: true
                        Accessible.role: Accessible.PageTab
                        Accessible.name: root.tabShortLabel(modelData)
                        Accessible.selected: selected
                        Accessible.onPressAction: root.ccPage = index
                        Keys.onSpacePressed: root.ccPage = index
                        Keys.onReturnPressed: root.ccPage = index
                        Rectangle {
                            visible: navButton.selected && root.look.win11 && !root.look.glass
                            height: 2.5 * root.s
                            width: 14 * root.s
                            radius: height / 2
                            anchors.horizontalCenter: parent.horizontalCenter
                            anchors.bottom: parent.bottom
                            anchors.bottomMargin: 1 * root.s
                            color: root.accentCol
                        }
                        SysIcon {
                            hostWindow: root
                            anchors.centerIn: parent
                            width: 18 * root.s
                            height: width
                            scale: navButton.selected ? 1.08 : 1.0
                            Behavior on scale { enabled: !Bridge.reduceMotion; NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
                            kind: navButton.modelData === "notifications" ? "bell" : navButton.modelData
                            iconColor: navButton.selected ? root.accentCol : Bridge.textColor
                            opacity: navButton.selected ? 1.0 : (navMouse.containsMouse ? 0.96 : 0.76)
                        }
                        MouseArea {
                            id: navMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.ccPage = navButton.index
                        }
                    }
                }
                Repeater {
                    model: root.iconNav ? ccFooterBar.pinnedTools : []
                    Rectangle {
                        id: pinnedNavBtn
                        required property string modelData
                        objectName: "footerPin_" + modelData
                        width: ccFooterBar.navBtnW
                        height: 30 * root.s
                        radius: root.look.win10 ? 0 : height / 2
                        color: pinnedNavMa.containsMouse
                            ? Qt.rgba(1, 1, 1, root.look.light ? 0.20 : 0.10)
                            : "transparent"
                        border.width: activeFocus ? 1 : 0
                        border.color: root.accentCol
                        activeFocusOnTab: true
                        Accessible.role: Accessible.Button
                        Accessible.name: ccFooterBar.toolTitle(modelData)
                        Accessible.onPressAction: Bridge.openSubMenu(modelData)
                        Keys.onSpacePressed: Bridge.openSubMenu(modelData)
                        Keys.onReturnPressed: Bridge.openSubMenu(modelData)
                        SysIcon {
                            hostWindow: root
                            anchors.centerIn: parent
                            width: 18 * root.s
                            height: width
                            kind: ccFooterBar.toolIcon(pinnedNavBtn.modelData)
                            iconColor: Bridge.textColor
                            opacity: pinnedNavMa.containsMouse ? 1.0 : 0.78
                        }
                        MouseArea {
                            id: pinnedNavMa
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Bridge.openSubMenu(pinnedNavBtn.modelData)
                        }
                    }
                }
                Loader {
                    active: root.iconNav && root.hasWidgets
                    visible: active
                    sourceComponent: widgetNavigation
                }
            }
        }

        Row {
            id: pageDots
            visible: !root.iconNav
            anchors.verticalCenter: parent.verticalCenter
            anchors.right: Bridge.hasSystemStats ? parent.right : undefined
            anchors.rightMargin: root.look.pagerMargin * root.s
            anchors.verticalCenterOffset: root.look.win11 ? 6*root.s : 0
            anchors.horizontalCenter: Bridge.hasSystemStats ? undefined : parent.horizontalCenter
            spacing: 7 * root.s

            PageDots {
                look: root.look
                unit: root.s
                ink: Bridge.textColor
                accent: root.accentCol
                tabs: Bridge.ccTabOrder
                rtl: Bridge.rtl
                current: root.ccPage
                animate: !Bridge.reduceMotion
                titleFor: root.tabShortLabel
                onSelected: page => root.ccPage = page
            }
            Repeater {
                model: !root.iconNav ? ccFooterBar.pinnedTools : []
                Rectangle {
                    id: dotPinBtn
                    required property string modelData
                    width: 22 * root.s
                    height: 20 * root.s
                    radius: Math.min(height / 2, root.look.corner(10) * root.s)
                    color: root.look.glass ? (dotPinMa.containsMouse ? root.look.glassHover : root.look.glassFill)
                        : (dotPinMa.containsMouse ? Qt.lighter(root.look.tile, 1.18) : root.look.tile)
                    SysIcon {
                        hostWindow: root
                        anchors.centerIn: parent
                        width: 13 * root.s
                        height: width
                        kind: ccFooterBar.toolIcon(dotPinBtn.modelData)
                        iconColor: Bridge.textColor
                    }
                    PointerReveal { shell: root }
                    MouseArea {
                        id: dotPinMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Bridge.openSubMenu(dotPinBtn.modelData)
                    }
                }
            }
            Loader {
                active: !root.iconNav && root.hasWidgets
                visible: active
                sourceComponent: widgetNavigation
            }
        }
    }
}
