import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

Window {
    id: win
    width: 960
    height: 740
    minimumWidth: 480
    minimumHeight: 560
    visible: true
    color: "#11151c"
    title: t("win_title", "DynaIS — Ayarlar")

    property int activeTab: 0
    property int selectedScRow: -1
    property string scNameDraft: ""
    property string scIconDraft: "application-x-executable"
    property string scCmdDraft: ""

    function t(k, fallback) {
        return (Settings.tr && Settings.tr[k]) ? Settings.tr[k] : fallback;
    }

    readonly property bool compact: width < 720
    readonly property color sidebarColor: "#151b24"
    readonly property color surfaceColor: "#1a212c"
    readonly property color fieldColor: "#222c3b"
    readonly property color lineColor: "#303c4e"
    readonly property color hoverColor: "#252f40"
    readonly property color selectionColor: "#213650"
    readonly property color accentColor: "#a8cfff"
    readonly property color textColor: "#eef2f8"
    readonly property color mutedColor: "#b2bfd0"
    readonly property var categories: [
        { title: t("settings_island", "Dinamik Ada"), page: islandPage },
        { title: t("settings_theme", "Tema ve Renkler"), page: themesPage },
        { title: t("tab_opt_controls", "Kontrol Merkezi"), page: controlsPage },
        { title: t("settings_app_shortcuts", "Uygulama Kısayolları"), page: shortcutsPage },
        { title: t("media", "Medya"), page: mediaPage },
        { title: t("tab_opt_notifications", "Bildirimler"), page: notificationsPage },
        { title: t("settings_search", "Arama ve Klavye"), page: searchPage },
        { title: t("settings_power", "Güç ve Göstergeler"), page: powerPage },
        { title: t("settings_general", "Genel"), page: generalPage }
    ]

    onActiveTabChanged: {
        pageFlick.cancelFlick();
        pageFlick.contentY = 0;
    }

    component ActionGrid: GridLayout {
        Layout.fillWidth: true
        columns: width >= 380 ? 2 : 1
        rowSpacing: 8
        columnSpacing: 8
    }

    component M3Card: Rectangle {
        property string cardTitle: ""
        property string cardSub: ""
        default property alias content: innerCol.data

        Layout.fillWidth: true
        implicitHeight: outerCol.implicitHeight + 32
        radius: 14
        color: win.surfaceColor
        border.width: 1
        border.color: win.lineColor

        ColumnLayout {
            id: outerCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 16
            spacing: 12

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4
                Label {
                    Layout.fillWidth: true
                    text: cardTitle
                    color: win.textColor
                    font.pixelSize: 16
                    font.weight: Font.DemiBold
                    wrapMode: Text.WordWrap
                    Accessible.role: Accessible.Heading
                }
                Text {
                    Layout.fillWidth: true
                    text: cardSub
                    color: win.mutedColor
                    font.pixelSize: 13
                    wrapMode: Text.WordWrap
                    visible: cardSub !== ""
                }
            }

            ColumnLayout {
                id: innerCol
                Layout.fillWidth: true
                spacing: 4
            }
        }
    }

    component M3ToggleRow: Switch {
        id: toggle
        property string label: ""

        Layout.fillWidth: true
        text: label
        hoverEnabled: true
        focusPolicy: Qt.StrongFocus
        verticalPadding: 8
        leftPadding: 10
        rightPadding: 10
        spacing: 12
        implicitHeight: Math.max(44, implicitContentHeight + topPadding + bottomPadding)

        contentItem: Text {
            rightPadding: toggle.indicator.width + toggle.spacing
            text: toggle.text
            color: win.textColor
            font.pixelSize: 13
            verticalAlignment: Text.AlignVCenter
            wrapMode: Text.WordWrap
        }

        indicator: Rectangle {
            width: 42
            height: 24
            x: toggle.width - width - toggle.rightPadding
            y: (toggle.height - height) / 2
            radius: height / 2
            color: toggle.checked ? win.accentColor : win.fieldColor
            border.width: 1
            border.color: toggle.checked ? win.accentColor : "#65758a"

            Rectangle {
                width: 16
                height: 16
                x: toggle.checked ? parent.width - width - 4 : 4
                anchors.verticalCenter: parent.verticalCenter
                radius: width / 2
                color: toggle.checked ? "#182943" : win.mutedColor
                Behavior on x { NumberAnimation { duration: 120 } }
            }
        }

        background: Rectangle {
            radius: 8
            color: toggle.hovered ? win.hoverColor : "transparent"
            border.width: toggle.visualFocus ? 1 : 0
            border.color: win.accentColor
        }
    }

    component M3HotkeyRow: Rectangle {
        id: hkRow
        property string label: ""
        property string shortcutText: ""
        property bool recording: false
        signal shortcutPicked(string sc)

        Layout.fillWidth: true
        implicitHeight: Math.max(46, hotkeyLayout.implicitHeight + 8)
        radius: 8
        color: hkRow.recording ? win.selectionColor : "transparent"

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
                recordButton.forceActiveFocus();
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
            recordButton.forceActiveFocus();
        }

        onActiveFocusChanged: if (!activeFocus) recording = false

        RowLayout {
            id: hotkeyLayout
            anchors.fill: parent
            anchors.leftMargin: 10
            anchors.rightMargin: 10
            spacing: 8

            Text {
                Layout.fillWidth: true
                text: hkRow.label
                color: win.textColor
                font.pixelSize: 13
                wrapMode: Text.WordWrap
            }

            M3Btn {
                id: recordButton
                Layout.maximumWidth: Math.max(120, hotkeyLayout.width / 2)
                text: hkRow.recording ? win.t("hk_press", "Tuşa basın... (Esc: İptal)")
                    : hkRow.shortcutText || win.t("hk_assign", "Tuş Ata")
                Accessible.name: hkRow.label + " · " + text
                kind: hkRow.recording ? "tonal" : "outline"
                onClicked: {
                    hkRow.recording = !hkRow.recording;
                    if (hkRow.recording) hkRow.forceActiveFocus();
                }
            }

            M3Btn {
                visible: hkRow.shortcutText !== "" && !hkRow.recording
                text: "×"
                Accessible.name: win.t("settings_clear_hotkey", "Kısayolu Temizle") + " · " + hkRow.label
                kind: "outline"
                onClicked: hkRow.shortcutPicked("")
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
        radius: 8
        color: "transparent"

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
                    color: win.textColor
                    font.pixelSize: 13
                    wrapMode: Text.WordWrap
                }
                Rectangle {
                    radius: 9
                    color: win.selectionColor
                    implicitWidth: valTxt.implicitWidth + 18
                    implicitHeight: 22
                    Text {
                        id: valTxt
                        anchors.centerIn: parent
                        text: sldBox.prefix + Math.round(sldCtrl.value) + sldBox.suffix
                        color: win.accentColor
                        font.pixelSize: 12
                        font.bold: true
                    }
                }
            }

            Slider {
                id: sldCtrl
                Layout.fillWidth: true
                Accessible.name: sldBox.label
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
                        color: win.accentColor
                        radius: 3
                    }
                }
                handle: Rectangle {
                    x: sldCtrl.leftPadding + sldCtrl.visualPosition * (sldCtrl.availableWidth - width)
                    y: sldCtrl.topPadding + sldCtrl.availableHeight / 2 - height / 2
                    implicitWidth: 18
                    implicitHeight: 18
                    radius: 9
                    color: sldCtrl.pressed ? "#FFFFFF" : win.accentColor
                    border.color: sldCtrl.visualFocus ? win.accentColor : "#182943"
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
        implicitHeight: Math.max(46, stepLayout.implicitHeight + 8)
        radius: 8
        color: "transparent"

        RowLayout {
            id: stepLayout
            anchors.fill: parent
            anchors.leftMargin: 16
            anchors.rightMargin: 10
            spacing: 8

            Text {
                Layout.fillWidth: true
                text: spBox.label
                color: win.textColor
                font.pixelSize: 13
                wrapMode: Text.WordWrap
            }

            M3Btn {
                text: "−"
                kind: "outline"
                enabledBtn: spBox.curVal > spBox.fromVal
                Accessible.name: spBox.label + " −"
                onClicked: spBox.changedTo(Math.max(spBox.fromVal, spBox.curVal - spBox.stepVal))
            }

            Rectangle {
                radius: 10
                color: win.selectionColor
                implicitWidth: Math.max(72, spValTxt.implicitWidth + 18)
                implicitHeight: 28
                Text {
                    id: spValTxt
                    anchors.centerIn: parent
                    text: spBox.curVal + spBox.suffix
                    color: win.accentColor
                    font.pixelSize: 13
                    font.bold: true
                }
            }

            M3Btn {
                text: "+"
                kind: "outline"
                enabledBtn: spBox.curVal < spBox.toVal
                Accessible.name: spBox.label + " +"
                onClicked: spBox.changedTo(Math.min(spBox.toVal, spBox.curVal + spBox.stepVal))
            }
        }
    }

    component M3Btn: Button {
        id: btn
        property string kind: "tonal"
        property bool enabledBtn: true

        enabled: enabledBtn
        hoverEnabled: true
        focusPolicy: Qt.StrongFocus
        leftPadding: 12
        rightPadding: 12
        verticalPadding: 7
        implicitHeight: Math.max(36, implicitContentHeight + topPadding + bottomPadding)

        contentItem: Text {
            text: btn.text
            color: btn.kind === "filled" ? "#172841"
                  : btn.kind === "error" ? "#ffd8dc" : win.textColor
            opacity: btn.enabled ? 1 : 0.5
            font.pixelSize: 13
            font.weight: Font.DemiBold
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            wrapMode: Text.WordWrap
        }

        background: Rectangle {
            radius: 8
            color: {
                if (btn.kind === "filled") return btn.down ? "#84b6ef" : btn.hovered ? "#c1ddff" : win.accentColor;
                if (btn.kind === "error") return btn.hovered ? "#663944" : "#452b36";
                if (btn.hovered) return win.hoverColor;
                return btn.kind === "tonal" ? win.selectionColor : win.fieldColor;
            }
            opacity: btn.enabled ? 1 : 0.55
            border.width: 1
            border.color: btn.visualFocus ? win.accentColor : win.lineColor
        }

        HoverHandler { cursorShape: btn.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor }
    }

    component ActionButton: M3Btn {
        Layout.fillWidth: true
        Layout.minimumWidth: 0
        Layout.preferredWidth: 1
    }

    component ColorButton: M3Btn {
        id: colorButton
        property string colorValue: ""
        Layout.fillWidth: true
        kind: "outline"

        contentItem: RowLayout {
            spacing: 10

            Rectangle {
                implicitWidth: 18
                implicitHeight: 18
                radius: 5
                color: colorButton.colorValue
                border.width: 1
                border.color: win.mutedColor
            }

            Text {
                Layout.fillWidth: true
                text: colorButton.text
                color: win.textColor
                font.pixelSize: 13
                wrapMode: Text.WordWrap
            }

            Text {
                text: colorButton.colorValue
                color: win.mutedColor
                font.pixelSize: 12
                font.family: "monospace"
            }
        }
    }

    component ShortcutField: ColumnLayout {
        id: field
        property alias label: fieldLabel.text
        property alias value: input.text
        signal edited(string value)

        Layout.fillWidth: true
        Layout.minimumWidth: 0
        Layout.preferredWidth: 1
        spacing: 4

        Label {
            id: fieldLabel
            color: win.mutedColor
            font.pixelSize: 13
        }

        TextField {
            id: input
            Layout.fillWidth: true
            implicitHeight: 36
            padding: 8
            color: win.textColor
            Accessible.name: field.label
            onTextEdited: field.edited(text)

            background: Rectangle {
                radius: 8
                color: win.fieldColor
                border.width: 1
                border.color: input.activeFocus ? win.accentColor : win.lineColor
            }
        }
    }

    component SettingsCombo: ComboBox {
        id: combo
        leftPadding: 12
        rightPadding: 30
        verticalPadding: 8
        implicitHeight: Math.max(36, implicitContentHeight + topPadding + bottomPadding)

        contentItem: Text {
            text: combo.displayText
            color: win.textColor
            font.pixelSize: 13
            verticalAlignment: Text.AlignVCenter
            wrapMode: Text.Wrap
        }

        indicator: Text {
            x: combo.width - width - 12
            anchors.verticalCenter: parent.verticalCenter
            text: "▾"
            color: win.mutedColor
            font.pixelSize: 14
        }

        background: Rectangle {
            radius: 8
            color: combo.hovered ? win.hoverColor : win.fieldColor
            border.width: 1
            border.color: combo.activeFocus ? win.accentColor : win.lineColor
        }

        popup: Popup {
            y: combo.height + 4
            width: combo.width
            height: Math.min(320, list.contentHeight + topPadding + bottomPadding)
            padding: 4

            contentItem: ListView {
                id: list
                clip: true
                model: combo.popup.visible ? combo.delegateModel : null
                currentIndex: combo.highlightedIndex
                ScrollIndicator.vertical: ScrollIndicator {}
            }
            background: Rectangle {
                color: win.surfaceColor
                border.color: win.lineColor
                border.width: 1
                radius: 9
            }
        }

        delegate: ItemDelegate {
            id: option
            required property int index
            required property var modelData

            width: combo.width - combo.popup.leftPadding - combo.popup.rightPadding
            implicitHeight: Math.max(34, implicitContentHeight + topPadding + bottomPadding)
            verticalPadding: 6
            highlighted: combo.highlightedIndex === index
            text: combo.textRole ? modelData[combo.textRole] : String(modelData)
            contentItem: Text {
                text: option.text
                color: option.highlighted ? win.accentColor : win.textColor
                font.pixelSize: 13
                verticalAlignment: Text.AlignVCenter
                wrapMode: Text.Wrap
            }
            background: Rectangle {
                radius: 6
                color: option.highlighted ? win.selectionColor : "transparent"
            }
        }
    }

    component M3ComboRow: Item {
        id: comboRow
        property string label: ""
        property var modelList: []
        property int currentIdx: 0
        signal picked(int idx, var option)

        Layout.fillWidth: true
        implicitHeight: fields.implicitHeight + 10

        GridLayout {
            id: fields
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            anchors.margins: 10
            columns: width >= 480 ? 2 : 1
            columnSpacing: 16
            rowSpacing: 6

            Label {
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                Layout.preferredWidth: fields.columns === 2 ? fields.width * 0.42 : fields.width
                text: comboRow.label
                color: win.textColor
                font.pixelSize: 13
                wrapMode: Text.WordWrap
            }

            SettingsCombo {
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                Layout.preferredWidth: fields.columns === 2 ? fields.width * 0.58 : fields.width
                model: comboRow.modelList
                textRole: "label"
                currentIndex: comboRow.currentIdx
                Accessible.name: comboRow.label
                onActivated: function(index) { comboRow.picked(index, comboRow.modelList[index]); }
            }
        }
    }

    Component {
        id: islandPage

        ColumnLayout {
            spacing: 16

            M3Card {
                cardTitle: win.t("tab_size", "Boyut ve Konum")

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
                    label: win.t("lbl_margin_top", "Üst Kenar Boşluğu")
                    fromVal: 0; toVal: 50
                    curVal: Settings.cfg.margin_top !== undefined ? Settings.cfg.margin_top : 6
                    suffix: " px"
                    onMovedTo: function(v) { Settings.setIntKey("margin_top", v); }
                }
            }

            M3Card {
                cardTitle: win.t("settings_visibility", "Görünürlük")

                M3ComboRow {
                    label: win.t("lbl_idle_mode", "Boşta Görünüm Modu")
                    modelList: [
                        { label: win.t("idle_always", "Her Zaman Görünür"), value: "pill" },
                        { label: win.t("idle_hidden", "Boştayken Tamamen Gizle"), value: "hidden" }
                    ]
                    currentIdx: Settings.cfg.idle_mode === "hidden" ? 1 : 0
                    onPicked: function(_, item) { Settings.setStrKey("idle_mode", String(item.value)); }
                }

                M3ToggleRow {
                    label: win.t("tgl_fs_hide", "Tam ekran uygulamalarda gizle, imleç yaklaşınca ve bildirimde göster")
                    checked: Settings.cfg.hide_in_fullscreen !== false
                    onToggled: Settings.setBoolKey("hide_in_fullscreen", checked)
                }
                M3ToggleRow {
                    visible: Settings.cfg.hide_in_fullscreen !== false
                    label: win.t("tgl_browser_fs_show", "Tarayıcılarda tam ekran video izlerken Dinamik Ada'yı göster")
                    checked: Boolean(Settings.cfg.show_in_browser_fullscreen)
                    onToggled: Settings.setBoolKey("show_in_browser_fullscreen", checked)
                }
            }

            M3Card {
                cardTitle: win.t("settings_clock", "Saat ve Yazı")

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
                        for (let i = 0; i < Settings.clockFonts.length; i++) {
                            if (Settings.clockFonts[i].value === cf) return i;
                        }
                        return 0;
                    }
                    onPicked: function(_, item) { Settings.selectClockFont(String(item.value)); }
                }
            }

            M3Card {
                cardTitle: win.t("settings_motion", "Animasyonlar")

                M3ToggleRow {
                    label: win.t("tgl_reduce_motion", "Animasyonları tamamen kapat")
                    checked: Boolean(Settings.cfg.reduce_motion)
                    onToggled: Settings.setBoolKey("reduce_motion", checked)
                }

                M3SliderRow {
                    label: win.t("lbl_anim_speed", "Ada Büyüme ve Küçülme Animasyon Hızı")
                    fromVal: 60; toVal: 600
                    curVal: Settings.cfg.anim_duration_ms || 220
                    suffix: " ms"
                    onMovedTo: function(v) { Settings.setIntKey("anim_duration_ms", v); }
                }
            }
        }
    }

    Component {
        id: themesPage

        ColumnLayout {
            spacing: 16

            M3Card {
                cardTitle: win.t("settings_theme_preset", "Hazır Tema")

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
                cardTitle: win.t("settings_colors", "Renkler ve Opaklık")

                M3SliderRow {
                    label: win.t("lbl_bg_opacity", "Ada Arka Plan Opaklığı")
                    fromVal: 30; toVal: 100
                    curVal: Math.round((Settings.cfg.bg_opacity !== undefined ? Settings.cfg.bg_opacity : 0.95) * 100)
                    prefix: "%"
                    onMovedTo: function(v) { Settings.setOpacityPct(v); }
                }

                ColorButton {
                    text: win.t("btn_pick_bg", "Arka Plan Rengi Seç")
                    colorValue: Settings.cfg.bg_color || "#0d0e13"
                    onClicked: Settings.pickColor("bg_color", text)
                }
                ColorButton {
                    text: win.t("btn_pick_accent", "Vurgu Rengi Seç")
                    colorValue: Settings.cfg.accent_color || "#89b4fa"
                    onClicked: Settings.pickColor("accent_color", text)
                }
                ColorButton {
                    text: win.t("btn_pick_text", "Yazı ve Saat Rengi Seç")
                    colorValue: Settings.cfg.text_color || "#f8fafc"
                    onClicked: Settings.pickColor("text_color", text)
                }
            }
        }
    }

    Component {
        id: controlsPage

        ColumnLayout {
            spacing: 16

            M3Card {
                cardTitle: win.t("settings_panel", "Panel Davranışı")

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
                        for (let i = 0; i < opts.length; i++) if (opts[i].value === cur) return i;
                        return 0;
                    }
                    onPicked: function(_, item) { Settings.setStrKey("default_cc_tab", String(item.value)); }
                }

                M3ToggleRow {
                    label: win.t("tgl_cc_outside_close", "Kontrol Merkezi harici bir yere tıklandığında otomatik kapat")
                    checked: Settings.cfg.cc_close_on_outside_click !== false
                    onToggled: Settings.setBoolKey("cc_close_on_outside_click", checked)
                }
                M3ToggleRow {
                    label: win.t("tgl_show_cc_tile_labels", "Kontrol Merkezindeki butonların (Wi-Fi, Bluetooth vb.) altındaki yazıları göster")
                    checked: Settings.cfg.show_cc_tile_labels !== false
                    onToggled: Settings.setBoolKey("show_cc_tile_labels", checked)
                }
                M3ToggleRow {
                    label: win.t("tgl_bt_unnamed", "Bluetooth menüsünde ismi görünmeyen cihazları gizle")
                    checked: Boolean(Settings.cfg.bt_hide_unnamed)
                    onToggled: Settings.setBoolKey("bt_hide_unnamed", checked)
                }
            }

            M3Card {
                cardTitle: win.t("settings_tile_animation", "Düğme Animasyonları")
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
                        for (let i = 0; i < btnAnimOpts.length; i++) if (btnAnimOpts[i].value === cur) return i;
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
                cardTitle: win.t("settings_indicators", "Sistem Göstergeleri")
                cardSub: win.t("sys_metrics_sub", "Kontrol Merkezi alt satırında yer alacak göstergeleri seçin")

                M3ToggleRow {
                    label: win.t("tgl_show_bat", "Pil Yüzdesini ve Şarj Durumunu Göster")
                    checked: Settings.cfg.show_battery !== false
                    onToggled: Settings.setBoolKey("show_battery", checked)
                }
                M3ToggleRow {
                    label: win.t("tgl_show_cpu", "CPU Kullanım Yüzdesini Göster")
                    checked: Settings.cfg.show_cpu !== false
                    onToggled: Settings.setBoolKey("show_cpu", checked)
                }
                M3ToggleRow {
                    label: win.t("tgl_show_ram", "RAM Kullanım Yüzdesini Göster")
                    checked: Settings.cfg.show_ram !== false
                    onToggled: Settings.setBoolKey("show_ram", checked)
                }
            }
        }
    }

    Component {
        id: shortcutsPage

        ColumnLayout {
            Component.onCompleted: Settings.loadInstalledApps()
            spacing: 16

            M3Card {
                cardTitle: win.t("settings_shortcut_list", "Hızlı Başlatıcılar")
                cardSub: win.t("sc_card_sub", "Kontrol Merkezi üzerindeki hızlı başlatıcılar")

                M3ToggleRow {
                    label: win.t("sc_show_labels", "Uygulamaların altındaki yazıyı göster")
                    checked: Settings.cfg.show_shortcut_labels !== false
                    onToggled: Settings.setBoolKey("show_shortcut_labels", checked)
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 12 + Math.max(1, Math.min(3, Settings.shortcuts.length)) * 49
                    radius: 14
                    color: win.sidebarColor
                    border.width: 1
                    border.color: win.lineColor

                    Label {
                        anchors.centerIn: parent
                        visible: Settings.shortcuts.length === 0
                        text: win.t("settings_shortcuts_empty", "Henüz kısayol yok")
                        color: win.mutedColor
                        font.pixelSize: 13
                    }

                    ListView {
                        id: scListView
                        anchors.fill: parent
                        anchors.margins: 6
                        clip: true
                        spacing: 3
                        model: Settings.shortcuts

                        ScrollIndicator.vertical: ScrollIndicator {}
                        currentIndex: win.selectedScRow

                        delegate: ItemDelegate {
                            id: shortcutRow
                            required property int index
                            required property var modelData

                            width: scListView.width
                            implicitHeight: 46
                            highlighted: win.selectedScRow === index
                            text: modelData.name
                            Accessible.description: modelData.cmd
                            Accessible.selected: highlighted
                            onClicked: {
                                win.selectedScRow = index;
                                win.scNameDraft = modelData.name;
                                win.scIconDraft = modelData.icon;
                                win.scCmdDraft = modelData.cmd;
                            }

                            contentItem: ColumnLayout {
                                spacing: 2

                                Text {
                                    Layout.fillWidth: true
                                    text: shortcutRow.text
                                    color: shortcutRow.highlighted ? win.accentColor : win.textColor
                                    font.pixelSize: 13
                                    font.weight: Font.DemiBold
                                    elide: Text.ElideRight
                                }
                                Text {
                                    Layout.fillWidth: true
                                    text: shortcutRow.modelData.cmd
                                    color: win.mutedColor
                                    font.pixelSize: 12
                                    elide: Text.ElideRight
                                }
                            }

                            background: Rectangle {
                                radius: 8
                                color: shortcutRow.highlighted ? win.selectionColor
                                      : shortcutRow.hovered ? win.hoverColor : "transparent"
                                border.width: shortcutRow.visualFocus ? 1 : 0
                                border.color: win.accentColor
                            }
                        }
                    }
                }

                ActionGrid {
                    ActionButton {
                        text: win.t("btn_move_up", "Yukarı Taşı")
                        kind: "outline"
                        enabledBtn: win.selectedScRow > 0
                        onClicked: { Settings.moveShortcut(win.selectedScRow, -1); win.selectedScRow -= 1; }
                    }
                    ActionButton {
                        text: win.t("btn_move_down", "Aşağı Taşı")
                        kind: "outline"
                        enabledBtn: win.selectedScRow >= 0 && win.selectedScRow + 1 < Settings.shortcuts.length
                        onClicked: { Settings.moveShortcut(win.selectedScRow, 1); win.selectedScRow += 1; }
                    }
                    ActionButton {
                        text: win.t("btn_delete_sel", "Seçiliyi Sil")
                        kind: "error"
                        enabledBtn: win.selectedScRow >= 0
                        onClicked: { Settings.deleteShortcut(win.selectedScRow); win.selectedScRow = -1; }
                    }
                    ActionButton {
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
                    label: win.t("settings_installed_apps", "Yüklü Uygulamalar")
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

                ActionGrid {
                    ShortcutField {
                        label: win.t("sc_name_ph", "Kısayol Adı")
                        value: win.scNameDraft
                        onEdited: function(entered) { win.scNameDraft = entered; }
                    }
                    ShortcutField {
                        label: win.t("sc_icon_ph", "İkon Adı")
                        value: win.scIconDraft
                        onEdited: function(entered) { win.scIconDraft = entered; }
                    }
                    ShortcutField {
                        Layout.columnSpan: parent.columns
                        label: win.t("settings_shortcut_command", "Komut")
                        value: win.scCmdDraft
                        onEdited: function(entered) { win.scCmdDraft = entered; }
                    }
                }

                ActionGrid {
                    ActionButton {
                        text: win.t("btn_update_sel", "Seçiliyi Güncelle")
                        kind: "tonal"
                        enabledBtn: win.selectedScRow >= 0 && win.scCmdDraft.trim() !== ""
                        onClicked: Settings.updateShortcut(win.selectedScRow, win.scNameDraft, win.scIconDraft, win.scCmdDraft)
                    }
                    ActionButton {
                        text: win.t("btn_add_new", "Yeni Kısayol Ekle")
                        kind: "filled"
                        enabledBtn: win.scCmdDraft.trim() !== ""
                        onClicked: Settings.addShortcut(win.scNameDraft, win.scIconDraft, win.scCmdDraft)
                    }
                }
            }
        }
    }

    Component {
        id: mediaPage

        ColumnLayout {
            spacing: 16

            M3Card {
                cardTitle: win.t("settings_playback", "Oynatıcı Davranışı")

                M3ToggleRow {
                    label: win.t("tgl_hover_exp", "Müzik çalarken fareyle üzerine gelindiğinde medya kontrollerini aç")
                    checked: Settings.cfg.hover_expand !== false
                    onToggled: Settings.setBoolKey("hover_expand", checked)
                }
                M3ToggleRow {
                    label: win.t("tgl_expand_on_track", "Parça değiştiğinde medya oynatıcıyı otomatik büyüt")
                    checked: Settings.cfg.expand_on_track_change !== false
                    onToggled: Settings.setBoolKey("expand_on_track_change", checked)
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

                M3SpinRow {
                    label: win.t("lbl_media_timeout", "Şarkı Değişiminde Geniş Kalma Süresi")
                    fromVal: 1000; toVal: 15000; stepVal: 500
                    curVal: Settings.cfg.media_collapse_ms || 2800
                    suffix: " ms"
                    onChangedTo: function(v) { Settings.setIntKey("media_collapse_ms", v); }
                }
            }

            M3Card {
                cardTitle: win.t("settings_visual_effect", "Görsel Efekt")

                M3ComboRow {
                    label: win.t("fx_card_title", "Medya Animasyon Efekti")
                    readonly property var fxOpts: [
                        { label: win.t("fx_aurora", "Kutup Işıkları"), value: "aurora" },
                        { label: win.t("fx_orbit", "Yörünge"), value: "orbit" },
                        { label: win.t("fx_spectrum", "Spektrum"), value: "spectrum" },
                        { label: win.t("fx_starfield", "Yıldız Tozu"), value: "starfield" },
                        { label: win.t("fx_wave", "Dalga"), value: "wave" },
                        { label: win.t("fx_particles", "Küreler"), value: "particles" },
                        { label: win.t("fx_neon", "Neon"), value: "neon" },
                        { label: win.t("fx_none", "Kapalı"), value: "none" }
                    ]
                    modelList: fxOpts
                    currentIdx: {
                        const cur = Settings.cfg.media_effect || "aurora";
                        for (let i = 0; i < fxOpts.length; i++) if (fxOpts[i].value === cur) return i;
                        return 0;
                    }
                    onPicked: function(_, item) { Settings.setStrKey("media_effect", String(item.value)); }
                }
            }
        }
    }

    Component {
        id: notificationsPage

        ColumnLayout {
            spacing: 16

            M3Card {
                cardTitle: win.t("settings_delivery", "Bildirim Davranışı")

                M3ToggleRow {
                    label: win.t("tgl_notif_click_activate", "Bildirime tıklandığında ilgili uygulamaya yönlendir")
                    checked: Settings.cfg.notif_click_activate !== false
                    onToggled: Settings.setBoolKey("notif_click_activate", checked)
                }

                M3SpinRow {
                    label: win.t("lbl_notif_timeout", "Bildirim Otomatik Kapanma Süresi")
                    fromVal: 1000; toVal: 15000; stepVal: 500
                    curVal: Settings.cfg.notification_timeout_ms || 3200
                    suffix: " ms"
                    onChangedTo: function(v) { Settings.setIntKey("notification_timeout_ms", v); }
                }

                M3Btn {
                    Layout.fillWidth: true
                    text: win.t("test_notif", "Bildirim Testi")
                    kind: "filled"
                    onClicked: Settings.sendPreviewCmd("notify", "DynaIS", win.t("test_notif_body", "Yeni temalar ve efektler aktif!"))
                }
            }

            M3Card {
                cardTitle: win.t("dnd_fx_card_title", "Bildirim Işığı")
                cardSub: win.t("dnd_fx_card_sub", "Bildirim geldiğinde dinamik ada uygulama logosu renginde parlar (Rahatsız Etmeyin açıkken bildirim gizlenir, sadece ışık efekti çalışır)")

                M3ComboRow {
                    label: win.t("settings_glow_style", "Işık Efekti")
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
                        for (let i = 0; i < dndOpts.length; i++) if (dndOpts[i].value === cur) return i;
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
        }
    }

    Component {
        id: searchPage

        ColumnLayout {
            spacing: 16

            M3Card {
                cardTitle: win.t("settings_desktop_search", "Masaüstü Araması")

                M3SliderRow {
                    label: win.t("lbl_search_w", "Arama Kutusu Uzunluğu")
                    fromVal: 140; toVal: 460
                    curVal: Settings.cfg.search_width || 260
                    suffix: " px"
                    onMovedTo: function(v) { Settings.setIntKey("search_width", v); }
                }

                M3ToggleRow {
                    label: win.t("tgl_desktop_type_search", "Masaüstüne tıklayıp yazmaya başlayınca aramayı aç (KDE tarzı)")
                    checked: Settings.cfg.desktop_type_search !== false
                    onToggled: Settings.setBoolKey("desktop_type_search", checked)
                }
                M3ToggleRow {
                    label: win.t("tgl_suppress_de_search", "Masaüstünde yazarken sistemin dahili aramasını (KRunner vb.) gizle")
                    checked: Settings.cfg.suppress_de_search !== false
                    onToggled: Settings.setBoolKey("suppress_de_search", checked)
                }
            }

            M3Card {
                cardTitle: win.t("settings_hotkeys", "Klavye Kısayolları")
                cardSub: win.t("hotkeys_card_sub", "Menüleri açmak için tuş kombinasyonları atayın")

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
    }

    Component {
        id: powerPage

        ColumnLayout {
            spacing: 16

            M3Card {
                cardTitle: win.t("settings_power_menu", "Güç Menüsü")
                cardSub: win.t("pwr_card_sub", "Güç butonuna basıldığında açılan seçenekleri düzenleyin")

                M3ToggleRow {
                    label: win.t("tgl_pwr_lock", "Kilitle seçeneğini göster")
                    checked: Settings.cfg.power_lock !== false
                    onToggled: Settings.setBoolKey("power_lock", checked)
                }
                M3ToggleRow {
                    label: win.t("tgl_pwr_suspend", "Uyku seçeneğini göster")
                    checked: Settings.cfg.power_suspend !== false
                    onToggled: Settings.setBoolKey("power_suspend", checked)
                }
                M3ToggleRow {
                    label: win.t("tgl_pwr_logout", "Oturumu Kapat seçeneğini göster")
                    checked: Boolean(Settings.cfg.power_logout)
                    onToggled: Settings.setBoolKey("power_logout", checked)
                }
                M3ToggleRow {
                    label: win.t("tgl_pwr_reboot", "Yeniden Başlat seçeneğini göster")
                    checked: Settings.cfg.power_reboot !== false
                    onToggled: Settings.setBoolKey("power_reboot", checked)
                }
                M3ToggleRow {
                    label: win.t("tgl_pwr_poweroff", "Kapat seçeneğini göster")
                    checked: Settings.cfg.power_poweroff !== false
                    onToggled: Settings.setBoolKey("power_poweroff", checked)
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
                cardTitle: win.t("settings_osd", "Ses, Parlaklık ve Şarj")

                M3ToggleRow {
                    label: win.t("tgl_show_osd", "Ses ve parlaklık değiştiğinde Dinamik Ada içinde göster")
                    checked: Settings.cfg.show_osd !== false
                    onToggled: Settings.setBoolKey("show_osd", checked)
                }

                M3SpinRow {
                    label: win.t("lbl_slider_timeout", "Ses ve Parlaklık Barı Kapanma Süresi")
                    fromVal: 600; toVal: 6000; stepVal: 200
                    curVal: Settings.cfg.slider_timeout_ms || 1400
                    suffix: " ms"
                    onChangedTo: function(v) { Settings.setIntKey("slider_timeout_ms", v); }
                }

                ActionGrid {
                    ActionButton {
                        text: win.t("test_vol", "Ses Testi %75")
                        kind: "tonal"
                        onClicked: Settings.sendPreviewCmd("volume", "75", "")
                    }
                    ActionButton {
                        text: win.t("test_bri", "Parlaklık Testi %85")
                        kind: "tonal"
                        onClicked: Settings.sendPreviewCmd("brightness", "85", "")
                    }
                    ActionButton {
                        text: win.t("test_bat", "Şarj Testi %92")
                        kind: "tonal"
                        onClicked: Settings.sendPreviewCmd("battery", "92", "charging")
                    }
                }
            }
        }
    }

    Component {
        id: generalPage

        ColumnLayout {
            spacing: 16

            M3Card {
                cardTitle: win.t("lang_card_title", "Uygulama Dili")
                cardSub: win.t("lang_card_sub", "Dinamik Ada ve Özelleştirme Merkezi arayüz dilini seçin")

                M3ComboRow {
                    label: win.t("lbl_language", "Arayüz Dili")
                    modelList: Settings.languages
                    currentIdx: {
                        var cur = Settings.cfg.language || "tr";
                        for (let i = 0; i < Settings.languages.length; i++) {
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

                ActionGrid {
                    ActionButton {
                        text: win.t("btn_export_backup", "Yedeği Dosyaya Kaydet")
                        kind: "filled"
                        onClicked: Settings.exportBackupDialog()
                    }
                    ActionButton {
                        text: win.t("btn_import_backup", "Dosyadan Yedek Yükle")
                        kind: "tonal"
                        onClicked: Settings.importBackupDialog()
                    }
                    ActionButton {
                        text: win.t("btn_quick_backup", "Hızlı Yedek Oluştur")
                        kind: "outline"
                        onClicked: Settings.createQuickSnapshot()
                    }
                    ActionButton {
                        text: win.t("btn_restore_latest", "Son Hızlı Yedeği Yükle")
                        kind: "outline"
                        onClicked: Settings.restoreLatestSnapshot()
                    }
                }

                Text {
                    Layout.fillWidth: true
                    text: Settings.backupStatus
                    color: win.accentColor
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
                    color: win.sidebarColor
                    border.width: 1
                    border.color: win.lineColor

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 16
                        anchors.rightMargin: 12
                        Text {
                            Layout.fillWidth: true
                            text: win.t("lbl_cur_version", "Kurulu Sürüm")
                            color: win.textColor
                            font.pixelSize: 13
                        }
                        Rectangle {
                            radius: 9; color: win.selectionColor
                            implicitWidth: verLbl.implicitWidth + 18; implicitHeight: 24
                            Text {
                                id: verLbl; anchors.centerIn: parent
                                text: "v" + Settings.appVersion
                                color: win.accentColor; font.pixelSize: 12; font.bold: true
                            }
                        }
                    }
                }

                ActionGrid {
                    ActionButton {
                        text: win.t("btn_check_update", "Güncellemeleri Denetle")
                        kind: "tonal"
                        enabledBtn: !Settings.updateBusy
                        onClicked: Settings.checkUpdate()
                    }
                    ActionButton {
                        text: win.t("btn_install_update", "İndir ve Güncelle")
                        kind: "filled"
                        enabledBtn: !Settings.updateBusy && Settings.updateAvailable
                        onClicked: Settings.installUpdate()
                    }
                }

                Text {
                    Layout.fillWidth: true
                    text: Settings.updateStatus !== "" ? Settings.updateStatus : win.t("upd_status_idle", "GitHub sürüm kontrolü için hazır")
                    color: win.mutedColor
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 64
            color: win.sidebarColor

            Rectangle {
                anchors.bottom: parent.bottom
                width: parent.width
                height: 1
                color: win.lineColor
            }

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: win.compact ? 16 : 24
                anchors.rightMargin: win.compact ? 16 : 24
                spacing: 12

                Rectangle {
                    implicitWidth: 34
                    implicitHeight: 34
                    radius: 10
                    color: win.selectionColor

                    Rectangle {
                        width: 20
                        height: 8
                        radius: 4
                        anchors.centerIn: parent
                        color: win.accentColor
                    }
                }

                Label {
                    Layout.fillWidth: true
                    text: win.t("win_title", "DynaIS — Ayarlar")
                    color: win.textColor
                    font.pixelSize: 17
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                }

                M3Btn {
                    text: win.t("btn_toggle_island", "Adayı Aç / Gizle")
                    kind: "outline"
                    onClicked: Settings.sendPreviewCmd("toggle", "", "")
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            Rectangle {
                visible: !win.compact
                Layout.preferredWidth: 218
                Layout.fillHeight: true
                color: win.sidebarColor

                Rectangle {
                    anchors.right: parent.right
                    width: 1
                    height: parent.height
                    color: win.lineColor
                }

                ColumnLayout {
                    anchors.top: parent.top
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.margins: 12
                    spacing: 4

                    Repeater {
                        id: categoryRepeater
                        model: win.categories

                        delegate: Button {
                            id: categoryButton
                            required property int index
                            required property var modelData
                            readonly property bool selected: win.activeTab === index

                            Layout.fillWidth: true
                            implicitHeight: 42
                            text: modelData.title
                            Accessible.selected: selected
                            hoverEnabled: true
                            focusPolicy: Qt.StrongFocus
                            onClicked: win.activeTab = index
                            Keys.onReturnPressed: win.activeTab = index
                            Keys.onUpPressed: if (index > 0) categoryRepeater.itemAt(index - 1).forceActiveFocus()
                            Keys.onDownPressed: if (index + 1 < win.categories.length) categoryRepeater.itemAt(index + 1).forceActiveFocus()

                            contentItem: Text {
                                leftPadding: 14
                                rightPadding: 8
                                text: categoryButton.text
                                color: categoryButton.selected ? win.accentColor : win.textColor
                                font.pixelSize: 13
                                font.weight: categoryButton.selected ? Font.DemiBold : Font.Normal
                                verticalAlignment: Text.AlignVCenter
                                elide: Text.ElideRight
                            }
                            background: Rectangle {
                                radius: 9
                                color: categoryButton.selected ? win.selectionColor
                                      : categoryButton.hovered ? win.hoverColor : "transparent"
                                border.width: categoryButton.visualFocus ? 1 : 0
                                border.color: win.accentColor

                                Rectangle {
                                    visible: categoryButton.selected
                                    width: 3
                                    height: 18
                                    radius: 2
                                    anchors.left: parent.left
                                    anchors.verticalCenter: parent.verticalCenter
                                    color: win.accentColor
                                }
                            }
                        }
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                spacing: 0

                SettingsCombo {
                    visible: win.compact
                    Layout.fillWidth: true
                    Layout.margins: 16
                    Layout.bottomMargin: 4
                    model: win.categories
                    textRole: "title"
                    currentIndex: win.activeTab
                    Accessible.name: win.t("settings_categories", "Ayar Kategorileri")
                    onActivated: function(index) { win.activeTab = index; }
                }

                ScrollView {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    ScrollBar.horizontal.policy: ScrollBar.AlwaysOff
                    ScrollBar.vertical: ScrollBar {
                        id: pageScrollbar
                        policy: ScrollBar.AsNeeded
                        width: 10
                        padding: 2

                        contentItem: Rectangle {
                            radius: width / 2
                            color: pageScrollbar.active ? "#6a7c93" : "#3d4b60"
                        }
                    }

                    Flickable {
                        id: pageFlick
                        contentWidth: width
                        contentHeight: pageContent.y + pageContent.height + 24
                        boundsBehavior: Flickable.StopAtBounds

                        ColumnLayout {
                            id: pageContent
                            readonly property int gutter: win.compact ? 16 : 28
                            width: Math.min(840, pageFlick.width - gutter * 2)
                            x: (pageFlick.width - width) / 2
                            y: win.compact ? 12 : 24
                            spacing: 16

                            Label {
                                Layout.fillWidth: true
                                text: win.categories[win.activeTab].title
                                color: win.textColor
                                font.pixelSize: 26
                                font.weight: Font.DemiBold
                                wrapMode: Text.WordWrap
                                Accessible.role: Accessible.Heading
                            }

                            Loader {
                                Layout.fillWidth: true
                                readonly property Item currentPage: item as Item
                                Layout.preferredHeight: currentPage ? currentPage.implicitHeight : 0
                                sourceComponent: win.categories[win.activeTab].page
                            }
                        }
                    }
                }
            }
        }
    }
}
