import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

Window {
    id: win
    width: 760
    height: 740
    minimumWidth: 480
    minimumHeight: 560
    visible: true
    color: "#111318"
    title: Settings.tr.win_title || "DynaIS — Özelleştirme Merkezi"

    property int activeTab: 0
    property int selectedScRow: -1
    property string scNameDraft: ""
    property string scIconDraft: "application-x-executable"
    property string scCmdDraft: ""

    function t(k, fallback) {
        return (Settings.tr && Settings.tr[k]) ? Settings.tr[k] : fallback;
    }

    // --- Reusable Material 3 Components ---
    component M3Card: Rectangle {
        property string cardTitle: ""
        property string cardSub: ""
        default property alias content: innerCol.data

        Layout.fillWidth: true
        implicitHeight: outerCol.implicitHeight + 28
        radius: 18
        color: "#1D2026"
        border.width: 1
        border.color: "#2E313A"

        ColumnLayout {
            id: outerCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 16
            spacing: 10

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2
                visible: cardTitle !== ""
                Text {
                    Layout.fillWidth: true
                    text: cardTitle
                    color: "#A8C7FA"
                    font.pixelSize: 15
                    font.bold: true
                    wrapMode: Text.WordWrap
                }
                Text {
                    Layout.fillWidth: true
                    text: cardSub
                    color: "#8E9099"
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                    visible: cardSub !== ""
                }
            }

            ColumnLayout {
                id: innerCol
                Layout.fillWidth: true
                spacing: 9
            }
        }
    }

    component M3Switch: Item {
        id: swRoot
        property bool checked: false
        signal toggled(bool state)
        implicitWidth: 52
        implicitHeight: 28

        property real animPos: checked ? 1.0 : 0.0
        Behavior on animPos { NumberAnimation { duration: 170; easing.type: Easing.OutCubic } }

        Rectangle {
            anchors.fill: parent
            anchors.margins: 1.5
            radius: (height) / 2
            color: swRoot.animPos > 0.5 ? "#A8C7FA" : "#282A31"
            border.width: 2
            border.color: swRoot.animPos > 0.5 ? "#A8C7FA" : "#8E9099"
            Behavior on color { ColorAnimation { duration: 150 } }
        }

        Rectangle {
            readonly property real d: 16 + 4 * swRoot.animPos
            width: d
            height: d
            radius: d / 2
            x: 6 + (swRoot.width - 12 - d) * swRoot.animPos
            y: (swRoot.height - d) / 2
            color: swRoot.animPos > 0.5 ? "#062E6F" : "#9AA0AC"

            Rectangle {
                anchors.centerIn: parent
                width: parent.width * 0.44
                height: width
                radius: width / 2
                color: swRoot.animPos > 0.5 ? "#D3E3FD" : "#282A31"
            }
        }

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: swRoot.toggled(!swRoot.checked)
        }
    }

    component M3ToggleRow: Rectangle {
        property string label: ""
        property bool checked: false
        signal toggled(bool state)

        Layout.fillWidth: true
        implicitHeight: Math.max(44, rowLayout.implicitHeight + 16)
        radius: 22
        color: "#14171D"
        border.width: 1
        border.color: "#262A33"

        RowLayout {
            id: rowLayout
            anchors.fill: parent
            anchors.leftMargin: 16
            anchors.rightMargin: 10
            spacing: 12

            Text {
                Layout.fillWidth: true
                text: label
                color: "#E2E2E9"
                font.pixelSize: 13
                wrapMode: Text.WordWrap
            }
            M3Switch {
                checked: parent.parent.checked
                onToggled: function(st) { parent.parent.toggled(st); }
            }
        }
    }

    component M3HotkeyRow: Rectangle {
        id: hkRow
        property string label: ""
        property string shortcutText: ""
        property bool recording: false
        signal shortcutPicked(string sc)

        Layout.fillWidth: true
        implicitHeight: 46
        radius: 14
        color: "#14171D"
        border.width: 1
        border.color: hkRow.recording ? "#89B4FA" : "#262A33"

        function keyToName(key) {
            if (key >= Qt.Key_F1 && key <= Qt.Key_F12) return "F" + (key - Qt.Key_F1 + 1);
            if (key >= Qt.Key_A && key <= Qt.Key_Z) return String.fromCharCode(65 + (key - Qt.Key_A));
            if (key >= Qt.Key_0 && key <= Qt.Key_9) return String.fromCharCode(48 + (key - Qt.Key_0));
            if (key === Qt.Key_Space) return "Space";
            if (key === Qt.Key_Tab) return "Tab";
            if (key === Qt.Key_Return || key === Qt.Key_Enter) return "Return";
            if (key === Qt.Key_Backspace) return "Backspace";
            if (key === Qt.Key_Delete) return "Del";
            if (key === Qt.Key_Insert) return "Ins";
            if (key === Qt.Key_Home) return "Home";
            if (key === Qt.Key_End) return "End";
            if (key === Qt.Key_PageUp) return "PgUp";
            if (key === Qt.Key_PageDown) return "PgDown";
            if (key === Qt.Key_Up) return "Up";
            if (key === Qt.Key_Down) return "Down";
            if (key === Qt.Key_Left) return "Left";
            if (key === Qt.Key_Right) return "Right";
            if (key === Qt.Key_QuoteLeft) return "`";
            if (key === Qt.Key_Minus) return "-";
            if (key === Qt.Key_Equal) return "=";
            if (key === Qt.Key_BracketLeft) return "[";
            if (key === Qt.Key_BracketRight) return "]";
            if (key === Qt.Key_Semicolon) return ";";
            if (key === Qt.Key_Comma) return ",";
            if (key === Qt.Key_Period) return ".";
            if (key === Qt.Key_Slash) return "/";
            return "";
        }

        focus: hkRow.recording
        Keys.onPressed: function(event) {
            if (!hkRow.recording) return;
            event.accepted = true;
            if (event.key === Qt.Key_Escape) {
                hkRow.recording = false;
                return;
            }
            if (event.key === Qt.Key_Control || event.key === Qt.Key_Shift || event.key === Qt.Key_Alt || event.key === Qt.Key_Meta || event.key === Qt.Key_Super_L || event.key === Qt.Key_Super_R) {
                return;
            }
            var kn = hkRow.keyToName(event.key);
            if (kn === "") return;
            var parts = [];
            if (event.modifiers & Qt.ControlModifier) parts.push("Ctrl");
            if (event.modifiers & Qt.AltModifier) parts.push("Alt");
            if (event.modifiers & Qt.ShiftModifier) parts.push("Shift");
            if (event.modifiers & Qt.MetaModifier) parts.push("Meta");
            parts.push(kn);
            hkRow.recording = false;
            hkRow.shortcutPicked(parts.join("+"));
        }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 14
            anchors.rightMargin: 10
            spacing: 8

            Text {
                Layout.fillWidth: true
                text: hkRow.label
                color: "#E2E2E9"
                font.pixelSize: 13
                font.bold: true
                elide: Text.ElideRight
            }

            Rectangle {
                implicitWidth: Math.max(120, hkBtnTxt.implicitWidth + 24)
                implicitHeight: 30
                radius: 10
                color: hkRow.recording ? "#1F3760" : (hkRow.shortcutText !== "" ? "#212633" : "#1B1E26")
                border.width: 1
                border.color: hkRow.recording ? "#89B4FA" : "#353B48"

                Text {
                    id: hkBtnTxt
                    anchors.centerIn: parent
                    text: hkRow.recording
                        ? win.t("hk_press", "Tuşa basın... (Esc: İptal)")
                        : (hkRow.shortcutText !== "" ? hkRow.shortcutText : win.t("hk_assign", "Tuş Ata"))
                    color: hkRow.recording ? "#D3E3FD" : (hkRow.shortcutText !== "" ? "#89B4FA" : "#9AA0B0")
                    font.pixelSize: 12
                    font.bold: true
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        hkRow.recording = !hkRow.recording;
                        if (hkRow.recording) hkRow.forceActiveFocus();
                    }
                }
            }

            Rectangle {
                visible: hkRow.shortcutText !== "" && !hkRow.recording
                implicitWidth: 28
                implicitHeight: 28
                radius: 9
                color: hkClrMa.containsMouse ? "#4A2229" : "#222630"
                Text {
                    anchors.centerIn: parent
                    text: "×"
                    color: "#F38BA8"
                    font.pixelSize: 15
                    font.bold: true
                }
                MouseArea {
                    id: hkClrMa
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: hkRow.shortcutPicked("")
                }
            }
        }
    }

    component M3SliderRow: Rectangle {
        id: sldBox
        property string label: ""
        property int fromVal: 0
        property int toVal: 100
        property int curVal: 50
        property string suffix: ""
        property string prefix: ""
        signal movedTo(int val)

        Layout.fillWidth: true
        implicitHeight: 68
        radius: 22
        color: "#14171D"
        border.width: 1
        border.color: "#262A33"

        ColumnLayout {
            anchors.fill: parent
            anchors.leftMargin: 16
            anchors.rightMargin: 16
            anchors.topMargin: 8
            anchors.bottomMargin: 8
            spacing: 4

            RowLayout {
                Layout.fillWidth: true
                Text {
                    Layout.fillWidth: true
                    text: sldBox.label
                    color: "#E2E2E9"
                    font.pixelSize: 13
                    font.bold: true
                    elide: Text.ElideRight
                }
                Rectangle {
                    radius: 9
                    color: "#1F3760"
                    implicitWidth: valTxt.implicitWidth + 18
                    implicitHeight: 22
                    Text {
                        id: valTxt
                        anchors.centerIn: parent
                        text: sldBox.prefix + Math.round(sldCtrl.value) + sldBox.suffix
                        color: "#D3E3FD"
                        font.pixelSize: 12
                        font.bold: true
                    }
                }
            }

            Slider {
                id: sldCtrl
                Layout.fillWidth: true
                from: sldBox.fromVal
                to: sldBox.toVal
                stepSize: 1
                value: sldBox.curVal
                onMoved: sldBox.movedTo(Math.round(value))

                background: Rectangle {
                    x: sldCtrl.leftPadding
                    y: sldCtrl.topPadding + sldCtrl.availableHeight / 2 - height / 2
                    implicitWidth: 200
                    implicitHeight: 6
                    width: sldCtrl.availableWidth
                    height: implicitHeight
                    radius: 3
                    color: "#33353C"

                    Rectangle {
                        width: sldCtrl.visualPosition * parent.width
                        height: parent.height
                        color: "#A8C7FA"
                        radius: 3
                    }
                }
                handle: Rectangle {
                    x: sldCtrl.leftPadding + sldCtrl.visualPosition * (sldCtrl.availableWidth - width)
                    y: sldCtrl.topPadding + sldCtrl.availableHeight / 2 - height / 2
                    implicitWidth: 18
                    implicitHeight: 18
                    radius: 9
                    color: sldCtrl.pressed ? "#FFFFFF" : "#D3E3FD"
                    border.color: "#062E6F"
                    border.width: 2
                }
            }
        }
    }

    component M3SpinRow: Rectangle {
        id: spBox
        property string label: ""
        property int fromVal: 0
        property int toVal: 10000
        property int stepVal: 1
        property int curVal: 10
        property string suffix: ""
        signal changedTo(int val)

        Layout.fillWidth: true
        implicitHeight: 46
        radius: 22
        color: "#14171D"
        border.width: 1
        border.color: "#262A33"

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 16
            anchors.rightMargin: 10
            spacing: 8

            Text {
                Layout.fillWidth: true
                text: spBox.label
                color: "#E2E2E9"
                font.pixelSize: 13
                elide: Text.ElideRight
            }

            Rectangle {
                width: 28; height: 28; radius: 14
                color: minusMa.containsMouse ? "#33353C" : "#282A31"
                border.width: 1; border.color: "#44474F"
                Text { anchors.centerIn: parent; text: "−"; color: "#E2E2E9"; font.pixelSize: 15; font.bold: true }
                MouseArea {
                    id: minusMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                    onClicked: spBox.changedTo(Math.max(spBox.fromVal, spBox.curVal - spBox.stepVal))
                }
            }

            Rectangle {
                radius: 10
                color: "#1F3760"
                implicitWidth: Math.max(72, spValTxt.implicitWidth + 18)
                implicitHeight: 28
                Text {
                    id: spValTxt
                    anchors.centerIn: parent
                    text: spBox.curVal + spBox.suffix
                    color: "#D3E3FD"
                    font.pixelSize: 13
                    font.bold: true
                }
            }

            Rectangle {
                width: 28; height: 28; radius: 14
                color: plusMa.containsMouse ? "#33353C" : "#282A31"
                border.width: 1; border.color: "#44474F"
                Text { anchors.centerIn: parent; text: "+"; color: "#E2E2E9"; font.pixelSize: 15; font.bold: true }
                MouseArea {
                    id: plusMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                    onClicked: spBox.changedTo(Math.min(spBox.toVal, spBox.curVal + spBox.stepVal))
                }
            }
        }
    }

    component M3Btn: Rectangle {
        id: btnRect
        property string text: ""
        property string kind: "tonal" // "filled", "tonal", "error", "outline"
        property bool enabledBtn: true
        signal clicked()

        implicitHeight: 34
        implicitWidth: btnLbl.implicitWidth + 28
        radius: 14
        opacity: enabledBtn ? 1.0 : 0.45
        color: {
            if (kind === "filled") return btnMa.containsMouse && enabledBtn ? "#D3E3FD" : "#A8C7FA";
            if (kind === "error") return btnMa.containsMouse && enabledBtn ? "#7D2329" : "#5C191D";
            if (kind === "tonal") return btnMa.containsMouse && enabledBtn ? "#2B4675" : "#1F3760";
            return btnMa.containsMouse && enabledBtn ? "#33353C" : "#282A31";
        }
        border.width: 1
        border.color: {
            if (kind === "filled") return "#A8C7FA";
            if (kind === "error") return "#7D2329";
            if (kind === "tonal") return btnMa.containsMouse && enabledBtn ? "#A8C7FA" : "#2B4675";
            return btnMa.containsMouse && enabledBtn ? "#A8C7FA" : "#44474F";
        }

        Text {
            id: btnLbl
            anchors.centerIn: parent
            text: btnRect.text
            color: {
                if (btnRect.kind === "filled") return "#062E6F";
                if (btnRect.kind === "error") return "#FFDAD6";
                if (btnRect.kind === "tonal") return "#D3E3FD";
                return "#E2E2E9";
            }
            font.pixelSize: 13
            font.bold: true
        }

        MouseArea {
            id: btnMa
            anchors.fill: parent
            hoverEnabled: true
            enabled: btnRect.enabledBtn
            cursorShape: btnRect.enabledBtn ? Qt.PointingHandCursor : Qt.ArrowCursor
            onClicked: btnRect.clicked()
        }
    }

    component M3ComboRow: Rectangle {
        id: cmbRow
        property string label: ""
        property var modelList: [] // [{label: "...", value: "..."}]
        property int currentIdx: 0
        signal picked(int idx, var item)

        Layout.fillWidth: true
        implicitHeight: 46
        radius: 22
        color: "#14171D"
        border.width: 1
        border.color: "#262A33"

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 16
            anchors.rightMargin: 10
            spacing: 12

            Text {
                Layout.fillWidth: true
                text: cmbRow.label
                color: "#E2E2E9"
                font.pixelSize: 13
                elide: Text.ElideRight
            }

            ComboBox {
                id: innerCombo
                Layout.preferredWidth: 230
                implicitHeight: 32
                model: cmbRow.modelList
                textRole: "label"
                currentIndex: cmbRow.currentIdx
                onActivated: function(idx) {
                    if (idx >= 0 && idx < cmbRow.modelList.length) {
                        cmbRow.picked(idx, cmbRow.modelList[idx]);
                    }
                }

                contentItem: Text {
                    leftPadding: 12
                    rightPadding: 26
                    text: innerCombo.displayText
                    font.pixelSize: 13
                    color: "#E2E2E9"
                    verticalAlignment: Text.AlignVCenter
                    elide: Text.ElideRight
                }
                background: Rectangle {
                    radius: 14
                    color: "#282A31"
                    border.width: 1
                    border.color: innerCombo.activeFocus ? "#A8C7FA" : "#44474F"
                }
                popup: Popup {
                    y: innerCombo.height + 2
                    width: innerCombo.width
                    implicitHeight: Math.min(300, contentItem.implicitHeight + 8)
                    padding: 4
                    contentItem: ListView {
                        clip: true
                        implicitHeight: contentHeight
                        model: innerCombo.popup.visible ? innerCombo.delegateModel : null
                        currentIndex: innerCombo.highlightedIndex
                        ScrollIndicator.vertical: ScrollIndicator {}
                    }
                    background: Rectangle {
                        color: "#1D2026"
                        border.color: "#365A96"
                        border.width: 1
                        radius: 12
                    }
                }
                delegate: ItemDelegate {
                    width: innerCombo.width - 8
                    height: 32
                    highlighted: innerCombo.highlightedIndex === index
                    contentItem: Text {
                        text: modelData.label || ""
                        color: highlighted ? "#D3E3FD" : "#E2E2E9"
                        font.pixelSize: 13
                        font.bold: highlighted
                        verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideRight
                    }
                    background: Rectangle {
                        radius: 8
                        color: highlighted ? "#1F3760" : "transparent"
                    }
                }
            }
        }
    }

    // --- Main Window Layout ---
    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // 1. Top App Bar
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 62
            color: "#191C22"
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: "#282A31" }

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 18
                anchors.rightMargin: 18
                spacing: 10

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 1
                    Text { text: "DynaIS"; color: "#E2E2E9"; font.pixelSize: 18; font.weight: Font.ExtraBold }
                    Text { text: win.t("brand_sub", "Dinamik Ada Özelleştirme Merkezi"); color: "#8E9099"; font.pixelSize: 12 }
                }

                M3Btn {
                    text: win.t("btn_toggle_island", "Adayı Aç / Gizle")
                    kind: "tonal"
                    onClicked: Settings.sendPreviewCmd("toggle", "", "")
                }
                M3Btn {
                    text: win.t("btn_close", "Kapat")
                    kind: "error"
                    onClicked: win.close()
                }
            }
        }

        // 2. Segmented 5-Tab Navigation Bar
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 48
            color: "#15181E"
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: "#252830" }

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 12
                anchors.rightMargin: 12
                spacing: 6

                Repeater {
                    model: [
                        win.t("tab_size", "Boyut ve Konum"),
                        win.t("tab_shortcuts", "Kısayollar"),
                        win.t("tab_behavior", "Davranış ve Sistem"),
                        win.t("tab_theme", "Tema ve Efektler"),
                        win.t("tab_system", "Dil, Yedek ve Güncelleme")
                    ]
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 32
                        radius: 15
                        readonly property bool sel: win.activeTab === index
                        color: sel ? "#1F3760" : (navMa.containsMouse ? "#23262E" : "transparent")
                        border.width: 1
                        border.color: sel ? "#365A96" : "transparent"

                        Text {
                            anchors.centerIn: parent
                            width: parent.width - 10
                            horizontalAlignment: Text.AlignHCenter
                            text: modelData
                            color: parent.sel ? "#D3E3FD" : "#C4C6D0"
                            font.pixelSize: 12
                            font.bold: true
                            elide: Text.ElideRight
                        }
                        MouseArea {
                            id: navMa
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: win.activeTab = index
                        }
                    }
                }
            }
        }

        // 3. Scrollable Tab Content Area
        ScrollView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

            ColumnLayout {
                width: parent.width - 32
                x: 16
                spacing: 12

                Item { height: 4 }

                // ==================== TAB 0: SIZE & POSITION ====================
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 12
                    visible: win.activeTab === 0

                    M3Card {
                        cardTitle: win.t("size_card_title", "Dinamik Ada Boyutları ve Konumu")
                        cardSub: win.t("size_card_sub", "Kaydırıcıları hareket ettirdiğiniz anda adanın boyutu canlı olarak güncellenir")

                        M3SliderRow {
                            label: win.t("lbl_scale", "Genel Ada Ölçeği")
                            fromVal: 60; toVal: 150
                            curVal: Settings.cfg.scale_pct || 100
                            prefix: "%"
                            onMovedTo: function(v) { Settings.setIntKey("scale_pct", v); }
                        }
                        M3SliderRow {
                            label: win.t("lbl_idle_w", "Boşta Ada Genişliği")
                            fromVal: 64; toVal: 180
                            curVal: Settings.cfg.idle_width || 92
                            suffix: " px"
                            onMovedTo: function(v) { Settings.setIntKey("idle_width", v); }
                        }
                        M3SliderRow {
                            label: win.t("lbl_idle_h", "Boşta Ada Yüksekliği")
                            fromVal: 18; toVal: 42
                            curVal: Settings.cfg.idle_height || 24
                            suffix: " px"
                            onMovedTo: function(v) { Settings.setIntKey("idle_height", v); }
                        }
                        M3SliderRow {
                            label: win.t("lbl_search_w", "Arama Kutusu Uzunluğu")
                            fromVal: 140; toVal: 460
                            curVal: Settings.cfg.search_width || 260
                            suffix: " px"
                            onMovedTo: function(v) { Settings.setIntKey("search_width", v); }
                        }
                        M3SliderRow {
                            label: win.t("lbl_margin_top", "Üst Kenar Boşluğu")
                            fromVal: 0; toVal: 50
                            curVal: Settings.cfg.margin_top !== undefined ? Settings.cfg.margin_top : 6
                            suffix: " px"
                            onMovedTo: function(v) { Settings.setIntKey("margin_top", v); }
                        }
                        M3SpinRow {
                            label: win.t("lbl_font_size", "Yazı ve Saat Boyutu")
                            fromVal: 9; toVal: 18; stepVal: 1
                            curVal: Settings.cfg.font_size || 11
                            suffix: " px"
                            onChangedTo: function(v) { Settings.setIntKey("font_size", v); }
                        }
                        M3ComboRow {
                            label: win.t("lbl_clock_fmt", "Saat Görünümü")
                            modelList: [
                                { label: win.t("clock_24h", "24 Saat"), value: true },
                                { label: win.t("clock_12h", "12 Saat"), value: false }
                            ]
                            currentIdx: Settings.cfg.clock_24h !== false ? 0 : 1
                            onPicked: function(_, item) { Settings.setBoolKey("clock_24h", Boolean(item.value)); }
                        }
                        M3ComboRow {
                            label: win.t("lbl_clock_font", "Saat Fontu")
                            modelList: Settings.clockFonts
                            currentIdx: {
                                var cf = Settings.cfg.clock_font || "original";
                                for (var i = 0; i < Settings.clockFonts.length; i++) {
                                    if (Settings.clockFonts[i].value === cf) return i;
                                }
                                return 0;
                            }
                            onPicked: function(_, item) { Settings.selectClockFont(String(item.value)); }
                        }
                        M3ComboRow {
                            label: win.t("lbl_idle_mode", "Boşta Görünüm Modu")
                            modelList: [
                                { label: win.t("idle_always", "Her Zaman Görünür"), value: "pill" },
                                { label: win.t("idle_hidden", "Boştayken Tamamen Gizle"), value: "hidden" }
                            ]
                            currentIdx: Settings.cfg.idle_mode === "hidden" ? 1 : 0
                            onPicked: function(_, item) { Settings.setStrKey("idle_mode", String(item.value)); }
                        }
                    }
                }

                // ==================== TAB 1: SHORTCUTS ====================
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 12
                    visible: win.activeTab === 1

                    M3Card {
                        cardTitle: win.t("sc_card_title", "Kontrol Merkezi Uygulama Kısayolları")
                        cardSub: win.t("sc_card_sub", "Kontrol Merkezi üzerindeki hızlı başlatıcılar")

                        M3ToggleRow {
                            label: win.t("sc_show_labels", "Uygulamaların altındaki yazıyı göster")
                            checked: Settings.cfg.show_shortcut_labels !== false
                            onToggled: function(st) { Settings.setBoolKey("show_shortcut_labels", st); }
                        }
                        M3ToggleRow {
                            label: win.t("tgl_show_cc_tile_labels", "Kontrol Merkezindeki butonların (Wi-Fi, Bluetooth vb.) altındaki yazıları göster")
                            checked: Settings.cfg.show_cc_tile_labels !== false
                            onToggled: function(st) { Settings.setBoolKey("show_cc_tile_labels", st); }
                        }

                        Rectangle {
                            Layout.fillWidth: true
                            implicitHeight: 165
                            radius: 14
                            color: "#14161B"
                            border.width: 1
                            border.color: "#2E313A"

                            ListView {
                                id: scListView
                                anchors.fill: parent
                                anchors.margins: 6
                                clip: true
                                spacing: 3
                                model: Settings.shortcuts

                                delegate: Rectangle {
                                    width: scListView.width
                                    height: 32
                                    radius: 9
                                    readonly property bool isSel: win.selectedScRow === index
                                    color: isSel ? "#1F3760" : (scMa.containsMouse ? "#23262E" : "transparent")

                                    Text {
                                        anchors.verticalCenter: parent.verticalCenter
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.leftMargin: 12
                                        anchors.rightMargin: 12
                                        text: modelData.name + "   —   " + modelData.cmd
                                        color: parent.isSel ? "#D3E3FD" : "#E2E2E9"
                                        font.pixelSize: 13
                                        font.bold: parent.isSel
                                        elide: Text.ElideRight
                                    }
                                    MouseArea {
                                        id: scMa
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: {
                                            win.selectedScRow = index;
                                            win.scNameDraft = modelData.name;
                                            win.scIconDraft = modelData.icon;
                                            win.scCmdDraft = modelData.cmd;
                                        }
                                    }
                                }
                            }
                        }

                        GridLayout {
                            Layout.fillWidth: true
                            columns: 2
                            rowSpacing: 8
                            columnSpacing: 8

                            M3Btn {
                                Layout.fillWidth: true
                                text: win.t("btn_move_up", "Yukarı Taşı")
                                kind: "outline"
                                onClicked: if (win.selectedScRow > 0) { Settings.moveShortcut(win.selectedScRow, -1); win.selectedScRow -= 1; }
                            }
                            M3Btn {
                                Layout.fillWidth: true
                                text: win.t("btn_move_down", "Aşağı Taşı")
                                kind: "outline"
                                onClicked: if (win.selectedScRow >= 0 && win.selectedScRow + 1 < Settings.shortcuts.length) { Settings.moveShortcut(win.selectedScRow, 1); win.selectedScRow += 1; }
                            }
                            M3Btn {
                                Layout.fillWidth: true
                                text: win.t("btn_delete_sel", "Seçiliyi Sil")
                                kind: "error"
                                onClicked: if (win.selectedScRow >= 0) { Settings.deleteShortcut(win.selectedScRow); win.selectedScRow = -1; }
                            }
                            M3Btn {
                                Layout.fillWidth: true
                                text: win.t("btn_defaults", "Varsayılanlar")
                                kind: "outline"
                                onClicked: { Settings.resetShortcuts(); win.selectedScRow = -1; }
                            }
                        }
                    }

                    M3Card {
                        cardTitle: win.t("sc_add_title", "Kısayol Ekle veya Düzenle")
                        cardSub: win.t("sc_add_sub", "Sistemdeki yüklü uygulamalardan seçin veya özel bir komut tanımlayın")

                        M3ComboRow {
                            label: win.t("sc_pick_placeholder", "Yüklü Uygulamalar")
                            modelList: Settings.installedApps
                            currentIdx: 0
                            onPicked: function(_, item) {
                                if (item && item.cmd) {
                                    win.scNameDraft = String(item.name || "").slice(0, 16);
                                    win.scIconDraft = String(item.icon || "application-x-executable");
                                    win.scCmdDraft = String(item.cmd);
                                }
                            }
                        }

                        GridLayout {
                            Layout.fillWidth: true
                            columns: 4
                            rowSpacing: 8
                            columnSpacing: 8

                            Text { text: win.t("lbl_name", "Ad:"); color: "#E2E2E9"; font.pixelSize: 13 }
                            TextField {
                                Layout.fillWidth: true
                                text: win.scNameDraft
                                placeholderText: win.t("sc_name_ph", "Kısayol Adı")
                                color: "#E2E2E9"
                                placeholderTextColor: "#8E9099"
                                onTextEdited: win.scNameDraft = text
                                background: Rectangle { radius: 12; color: "#282A31"; border.width: 1; border.color: parent.activeFocus ? "#A8C7FA" : "#44474F" }
                            }
                            Text { text: win.t("lbl_icon", "İkon:"); color: "#E2E2E9"; font.pixelSize: 13 }
                            TextField {
                                Layout.fillWidth: true
                                text: win.scIconDraft
                                placeholderText: win.t("sc_icon_ph", "İkon Adı")
                                color: "#E2E2E9"
                                placeholderTextColor: "#8E9099"
                                onTextEdited: win.scIconDraft = text
                                background: Rectangle { radius: 12; color: "#282A31"; border.width: 1; border.color: parent.activeFocus ? "#A8C7FA" : "#44474F" }
                            }

                            Text { text: win.t("lbl_cmd", "Komut:"); color: "#E2E2E9"; font.pixelSize: 13 }
                            TextField {
                                Layout.fillWidth: true
                                Layout.columnSpan: 3
                                text: win.scCmdDraft
                                placeholderText: win.t("sc_cmd_ph", "Çalıştırılacak Komut")
                                color: "#E2E2E9"
                                placeholderTextColor: "#8E9099"
                                onTextEdited: win.scCmdDraft = text
                                background: Rectangle { radius: 12; color: "#282A31"; border.width: 1; border.color: parent.activeFocus ? "#A8C7FA" : "#44474F" }
                            }
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 8
                            M3Btn {
                                Layout.fillWidth: true
                                text: win.t("btn_update_sel", "Seçiliyi Güncelle")
                                kind: "tonal"
                                onClicked: if (win.selectedScRow >= 0 && win.scCmdDraft.trim() !== "") Settings.updateShortcut(win.selectedScRow, win.scNameDraft, win.scIconDraft, win.scCmdDraft)
                            }
                            M3Btn {
                                Layout.fillWidth: true
                                text: win.t("btn_add_new", "Yeni Kısayol Ekle")
                                kind: "filled"
                                onClicked: if (win.scCmdDraft.trim() !== "") Settings.addShortcut(win.scNameDraft, win.scIconDraft, win.scCmdDraft)
                            }
                        }
                    }
                }

                // ==================== TAB 2: BEHAVIOR & SYSTEM ====================
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 12
                    visible: win.activeTab === 2

                    M3Card {
                        cardTitle: win.t("sys_metrics_title", "Kontrol Merkezi Sistem Bilgileri")
                        cardSub: win.t("sys_metrics_sub", "Kontrol Merkezi alt satırında yer alacak sistem göstergelerini seçin")

                        M3ToggleRow {
                            label: win.t("tgl_show_bat", "Pil Yüzdesini ve Şarj Durumunu Göster")
                            checked: Settings.cfg.show_battery !== false
                            onToggled: function(st) { Settings.setBoolKey("show_battery", st); }
                        }
                        M3ToggleRow {
                            label: win.t("tgl_show_cpu", "CPU Kullanım Yüzdesini Göster")
                            checked: Settings.cfg.show_cpu !== false
                            onToggled: function(st) { Settings.setBoolKey("show_cpu", st); }
                        }
                        M3ToggleRow {
                            label: win.t("tgl_show_ram", "RAM Kullanım Yüzdesini Göster")
                            checked: Settings.cfg.show_ram !== false
                            onToggled: function(st) { Settings.setBoolKey("show_ram", st); }
                        }
                    }

                    M3Card {
                        cardTitle: win.t("pwr_card_title", "Güç Menüsü Seçenekleri")
                        cardSub: win.t("pwr_card_sub", "Güç butonuna basıldığında açılan seçenekleri düzenleyin")

                        M3ToggleRow {
                            label: win.t("tgl_pwr_lock", "Kilitle seçeneğini göster")
                            checked: Settings.cfg.power_lock !== false
                            onToggled: function(st) { Settings.setBoolKey("power_lock", st); }
                        }
                        M3ToggleRow {
                            label: win.t("tgl_pwr_suspend", "Uyku seçeneğini göster")
                            checked: Settings.cfg.power_suspend !== false
                            onToggled: function(st) { Settings.setBoolKey("power_suspend", st); }
                        }
                        M3ToggleRow {
                            label: win.t("tgl_pwr_logout", "Oturumu Kapat seçeneğini göster")
                            checked: Boolean(Settings.cfg.power_logout)
                            onToggled: function(st) { Settings.setBoolKey("power_logout", st); }
                        }
                        M3ToggleRow {
                            label: win.t("tgl_pwr_reboot", "Yeniden Başlat seçeneğini göster")
                            checked: Settings.cfg.power_reboot !== false
                            onToggled: function(st) { Settings.setBoolKey("power_reboot", st); }
                        }
                        M3ToggleRow {
                            label: win.t("tgl_pwr_poweroff", "Kapat seçeneğini göster")
                            checked: Settings.cfg.power_poweroff !== false
                            onToggled: function(st) { Settings.setBoolKey("power_poweroff", st); }
                        }
                        M3ComboRow {
                            label: win.t("lbl_pwr_style", "Kapat Menüsü Görünümü")
                            modelList: [
                                { label: win.t("pwr_style_normal", "Normal"), value: false },
                                { label: win.t("pwr_style_compact", "Kompakt"), value: true }
                            ]
                            currentIdx: Settings.cfg.power_compact ? 1 : 0
                            onPicked: function(_, item) { Settings.setBoolKey("power_compact", Boolean(item.value)); }
                        }
                    }

                    M3Card {
                        cardTitle: win.t("anim_card_title", "Animasyon Hızı, Etkileşim ve Kapanma Süreleri")
                        cardSub: win.t("anim_card_sub", "Dinamik Ada büyüme/küçülme hızını ve zamanlayıcılarını ayarlayın")

                        M3SliderRow {
                            label: win.t("lbl_anim_speed", "Ada Büyüme ve Küçülme Animasyon Hızı")
                            fromVal: 60; toVal: 600
                            curVal: Settings.cfg.anim_duration_ms || 220
                            suffix: " ms"
                            onMovedTo: function(v) { Settings.setIntKey("anim_duration_ms", v); }
                        }
                        M3ToggleRow {
                            label: win.t("tgl_cc_outside_close", "Kontrol Merkezi harici bir yere tıklandığında otomatik kapat")
                            checked: Settings.cfg.cc_close_on_outside_click !== false
                            onToggled: function(st) { Settings.setBoolKey("cc_close_on_outside_click", st); }
                        }
                        M3ToggleRow {
                            label: win.t("tgl_show_cc_tile_labels", "Kontrol Merkezindeki butonların (Wi-Fi, Bluetooth vb.) altındaki yazıları göster")
                            checked: Settings.cfg.show_cc_tile_labels !== false
                            onToggled: function(st) { Settings.setBoolKey("show_cc_tile_labels", st); }
                        }
                        M3ToggleRow {
                            label: win.t("tgl_bt_unnamed", "Bluetooth menüsünde ismi görünmeyen cihazları gizle")
                            checked: Boolean(Settings.cfg.bt_hide_unnamed)
                            onToggled: function(st) { Settings.setBoolKey("bt_hide_unnamed", st); }
                        }
                        M3ToggleRow {
                            label: win.t("tgl_fs_hide", "Tam ekran uygulamalarda gizle, imleç yaklaşınca ve bildirimde göster")
                            checked: Settings.cfg.hide_in_fullscreen !== false
                            onToggled: function(st) { Settings.setBoolKey("hide_in_fullscreen", st); }
                        }
                        M3ToggleRow {
                            visible: Settings.cfg.hide_in_fullscreen !== false
                            label: win.t("tgl_browser_fs_show", "Tarayıcılarda tam ekran video izlerken Dinamik Ada'yı göster")
                            checked: Boolean(Settings.cfg.show_in_browser_fullscreen)
                            onToggled: function(st) { Settings.setBoolKey("show_in_browser_fullscreen", st); }
                        }
                        M3ToggleRow {
                            label: win.t("tgl_show_osd", "Ses ve parlaklık değiştiğinde Dinamik Ada içinde göster")
                            checked: Settings.cfg.show_osd !== false
                            onToggled: function(st) { Settings.setBoolKey("show_osd", st); }
                        }
                        M3ToggleRow {
                            label: win.t("tgl_notif_click_activate", "Bildirime tıklandığında ilgili uygulamaya yönlendir")
                            checked: Settings.cfg.notif_click_activate !== false
                            onToggled: function(st) { Settings.setBoolKey("notif_click_activate", st); }
                        }
                        M3ToggleRow {
                            label: win.t("tgl_hover_exp", "Müzik çalarken fareyle üzerine gelindiğinde medya kontrollerini aç")
                            checked: Settings.cfg.hover_expand !== false
                            onToggled: function(st) { Settings.setBoolKey("hover_expand", st); }
                        }
                        M3ToggleRow {
                            label: win.t("tgl_expand_on_track", "Parça değiştiğinde medya oynatıcıyı otomatik büyüt")
                            checked: Settings.cfg.expand_on_track_change !== false
                            onToggled: function(st) { Settings.setBoolKey("expand_on_track_change", st); }
                        }
                        M3ComboRow {
                            visible: Settings.cfg.hover_expand === false
                            label: win.t("lbl_media_click_mode", "Ada Tıklama Davranışı")
                            modelList: [
                                { label: win.t("media_click_double", "Tek tıkla medya, çift tıkla kontrol merkezi"), value: "double" },
                                { label: win.t("media_click_single", "Tek tıkla kontrol merkezi"), value: "single" }
                            ]
                            currentIdx: Settings.cfg.media_cc_click_mode === "single" ? 1 : 0
                            onPicked: function(_, item) { Settings.setStrKey("media_cc_click_mode", String(item.value)); }
                        }
                        M3ComboRow {
                            label: win.t("lbl_default_cc_tab", "Varsayılan Açılacak Merkez")
                            readonly property var opts: [
                                { label: win.t("tab_opt_controls", "Kontrol Merkezi"), value: "controls" },
                                { label: win.t("tab_opt_calendar", "Takvim & Planlar"), value: "calendar" },
                                { label: win.t("tab_opt_tasks", "Görev Yöneticisi"), value: "tasks" },
                                { label: win.t("tab_opt_apps", "Uygulamalar & Ek Kontroller"), value: "apps" },
                                { label: win.t("tab_opt_notifications", "Bildirimler"), value: "notifications" }
                            ]
                            modelList: opts
                            currentIdx: {
                                var cur = Settings.cfg.default_cc_tab || "controls";
                                for (var i = 0; i < opts.length; i++) if (opts[i].value === cur) return i;
                                return 0;
                            }
                            onPicked: function(_, item) { Settings.setStrKey("default_cc_tab", String(item.value)); }
                        }
                        M3ToggleRow {
                            label: win.t("tgl_reduce_motion", "Animasyonları tamamen kapat")
                            checked: Boolean(Settings.cfg.reduce_motion)
                            onToggled: function(st) { Settings.setBoolKey("reduce_motion", st); }
                        }
                        M3SpinRow {
                            label: win.t("lbl_slider_timeout", "Ses ve Parlaklık Barı Kapanma Süresi")
                            fromVal: 600; toVal: 6000; stepVal: 200
                            curVal: Settings.cfg.slider_timeout_ms || 1400
                            suffix: " ms"
                            onChangedTo: function(v) { Settings.setIntKey("slider_timeout_ms", v); }
                        }
                        M3SpinRow {
                            label: win.t("lbl_notif_timeout", "Bildirim Otomatik Kapanma Süresi")
                            fromVal: 1000; toVal: 15000; stepVal: 500
                            curVal: Settings.cfg.notification_timeout_ms || 3200
                            suffix: " ms"
                            onChangedTo: function(v) { Settings.setIntKey("notification_timeout_ms", v); }
                        }
                        M3SpinRow {
                            label: win.t("lbl_media_timeout", "Şarkı Değişiminde Geniş Kalma Süresi")
                            fromVal: 1000; toVal: 15000; stepVal: 500
                            curVal: Settings.cfg.media_collapse_ms || 2800
                            suffix: " ms"
                            onChangedTo: function(v) { Settings.setIntKey("media_collapse_ms", v); }
                        }
                    }

                    M3Card {
                        cardTitle: win.t("hotkeys_card_title", "Klavye Kısayolları (Genel Tuş Atamaları)")
                        cardSub: win.t("hotkeys_card_sub", "Arama ve Kontrol Merkezindeki her menü için dilediğiniz tuş kombinasyonunu atayın")

                        M3ToggleRow {
                            label: win.t("tgl_desktop_type_search", "Masaüstüne tıklayıp yazmaya başlayınca aramayı aç (KDE tarzı)")
                            checked: Settings.cfg.desktop_type_search !== false
                            onToggled: function(st) { Settings.setBoolKey("desktop_type_search", st); }
                        }
                        M3ToggleRow {
                            label: win.t("tgl_suppress_de_search", "Masaüstünde yazarken sistemin dahili aramasını (KRunner vb.) gizle")
                            checked: Settings.cfg.suppress_de_search !== false
                            onToggled: function(st) { Settings.setBoolKey("suppress_de_search", st); }
                        }
                        M3HotkeyRow {
                            label: win.t("hk_search", "Arama Kısmını Aç")
                            shortcutText: Settings.cfg.hotkey_search || ""
                            onShortcutPicked: function(sc) { Settings.setStrKey("hotkey_search", sc); }
                        }
                        M3HotkeyRow {
                            label: win.t("hk_controls", "Kontrol Merkezi")
                            shortcutText: Settings.cfg.hotkey_controls || ""
                            onShortcutPicked: function(sc) { Settings.setStrKey("hotkey_controls", sc); }
                        }
                        M3HotkeyRow {
                            label: win.t("hk_calendar", "Takvim & Planlar")
                            shortcutText: Settings.cfg.hotkey_calendar || ""
                            onShortcutPicked: function(sc) { Settings.setStrKey("hotkey_calendar", sc); }
                        }
                        M3HotkeyRow {
                            label: win.t("hk_tasks", "Görev Yöneticisi")
                            shortcutText: Settings.cfg.hotkey_tasks || ""
                            onShortcutPicked: function(sc) { Settings.setStrKey("hotkey_tasks", sc); }
                        }
                        M3HotkeyRow {
                            label: win.t("hk_apps", "Uygulamalar & Ek Kontroller")
                            shortcutText: Settings.cfg.hotkey_apps || ""
                            onShortcutPicked: function(sc) { Settings.setStrKey("hotkey_apps", sc); }
                        }
                        M3HotkeyRow {
                            label: win.t("hk_notifications", "Bildirimler")
                            shortcutText: Settings.cfg.hotkey_notifications || ""
                            onShortcutPicked: function(sc) { Settings.setStrKey("hotkey_notifications", sc); }
                        }
                    }
                }

                // ==================== TAB 3: THEME & EFFECTS ====================
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 12
                    visible: win.activeTab === 3

                    M3Card {
                        cardTitle: win.t("fx_card_title", "Medya Animasyon Efekti")
                        cardSub: win.t("fx_card_sub", "Müzik çalarken medya kontrolü kısmında albüm kapağı rengine göre çalışan arka plan efekti")

                        M3ComboRow {
                            label: win.t("fx_card_title", "Medya Animasyon Efekti")
                            readonly property var fxOpts: [
                                { label: win.t("fx_prism", "Prizma Işığı"), value: "prism" },
                                { label: win.t("fx_ripple", "Su Halkası"), value: "ripple" },
                                { label: win.t("fx_starfield", "Yıldız Tozu"), value: "starfield" },
                                { label: win.t("fx_pulse", "Nabız"), value: "pulse" },
                                { label: win.t("fx_wave", "Dalga"), value: "wave" },
                                { label: win.t("fx_particles", "Küreler"), value: "particles" },
                                { label: win.t("fx_neon", "Neon"), value: "neon" },
                                { label: win.t("fx_none", "Kapalı"), value: "none" }
                            ]
                            modelList: fxOpts
                            currentIdx: {
                                var cur = Settings.cfg.media_effect || "prism";
                                for (var i = 0; i < fxOpts.length; i++) if (fxOpts[i].value === cur) return i;
                                return 0;
                            }
                            onPicked: function(_, item) { Settings.setStrKey("media_effect", String(item.value)); }
                        }
                    }

                    M3Card {
                        cardTitle: win.t("dnd_fx_card_title", "Bildirim Işığı")
                        cardSub: win.t("dnd_fx_card_sub", "Bildirim geldiğinde dinamik ada uygulama logosu renginde parlar (Rahatsız Etmeyin açıkken bildirim gizlenir, sadece ışık efekti çalışır)")

                        M3ComboRow {
                            label: win.t("dnd_fx_card_title", "Bildirim Işığı")
                            readonly property var dndOpts: [
                                { label: win.t("dnd_fx_breathe_inner", "Nefes Alma (İç)"), value: "breathe_inner" },
                                { label: win.t("dnd_fx_breathe_edge", "Nefes Alma (Kenar)"), value: "breathe_edge" },
                                { label: win.t("dnd_fx_orbit", "Yörünge Işığı"), value: "orbit" },
                                { label: win.t("dnd_fx_wave_inner", "Dalga (İç)"), value: "wave_inner" },
                                { label: win.t("dnd_fx_shimmer_inner", "Çift Renk Akışı (İç)"), value: "shimmer_inner" },
                                { label: win.t("dnd_fx_shimmer_edge", "Çift Renk Akışı (Kenar)"), value: "shimmer_edge" },
                                { label: win.t("dnd_fx_none", "Kapalı"), value: "none" }
                            ]
                            modelList: dndOpts
                            currentIdx: {
                                var cur = Settings.cfg.dnd_glow_effect || "breathe_inner";
                                for (var i = 0; i < dndOpts.length; i++) if (dndOpts[i].value === cur) return i;
                                return 0;
                            }
                            onPicked: function(_, item) {
                                Settings.setStrKey("dnd_glow_effect", String(item.value));
                                if (String(item.value) !== "none") {
                                    Settings.sendPreviewCmd("DND_GLOW", Settings.cfg.accent_color || "#89b4fa", "#f38ba8");
                                }
                            }
                        }

                        M3SpinRow {
                            label: win.t("lbl_dnd_glow_thickness", "Işık Kalınlığı")
                            fromVal: 1; toVal: 10; stepVal: 1
                            curVal: Settings.cfg.dnd_glow_thickness || 3
                            suffix: " px"
                            onChangedTo: function(v) {
                                Settings.setIntKey("dnd_glow_thickness", v);
                                if ((Settings.cfg.dnd_glow_effect || "breathe_inner") !== "none") {
                                    Settings.sendPreviewCmd("DND_GLOW", Settings.cfg.accent_color || "#89b4fa", "#f38ba8");
                                }
                            }
                        }

                        M3SpinRow {
                            label: win.t("lbl_dnd_glow_speed", "Efekt Animasyon Süresi (Hız)")
                            fromVal: 500; toVal: 6000; stepVal: 150
                            curVal: Settings.cfg.dnd_glow_speed_ms || 2100
                            suffix: " ms"
                            onChangedTo: function(v) {
                                Settings.setIntKey("dnd_glow_speed_ms", v);
                                if ((Settings.cfg.dnd_glow_effect || "breathe_inner") !== "none") {
                                    Settings.sendPreviewCmd("DND_GLOW", Settings.cfg.accent_color || "#89b4fa", "#f38ba8");
                                }
                            }
                        }

                        M3Btn {
                            Layout.fillWidth: true
                            text: win.t("btn_test_dnd_glow", "Efekti Önizle")
                            kind: "tonal"
                            onClicked: Settings.sendPreviewCmd("DND_GLOW", Settings.cfg.accent_color || "#89b4fa", "#f38ba8")
                        }
                    }

                    M3Card {
                        cardTitle: win.t("cc_anim_card_title", "Kontrol Merkezi Buton Animasyonu")
                        cardSub: win.t("cc_anim_card_sub", "Hızlı kontrol butonlarına tıkladığınızda uygulanacak animasyon stilini ve hızını seçin")

                        M3ComboRow {
                            label: win.t("cc_anim_card_title", "Kontrol Merkezi Buton Animasyonu")
                            readonly property var btnAnimOpts: [
                                { label: win.t("cc_anim_bounce", "Yaylanma (Bounce)"), value: "bounce" },
                                { label: win.t("cc_anim_pulse", "Dalga Halkası (Pulse)"), value: "pulse" },
                                { label: win.t("cc_anim_flip", "3B Dönüş (Flip)"), value: "flip" },
                                { label: win.t("cc_anim_glow", "Işıma (Glow)"), value: "glow" },
                                { label: win.t("cc_anim_shake", "Elastik Titreşim (Shake)"), value: "shake" },
                                { label: win.t("cc_anim_press", "Yumuşak Basma (Press)"), value: "press" },
                                { label: win.t("cc_anim_none", "Kapalı"), value: "none" }
                            ]
                            modelList: btnAnimOpts
                            currentIdx: {
                                var cur = Settings.cfg.cc_btn_anim || "bounce";
                                for (var i = 0; i < btnAnimOpts.length; i++) if (btnAnimOpts[i].value === cur) return i;
                                return 0;
                            }
                            onPicked: function(_, item) { Settings.setStrKey("cc_btn_anim", String(item.value)); }
                        }

                        M3SliderRow {
                            label: win.t("lbl_cc_anim_speed", "Buton Animasyon Süresi (Hız)")
                            fromVal: 80; toVal: 800
                            curVal: Settings.cfg.cc_btn_anim_speed_ms || 240
                            suffix: " ms"
                            onMovedTo: function(v) { Settings.setIntKey("cc_btn_anim_speed_ms", v); }
                        }
                    }

                    M3Card {
                        cardTitle: win.t("preset_card_title", "Hazır Tema Paketleri")
                        cardSub: win.t("preset_card_sub", "Tek tıkla Dinamik Ada renk paletini değiştirin veya Özel Tema ile kendi renginizi oluşturun")

                        M3ComboRow {
                            label: win.t("lbl_theme_select", "Tema Seçimi")
                            modelList: Settings.themes
                            currentIdx: Math.max(0, Settings.selectedThemeIdx)
                            onPicked: function(idx, _) { Settings.selectTheme(idx); }
                        }

                        M3Btn {
                            Layout.fillWidth: true
                            text: win.t("btn_custom_theme", "Özel Tema Seç / Kaydet")
                            kind: "filled"
                            onClicked: Settings.createCustomTheme()
                        }
                    }

                    M3Card {
                        cardTitle: win.t("cust_card_title", "Özel Tema Renk Seçicileri ve Şeffaflık")
                        cardSub: win.t("cust_card_sub", "Arka plan rengini, vurgu rengini, yazı rengini ve saydamlık oranını istediğiniz gibi seçin")

                        M3SliderRow {
                            label: win.t("lbl_bg_opacity", "Ada Arka Plan Opaklığı")
                            fromVal: 30; toVal: 100
                            curVal: Math.round((Settings.cfg.bg_opacity !== undefined ? Settings.cfg.bg_opacity : 0.95) * 100)
                            prefix: "%"
                            onMovedTo: function(v) { Settings.setOpacityPct(v); }
                        }

                        GridLayout {
                            Layout.fillWidth: true
                            columns: 2
                            rowSpacing: 8
                            columnSpacing: 8

                            M3Btn {
                                Layout.fillWidth: true
                                text: win.t("btn_pick_bg", "Arka Plan Rengi Seç") + " (" + (Settings.cfg.bg_color || "#0d0e13") + ")"
                                kind: "outline"
                                onClicked: Settings.pickColor("bg_color", win.t("btn_pick_bg", "Arka Plan Rengi Seç"))
                            }
                            M3Btn {
                                Layout.fillWidth: true
                                text: win.t("btn_pick_accent", "Vurgu Rengi Seç") + " (" + (Settings.cfg.accent_color || "#89b4fa") + ")"
                                kind: "filled"
                                onClicked: Settings.pickColor("accent_color", win.t("btn_pick_accent", "Vurgu Rengi Seç"))
                            }
                            M3Btn {
                                Layout.fillWidth: true
                                Layout.columnSpan: 2
                                text: win.t("btn_pick_text", "Yazı ve Saat Rengi Seç") + " (" + (Settings.cfg.text_color || "#f8fafc") + ")"
                                kind: "tonal"
                                onClicked: Settings.pickColor("text_color", win.t("btn_pick_text", "Yazı ve Saat Rengi Seç"))
                            }
                        }
                    }
                }

                // ==================== TAB 4: LANGUAGE, BACKUP & UPDATE ====================
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 12
                    visible: win.activeTab === 4

                    M3Card {
                        cardTitle: win.t("lang_card_title", "Uygulama Dili")
                        cardSub: win.t("lang_card_sub", "Dinamik Ada ve Özelleştirme Merkezi arayüz dilini seçin")

                        M3ComboRow {
                            label: win.t("lbl_language", "Arayüz Dili")
                            modelList: Settings.languages
                            currentIdx: {
                                var cur = Settings.cfg.language || "tr";
                                for (var i = 0; i < Settings.languages.length; i++) {
                                    if (Settings.languages[i].value === cur) return i;
                                }
                                return 0;
                            }
                            onPicked: function(_, item) { Settings.selectLanguage(String(item.value)); }
                        }
                    }

                    M3Card {
                        cardTitle: win.t("backup_card_title", "Ayarları Yedekle ve Geri Yükle")
                        cardSub: win.t("backup_card_sub", "Tüm ayar ve kısayollarınızı dosyaya yedekleyin veya geri yükleyin")

                        GridLayout {
                            Layout.fillWidth: true
                            columns: 2
                            rowSpacing: 8
                            columnSpacing: 8

                            M3Btn {
                                Layout.fillWidth: true
                                text: win.t("btn_export_backup", "Yedeği Dosyaya Kaydet")
                                kind: "filled"
                                onClicked: Settings.exportBackupDialog()
                            }
                            M3Btn {
                                Layout.fillWidth: true
                                text: win.t("btn_import_backup", "Dosyadan Yedek Yükle")
                                kind: "tonal"
                                onClicked: Settings.importBackupDialog()
                            }
                            M3Btn {
                                Layout.fillWidth: true
                                text: win.t("btn_quick_backup", "Hızlı Yedek Oluştur")
                                kind: "outline"
                                onClicked: Settings.createQuickSnapshot()
                            }
                            M3Btn {
                                Layout.fillWidth: true
                                text: win.t("btn_restore_latest", "Son Hızlı Yedeği Yükle")
                                kind: "outline"
                                onClicked: Settings.restoreLatestSnapshot()
                            }
                        }

                        Text {
                            Layout.fillWidth: true
                            text: Settings.backupStatus
                            color: "#A8C7FA"
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                            visible: Settings.backupStatus !== ""
                        }
                    }

                    M3Card {
                        cardTitle: win.t("upd_card_title", "GitHub Güncelleme Merkezi")
                        cardSub: win.t("upd_card_sub", "GitHub proje deposundan yeni sürüm sorgulayın ve ayarlarınız korunarak güncelleyin")

                        Rectangle {
                            Layout.fillWidth: true
                            implicitHeight: 42
                            radius: 21
                            color: "#14171D"
                            border.width: 1
                            border.color: "#262A33"

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 16
                                anchors.rightMargin: 12
                                Text {
                                    Layout.fillWidth: true
                                    text: win.t("lbl_cur_version", "Kurulu Sürüm")
                                    color: "#E2E2E9"
                                    font.pixelSize: 13
                                }
                                Rectangle {
                                    radius: 9; color: "#1F3760"
                                    implicitWidth: verLbl.implicitWidth + 18; implicitHeight: 24
                                    Text {
                                        id: verLbl; anchors.centerIn: parent
                                        text: "v" + Settings.appVersion + " (Rust)"
                                        color: "#D3E3FD"; font.pixelSize: 12; font.bold: true
                                    }
                                }
                            }
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 8

                            M3Btn {
                                Layout.fillWidth: true
                                text: win.t("btn_check_update", "Güncellemeleri Denetle")
                                kind: "tonal"
                                enabledBtn: !Settings.updateBusy
                                onClicked: Settings.checkUpdate()
                            }
                            M3Btn {
                                Layout.fillWidth: true
                                text: win.t("btn_install_update", "İndir ve Güncelle")
                                kind: "filled"
                                enabledBtn: !Settings.updateBusy && Settings.updateAvailable
                                onClicked: Settings.installUpdate()
                            }
                        }

                        Text {
                            Layout.fillWidth: true
                            text: Settings.updateStatus !== "" ? Settings.updateStatus : win.t("upd_status_idle", "GitHub sürüm kontrolü için hazır")
                            color: "#C4C6D0"
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                        }
                    }
                }

                // ==================== BOTTOM LIVE PREVIEW & TEST CARD ====================
                M3Card {
                    cardTitle: win.t("preview_title", "Canlı Önizleme ve Test")
                    cardSub: win.t("preview_sub", "Ayarların Dinamik Ada üzerindeki görünümünü anında test edin")

                    GridLayout {
                        Layout.fillWidth: true
                        columns: 2
                        rowSpacing: 8
                        columnSpacing: 8

                        M3Btn {
                            Layout.fillWidth: true
                            text: win.t("test_notif", "Bildirim Testi")
                            kind: "filled"
                            onClicked: Settings.sendPreviewCmd("notify", "DynaIS", win.t("test_notif_body", "Yeni temalar ve efektler aktif!"))
                        }
                        M3Btn {
                            Layout.fillWidth: true
                            text: win.t("test_vol", "Ses Testi %75")
                            kind: "tonal"
                            onClicked: Settings.sendPreviewCmd("volume", "75", "")
                        }
                        M3Btn {
                            Layout.fillWidth: true
                            text: win.t("test_bri", "Parlaklık Testi %85")
                            kind: "tonal"
                            onClicked: Settings.sendPreviewCmd("brightness", "85", "")
                        }
                        M3Btn {
                            Layout.fillWidth: true
                            text: win.t("test_bat", "Şarj Testi %92")
                            kind: "tonal"
                            onClicked: Settings.sendPreviewCmd("battery", "92", "charging")
                        }
                    }
                }

                Item { height: 8 }
            }
        }
    }
}
