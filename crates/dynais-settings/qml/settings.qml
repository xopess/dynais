import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

Window {
    id: win
    width: 980
    height: 740
    minimumWidth: 520
    minimumHeight: 560
    visible: true
    color: "#0c0f14"
    title: t("win_title", "DynaIS — Ayarlar")

    property int activeTab: 0
    property int selectedScRow: -1
    property string scNameDraft: ""
    property string scIconDraft: "application-x-executable"
    property string scCmdDraft: ""
    property string navFilter: ""

    function t(k, fallback) {
        return (Settings.tr && Settings.tr[k]) ? Settings.tr[k] : fallback;
    }

    readonly property bool compact: width < 720
    readonly property color sidebarColor: "#10141c"
    readonly property color surfaceColor: "#151b25"
    readonly property color fieldColor: "#1c2432"
    readonly property color lineColor: "#232c3b"
    readonly property color hoverColor: "#212a3a"
    readonly property color accentColor: (Settings.cfg && Settings.cfg.accent_color && String(Settings.cfg.accent_color).startsWith("#"))
        ? Settings.cfg.accent_color : "#89b4fa"
    readonly property color selectionColor: Qt.rgba(accentColor.r, accentColor.g, accentColor.b, 0.15)
    readonly property color textColor: "#f1f5f9"
    readonly property color mutedColor: "#94a3b8"
    readonly property var categories: [
        { icon: "island", title: t("settings_island", "Dinamik Ada"), keywords: "ada island boyut size konum position saat clock font animasyon animation görünürlük visibility ölçek scale tam ekran fullscreen", page: islandPage },
        { icon: "theme", title: t("settings_theme", "Tema ve Renkler"), keywords: "tema theme renk color opaklık opacity arka plan background vurgu accent ilerleme progress", page: themesPage },
        { icon: "controls", title: t("tab_opt_controls", "Kontrol Merkezi"), keywords: "kontrol control panel bluetooth wifi düğme button animasyon animation pil battery cpu ram", page: controlsPage },
        { icon: "shortcuts", title: t("settings_app_shortcuts", "Uygulama Kısayolları"), keywords: "kısayol shortcut uygulama app başlatıcı launcher komut command ikon icon", page: shortcutsPage },
        { icon: "media", title: t("media", "Medya"), keywords: "medya media müzik music şarkı track oynatıcı player efekt effect albüm album", page: mediaPage },
        { icon: "notifications", title: t("tab_opt_notifications", "Bildirimler"), keywords: "bildirim notification ışık light glow efekt effect rahatsız dnd", page: notificationsPage },
        { icon: "search", title: t("settings_search", "Arama ve Klavye"), keywords: "arama search klavye keyboard kısayol hotkey tuş masaüstü desktop", page: searchPage },
        { icon: "power", title: t("settings_power", "Güç ve Göstergeler"), keywords: "güç power kapat shutdown uyku sleep kilit lock ses volume parlaklık brightness şarj charge bar klasik classic tam dolgu fill", page: powerPage },
        { icon: "general", title: t("settings_general", "Genel"), keywords: "genel general dil language yedek backup geri yükle restore güncelleme update servis service sürüm version", page: generalPage }
    ]

    function categoryMatches(cat) {
        var q = win.navFilter.trim().toLowerCase();
        if (q === "") return true;
        return cat.title.toLowerCase().indexOf(q) >= 0 || cat.keywords.indexOf(q) >= 0;
    }

    onActiveTabChanged: {
        pageFlick.cancelFlick();
        pageFlick.contentY = 0;
    }

    component CatIcon: Image {
        id: cico
        property string kind: "island"
        property color iconColor: win.mutedColor
        width: 16
        height: 16
        fillMode: Image.PreserveAspectFit
        smooth: true
        asynchronous: true
        sourceSize.width: 32
        sourceSize.height: 32

        function svgFor(k, colStr) {
            var b = "";
            if (k === "island") {
                b = "<rect x='3' y='7.5' width='18' height='9' rx='4.5' fill='none' stroke='" + colStr + "' stroke-width='2'/>"
                  + "<circle cx='8.5' cy='12' r='1.5' fill='" + colStr + "'/>";
            } else if (k === "theme") {
                b = "<path d='M12 3a9 9 0 0 0 0 18h1.5a2.5 2.5 0 0 0 0-5H12a2 2 0 0 1 0-4h4.5A4.5 4.5 0 0 0 12 3z' fill='none' stroke='" + colStr + "' stroke-width='1.9' stroke-linejoin='round'/>"
                  + "<circle cx='8' cy='10' r='1.1' fill='" + colStr + "'/><circle cx='11.5' cy='7.5' r='1.1' fill='" + colStr + "'/><circle cx='15.5' cy='9' r='1.1' fill='" + colStr + "'/>";
            } else if (k === "controls") {
                b = "<path d='M4 7h16M4 17h16' stroke='" + colStr + "' stroke-width='2' stroke-linecap='round'/>"
                  + "<circle cx='9' cy='7' r='2.5' fill='" + colStr + "'/><circle cx='15' cy='17' r='2.5' fill='" + colStr + "'/>";
            } else if (k === "shortcuts") {
                b = "<rect x='3.5' y='3.5' width='7' height='7' rx='2' fill='none' stroke='" + colStr + "' stroke-width='1.9'/>"
                  + "<rect x='13.5' y='3.5' width='7' height='7' rx='2' fill='none' stroke='" + colStr + "' stroke-width='1.9'/>"
                  + "<rect x='3.5' y='13.5' width='7' height='7' rx='2' fill='none' stroke='" + colStr + "' stroke-width='1.9'/>"
                  + "<rect x='13.5' y='13.5' width='7' height='7' rx='2' fill='none' stroke='" + colStr + "' stroke-width='1.9'/>";
            } else if (k === "media") {
                b = "<path d='M9 17.5V6.5l10-2v11' fill='none' stroke='" + colStr + "' stroke-width='1.9' stroke-linecap='round' stroke-linejoin='round'/>"
                  + "<circle cx='6.8' cy='17.5' r='2.3' fill='none' stroke='" + colStr + "' stroke-width='1.9'/>"
                  + "<circle cx='16.8' cy='15.5' r='2.3' fill='none' stroke='" + colStr + "' stroke-width='1.9'/>";
            } else if (k === "notifications") {
                b = "<path d='M18 15.5H6l1.5-2V10a4.5 4.5 0 0 1 9 0v3.5z' fill='none' stroke='" + colStr + "' stroke-width='1.9' stroke-linejoin='round'/>"
                  + "<path d='M10 18.5a2 2 0 0 0 4 0' fill='none' stroke='" + colStr + "' stroke-width='1.9' stroke-linecap='round'/>";
            } else if (k === "search") {
                b = "<circle cx='10.5' cy='10.5' r='6' fill='none' stroke='" + colStr + "' stroke-width='2'/>"
                  + "<path d='M15.2 15.2L20 20' stroke='" + colStr + "' stroke-width='2' stroke-linecap='round'/>";
            } else if (k === "power") {
                b = "<path d='M12 3.5v7.5M17.2 6.8a7.5 7.5 0 1 1-10.4 0' fill='none' stroke='" + colStr + "' stroke-width='2' stroke-linecap='round'/>";
            } else {
                b = "<circle cx='12' cy='12' r='3' fill='none' stroke='" + colStr + "' stroke-width='1.9'/>"
                  + "<path d='M12 3.5v2M12 18.5v2M3.5 12h2M18.5 12h2M5.8 5.8l1.4 1.4M16.8 16.8l1.4 1.4M18.2 5.8l-1.4 1.4M7.2 16.8l-1.4 1.4' stroke='" + colStr + "' stroke-width='1.9' stroke-linecap='round'/>";
            }
            return "data:image/svg+xml;utf8," + encodeURIComponent("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'>" + b + "</svg>");
        }
        source: svgFor(kind, iconColor.toString())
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
        implicitHeight: outerCol.implicitHeight + 36
        radius: 16
        color: win.surfaceColor
        border.width: 1
        border.color: win.lineColor

        ColumnLayout {
            id: outerCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 18
            spacing: 14

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 3
                Label {
                    Layout.fillWidth: true
                    text: cardTitle
                    color: win.textColor
                    font.pixelSize: 15
                    font.weight: Font.DemiBold
                    wrapMode: Text.WordWrap
                    Accessible.role: Accessible.Heading
                }
                Text {
                    Layout.fillWidth: true
                    text: cardSub
                    color: win.mutedColor
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                    visible: cardSub !== ""
                }
            }

            ColumnLayout {
                id: innerCol
                Layout.fillWidth: true
                spacing: 6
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
        leftPadding: 12
        rightPadding: 12
        spacing: 12
        implicitHeight: Math.max(44, implicitContentHeight + topPadding + bottomPadding)

        HoverHandler { cursorShape: Qt.PointingHandCursor }

        contentItem: Text {
            rightPadding: toggle.indicator.width + toggle.spacing
            text: toggle.text
            color: win.textColor
            font.pixelSize: 13
            verticalAlignment: Text.AlignVCenter
            wrapMode: Text.WordWrap
        }

        indicator: Rectangle {
            width: 40
            height: 22
            x: toggle.width - width - toggle.rightPadding
            y: (toggle.height - height) / 2
            radius: height / 2
            color: toggle.checked ? win.accentColor : win.fieldColor
            Behavior on color { enabled: !Settings.cfg.reduce_motion; ColorAnimation { duration: 140; easing.type: Easing.OutCubic } }
            border.width: 1
            border.color: toggle.checked ? win.accentColor : "#3a4659"

            Rectangle {
                width: 16
                height: 16
                x: toggle.checked ? parent.width - width - 3 : 3
                anchors.verticalCenter: parent.verticalCenter
                radius: width / 2
                color: toggle.checked ? "#0d1320" : "#cbd5e1"
                Behavior on x { enabled: !Settings.cfg.reduce_motion; NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
            }
        }

        background: Rectangle {
            radius: 10
            color: toggle.hovered ? win.hoverColor : "transparent"
            Behavior on color { enabled: !Settings.cfg.reduce_motion; ColorAnimation { duration: 100 } }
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
                text: hkRow.recording ? win.t("hk_press", "Bir tuşa basın...")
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
                    implicitHeight: 5
                    width: sldCtrl.availableWidth
                    height: implicitHeight
                    radius: 2.5
                    color: "#263041"

                    Rectangle {
                        width: sldCtrl.visualPosition * parent.width
                        height: parent.height
                        color: win.accentColor
                        radius: 2.5
                    }
                }
                handle: Rectangle {
                    x: sldCtrl.leftPadding + sldCtrl.visualPosition * (sldCtrl.availableWidth - width)
                    y: sldCtrl.topPadding + sldCtrl.availableHeight / 2 - height / 2
                    implicitWidth: sldCtrl.pressed ? 18 : 16
                    implicitHeight: sldCtrl.pressed ? 18 : 16
                    radius: width / 2
                    color: sldCtrl.pressed ? "#ffffff" : win.accentColor
                    border.color: "#0c0f14"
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

            Rectangle {
                radius: 10
                color: win.fieldColor
                border.width: 1
                border.color: win.lineColor
                implicitWidth: stepPillRow.implicitWidth + 8
                implicitHeight: 34

                RowLayout {
                    id: stepPillRow
                    anchors.centerIn: parent
                    spacing: 2

                    M3Btn {
                        text: "−"
                        kind: "ghost"
                        implicitHeight: 28
                        leftPadding: 10
                        rightPadding: 10
                        enabledBtn: spBox.curVal > spBox.fromVal
                        Accessible.name: spBox.label + " −"
                        onClicked: spBox.changedTo(Math.max(spBox.fromVal, spBox.curVal - spBox.stepVal))
                    }

                    Text {
                        id: spValTxt
                        Layout.minimumWidth: 64
                        horizontalAlignment: Text.AlignHCenter
                        text: spBox.curVal + spBox.suffix
                        color: win.accentColor
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                    }

                    M3Btn {
                        text: "+"
                        kind: "ghost"
                        implicitHeight: 28
                        leftPadding: 10
                        rightPadding: 10
                        enabledBtn: spBox.curVal < spBox.toVal
                        Accessible.name: spBox.label + " +"
                        onClicked: spBox.changedTo(Math.min(spBox.toVal, spBox.curVal + spBox.stepVal))
                    }
                }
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
            radius: 10
            color: {
                if (btn.kind === "filled") return btn.down ? Qt.darker(win.accentColor, 1.15) : btn.hovered ? Qt.lighter(win.accentColor, 1.08) : win.accentColor;
                if (btn.kind === "error") return btn.hovered ? "#663944" : "#452b36";
                if (btn.kind === "ghost") return btn.hovered ? win.hoverColor : "transparent";
                if (btn.hovered) return win.hoverColor;
                return btn.kind === "tonal" ? win.selectionColor : win.fieldColor;
            }
            Behavior on color { enabled: !Settings.cfg.reduce_motion; ColorAnimation { duration: 110 } }
            opacity: btn.enabled ? 1 : 0.48
            border.width: btn.kind === "ghost" ? (btn.visualFocus ? 1 : 0) : 1
            border.color: btn.visualFocus ? win.accentColor : (btn.kind === "filled" ? "transparent" : win.lineColor)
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

        readonly property bool useSegmented: comboRow.modelList && comboRow.modelList.length === 2
        Layout.fillWidth: true
        implicitHeight: fields.implicitHeight + 8

        GridLayout {
            id: fields
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            anchors.margins: 10
            columns: width >= 460 ? 2 : 1
            columnSpacing: 16
            rowSpacing: 8

            Label {
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                Layout.preferredWidth: fields.columns === 2 ? fields.width * 0.44 : fields.width
                text: comboRow.label
                color: win.textColor
                font.pixelSize: 13
                wrapMode: Text.WordWrap
            }

            // Sleek inline 2-option Segmented Control (zero dropdown clicks!)
            Rectangle {
                visible: comboRow.useSegmented
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                Layout.preferredWidth: fields.columns === 2 ? fields.width * 0.56 : fields.width
                implicitHeight: 36
                radius: 10
                color: win.fieldColor
                border.width: 1
                border.color: win.lineColor

                RowLayout {
                    anchors.fill: parent
                    anchors.margins: 3
                    spacing: 3

                    Repeater {
                        model: comboRow.useSegmented ? comboRow.modelList : []
                        delegate: Rectangle {
                            id: segBtn
                            required property int index
                            required property var modelData
                            readonly property bool active: comboRow.currentIdx === index
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            radius: 7
                            color: active ? win.accentColor : (segMa.containsMouse ? win.hoverColor : "transparent")
                            Behavior on color { enabled: !Settings.cfg.reduce_motion; ColorAnimation { duration: 120; easing.type: Easing.OutCubic } }

                            Text {
                                anchors.centerIn: parent
                                width: parent.width - 12
                                text: segBtn.modelData.label || ""
                                color: segBtn.active ? "#0d1320" : win.textColor
                                font.pixelSize: 12
                                font.weight: segBtn.active ? Font.DemiBold : Font.Normal
                                horizontalAlignment: Text.AlignHCenter
                                elide: Text.ElideRight
                            }

                            MouseArea {
                                id: segMa
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: comboRow.picked(segBtn.index, segBtn.modelData)
                            }
                        }
                    }
                }
            }

            SettingsCombo {
                visible: !comboRow.useSegmented
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                Layout.preferredWidth: fields.columns === 2 ? fields.width * 0.56 : fields.width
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
                    label: win.t("tgl_fs_hide", "Tam ekranda gizle, imleç yaklaşınca göster")
                    checked: Settings.cfg.hide_in_fullscreen !== false
                    onToggled: Settings.setBoolKey("hide_in_fullscreen", checked)
                }
                M3ToggleRow {
                    visible: Settings.cfg.hide_in_fullscreen !== false
                    label: win.t("tgl_browser_fs_show", "Tarayıcıda tam ekran video izlerken adayı göster")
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
                    label: win.t("tgl_reduce_motion", "Animasyonları kapat")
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

            M3Card {
                cardTitle: win.t("progress_appearance", "İlerleme Çubuğu")

                M3ComboRow {
                    label: win.t("progress_effect", "Efekt")
                    readonly property var opts: [
                        { label: win.t("progress_gradient", "Akan Gradyan"), value: "gradient" },
                        { label: win.t("progress_wave", "Sıvı Dalga"), value: "wave" },
                        { label: win.t("progress_shimmer", "Işıltı"), value: "shimmer" },
                        { label: win.t("progress_neon", "Neon Nabız"), value: "neon" },
                        { label: win.t("progress_particles", "Parçacık İzi"), value: "particles" },
                        { label: win.t("fx_none", "Kapalı"), value: "none" }
                    ]
                    modelList: opts
                    currentIdx: Math.max(0, opts.findIndex(item => item.value === Settings.cfg.progress_effect))
                    onPicked: function(_, item) { Settings.setStrKey("progress_effect", item.value); }
                }

                M3ComboRow {
                    label: win.t("progress_edge_effect", "Kenar efekti")
                    readonly property var opts: [
                        { label: win.t("fx_none", "Kapalı"), value: "none" },
                        { label: win.t("fx_orbit", "Yörünge"), value: "orbit" },
                        { label: win.t("fx_neon", "Neon"), value: "neon" },
                        { label: win.t("fx_spectrum", "Spektrum"), value: "spectrum" }
                    ]
                    modelList: opts
                    currentIdx: Math.max(0, opts.findIndex(item => item.value === Settings.cfg.progress_edge_effect))
                    onPicked: function(_, item) { Settings.setStrKey("progress_edge_effect", item.value); }
                }

                M3ComboRow {
                    label: win.t("progress_color", "Renk")
                    modelList: [
                        { label: win.t("progress_theme", "Tema rengi"), value: "theme" },
                        { label: win.t("progress_custom", "Özel renk"), value: "custom" }
                    ]
                    currentIdx: Settings.cfg.progress_color_mode === "custom" ? 1 : 0
                    onPicked: function(_, item) { Settings.setStrKey("progress_color_mode", item.value); }
                }

                ColorButton {
                    visible: Settings.cfg.progress_color_mode === "custom"
                    text: win.t("progress_custom", "Özel renk")
                    colorValue: Settings.cfg.progress_custom_color || "#89b4fa"
                    onClicked: Settings.pickColor("progress_custom_color", text)
                }

                M3Btn {
                    Layout.fillWidth: true
                    text: win.t("progress_preview", "Önizle")
                    kind: "tonal"
                    onClicked: Settings.sendPreviewCmd("PROGRESS_PREVIEW", "", "")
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
                    label: win.t("tgl_cc_outside_close", "Dışarı tıklayınca Kontrol Merkezini kapat")
                    checked: Settings.cfg.cc_close_on_outside_click !== false
                    onToggled: Settings.setBoolKey("cc_close_on_outside_click", checked)
                }
                M3ToggleRow {
                    label: win.t("tgl_show_cc_tile_labels", "Butonların altında isim göster")
                    checked: Settings.cfg.show_cc_tile_labels !== false
                    onToggled: Settings.setBoolKey("show_cc_tile_labels", checked)
                }
                M3ToggleRow {
                    label: win.t("tgl_bt_unnamed", "İsmi olmayan Bluetooth cihazlarını gizle")
                    checked: Boolean(Settings.cfg.bt_hide_unnamed)
                    onToggled: Settings.setBoolKey("bt_hide_unnamed", checked)
                }
            }

            M3Card {
                cardTitle: win.t("settings_tile_animation", "Düğme Animasyonları")
                cardSub: win.t("cc_anim_card_sub", "Butonlara tıklayınca çalışacak animasyon")

                M3ComboRow {
                    label: win.t("cc_anim_card_title", "Buton Animasyonu")
                    readonly property var btnAnimOpts: [
                        { label: win.t("cc_anim_bounce", "Yaylanma"), value: "bounce" },
                        { label: win.t("cc_anim_pulse", "Dalga Halkası"), value: "pulse" },
                        { label: win.t("cc_anim_flip", "3B Dönüş"), value: "flip" },
                        { label: win.t("cc_anim_glow", "Parlama"), value: "glow" },
                        { label: win.t("cc_anim_shake", "Titreşim"), value: "shake" },
                        { label: win.t("cc_anim_press", "Yumuşak Basış"), value: "press" },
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
                    label: win.t("lbl_cc_anim_speed", "Buton Animasyon Hızı")
                    fromVal: 80; toVal: 800
                    curVal: Settings.cfg.cc_btn_anim_speed_ms || 240
                    suffix: " ms"
                    onMovedTo: function(v) { Settings.setIntKey("cc_btn_anim_speed_ms", v); }
                }
            }

            M3Card {
                cardTitle: win.t("settings_indicators", "Sistem Göstergeleri")
                cardSub: win.t("sys_metrics_sub", "Alt satırda görünecek göstergeler")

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
                cardSub: win.t("sc_add_sub", "Yüklü uygulamalardan seçin veya komut yazın")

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
                    label: win.t("tgl_hover_exp", "Üzerine gelince medya kontrollerini aç")
                    checked: Settings.cfg.hover_expand !== false
                    onToggled: Settings.setBoolKey("hover_expand", checked)
                }
                M3ToggleRow {
                    label: win.t("tgl_expand_on_track", "Şarkı değişince oynatıcıyı büyüt")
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
                    label: win.t("tgl_notif_click_activate", "Bildirime tıklayınca uygulamayı aç")
                    checked: Settings.cfg.notif_click_activate !== false
                    onToggled: Settings.setBoolKey("notif_click_activate", checked)
                }

                M3SpinRow {
                    label: win.t("lbl_notif_timeout", "Bildirim Kapanma Süresi")
                    fromVal: 1000; toVal: 15000; stepVal: 500
                    curVal: Settings.cfg.notification_timeout_ms || 3200
                    suffix: " ms"
                    onChangedTo: function(v) { Settings.setIntKey("notification_timeout_ms", v); }
                }

                M3Btn {
                    Layout.fillWidth: true
                    text: win.t("test_notif", "Bildirim Testi")
                    kind: "filled"
                    onClicked: Settings.sendPreviewCmd("notify", "DynaIS", win.t("test_notif_body", "Örnek bildirim metni."))
                }
            }

            M3Card {
                cardTitle: win.t("dnd_fx_card_title", "Bildirim Işığı")
                cardSub: win.t("dnd_fx_card_sub", "Bildirim geldiğinde ada uygulama renginde parlar. Rahatsız Etme açıkken yalnızca ışık görünür.")

                M3ComboRow {
                    label: win.t("settings_glow_style", "Işık Efekti")
                    readonly property var dndOpts: [
                        { label: win.t("dnd_fx_breathe_inner", "İç Nefes"), value: "breathe_inner" },
                        { label: win.t("dnd_fx_breathe_edge", "Kenar Nefes"), value: "breathe_edge" },
                        { label: win.t("dnd_fx_orbit", "Yörünge Işığı"), value: "orbit" },
                        { label: win.t("dnd_fx_wave_inner", "İç Dalga"), value: "wave_inner" },
                        { label: win.t("dnd_fx_shimmer_inner", "İç Renk Akışı"), value: "shimmer_inner" },
                        { label: win.t("dnd_fx_shimmer_edge", "Kenar Renk Akışı"), value: "shimmer_edge" },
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
                    label: win.t("lbl_dnd_glow_speed", "Efekt Süresi")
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
                    label: win.t("tgl_desktop_type_search", "Masaüstünde yazmaya başlayınca aramayı aç")
                    checked: Settings.cfg.desktop_type_search !== false
                    onToggled: Settings.setBoolKey("desktop_type_search", checked)
                }
                M3ToggleRow {
                    label: win.t("tgl_suppress_de_search", "Masaüstünde yazarken sistem aramasını gizle")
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
                    label: win.t("tgl_show_osd", "Ses ve parlaklığı adada göster")
                    checked: Settings.cfg.show_osd !== false
                    onToggled: Settings.setBoolKey("show_osd", checked)
                }

                M3ComboRow {
                    label: win.t("lbl_osd_style", "Ses ve Parlaklık Bar Şekli")
                    modelList: [
                        { label: win.t("osd_style_classic", "Klasik"), value: "classic" },
                        { label: win.t("osd_style_fill", "Tam Dolgu"), value: "fill" }
                    ]
                    currentIdx: (Settings.cfg.osd_style || "classic") === "fill" ? 1 : 0
                    onPicked: function(_, item) {
                        Settings.setStrKey("osd_style", String(item.value));
                        Settings.sendPreviewCmd("volume", "65", "");
                    }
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
                cardSub: win.t("lang_card_sub", "Uygulama arayüz dili")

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
                cardTitle: win.t("service_title", "DynaIS servisi")

                ActionButton {
                    objectName: "restartServiceButton"
                    text: win.t("service_restart", "Servisi yeniden başlat")
                    enabledBtn: Settings.restartStatus !== "service_restarting"
                    onClicked: Settings.restartService()
                }
                Text {
                    Layout.fillWidth: true
                    visible: Settings.restartStatus !== ""
                    Accessible.role: Accessible.StaticText
                    Accessible.name: text
                    text: visible ? win.t(Settings.restartStatus, "") : ""
                    color: win.textColor
                    wrapMode: Text.WordWrap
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
                cardTitle: win.t("upd_card_title", "Güncellemeler")
                cardSub: win.t("upd_card_sub", "Yeni sürümleri denetleyin ve ayarlar bozulmadan güncelleyin")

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

                M3ToggleRow {
                    label: win.t("tgl_auto_update", "Otomatik Güncelleme")
                    checked: Settings.cfg.auto_update !== false
                    onToggled: Settings.setBoolKey("auto_update", checked)
                }

                M3ComboRow {
                    visible: Settings.cfg.auto_update !== false
                    label: win.t("lbl_update_interval", "Kontrol Sıklığı")
                    modelList: [
                        { label: win.t("upd_interval_1h", "Saatlik"), value: "1" },
                        { label: win.t("upd_interval_6h", "6 saatte bir"), value: "6" },
                        { label: win.t("upd_interval_12h", "12 saatte bir"), value: "12" },
                        { label: win.t("upd_interval_24h", "Günlük"), value: "24" },
                        { label: win.t("upd_interval_168h", "Haftalık"), value: "168" }
                    ]
                    currentIdx: {
                        var cur = String(Settings.cfg.update_check_interval_hours || 24);
                        for (let i = 0; i < modelList.length; i++) {
                            if (modelList[i].value === cur) return i;
                        }
                        return 3;
                    }
                    onPicked: function(_, item) { Settings.setStrKey("update_check_interval_hours", String(item.value)); }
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

        // Compact mobile/narrow top bar only
        Rectangle {
            visible: win.compact
            Layout.fillWidth: true
            implicitHeight: 56
            color: win.sidebarColor

            Rectangle {
                anchors.bottom: parent.bottom
                width: parent.width
                height: 1
                color: win.lineColor
            }

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 16
                anchors.rightMargin: 16
                spacing: 10

                Rectangle {
                    implicitWidth: 30
                    implicitHeight: 30
                    radius: 9
                    color: win.selectionColor

                    Rectangle {
                        width: 18
                        height: 7
                        radius: 3.5
                        anchors.centerIn: parent
                        color: win.accentColor
                    }
                }

                Label {
                    Layout.fillWidth: true
                    text: win.t("win_title", "DynaIS — Ayarlar")
                    color: win.textColor
                    font.pixelSize: 16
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

            // Refined Sidebar with Brand, Quick Search, Vector Icons, and Footer
            Rectangle {
                visible: !win.compact
                Layout.preferredWidth: 242
                Layout.fillHeight: true
                color: win.sidebarColor

                Rectangle {
                    anchors.right: parent.right
                    width: 1
                    height: parent.height
                    color: win.lineColor
                }

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 14
                    spacing: 12

                    // Brand Header
                    RowLayout {
                        Layout.fillWidth: true
                        Layout.leftMargin: 4
                        Layout.rightMargin: 4
                        Layout.topMargin: 2
                        spacing: 10

                        Rectangle {
                            implicitWidth: 32
                            implicitHeight: 32
                            radius: 10
                            color: win.selectionColor
                            border.width: 1
                            border.color: Qt.rgba(win.accentColor.r, win.accentColor.g, win.accentColor.b, 0.35)

                            Rectangle {
                                width: 18
                                height: 7
                                radius: 3.5
                                anchors.centerIn: parent
                                color: win.accentColor
                            }
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 1
                            Text {
                                text: "DynaIS"
                                color: win.textColor
                                font.pixelSize: 15
                                font.weight: Font.DemiBold
                            }
                            Text {
                                text: "v" + Settings.appVersion
                                color: win.mutedColor
                                font.pixelSize: 11
                            }
                        }
                    }

                    // Instant Category Filter Search
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 34
                        radius: 10
                        color: win.fieldColor
                        border.width: 1
                        border.color: navSearchInput.activeFocus ? win.accentColor : win.lineColor

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 8
                            spacing: 7

                            CatIcon {
                                kind: "search"
                                iconColor: navSearchInput.activeFocus ? win.accentColor : win.mutedColor
                                width: 14
                                height: 14
                            }

                            TextInput {
                                id: navSearchInput
                                Layout.fillWidth: true
                                text: win.navFilter
                                color: win.textColor
                                font.pixelSize: 12
                                selectByMouse: true
                                clip: true
                                onTextChanged: {
                                    win.navFilter = text;
                                    if (text.trim() !== "") {
                                        for (var i = 0; i < win.categories.length; i++) {
                                            if (win.categoryMatches(win.categories[i])) {
                                                win.activeTab = i;
                                                break;
                                            }
                                        }
                                    }
                                }

                                Text {
                                    anchors.fill: parent
                                    verticalAlignment: Text.AlignVCenter
                                    text: win.t("hk_search", "Ara...")
                                    color: win.mutedColor
                                    opacity: 0.65
                                    font.pixelSize: 12
                                    visible: navSearchInput.text === ""
                                }
                            }

                            Text {
                                visible: navSearchInput.text !== ""
                                text: "×"
                                color: win.mutedColor
                                font.pixelSize: 14
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: { navSearchInput.text = ""; win.navFilter = ""; }
                                }
                            }
                        }
                    }

                    // Category Navigation List
                    ColumnLayout {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        spacing: 3

                        Repeater {
                            id: categoryRepeater
                            model: win.categories

                            delegate: Button {
                                id: categoryButton
                                required property int index
                                required property var modelData
                                readonly property bool selected: win.activeTab === index
                                readonly property bool matched: win.categoryMatches(modelData)

                                visible: matched
                                Layout.fillWidth: true
                                implicitHeight: 38
                                text: modelData.title
                                Accessible.selected: selected
                                hoverEnabled: true
                                focusPolicy: Qt.StrongFocus
                                onClicked: win.activeTab = index
                                Keys.onReturnPressed: win.activeTab = index
                                Keys.onUpPressed: if (index > 0) categoryRepeater.itemAt(index - 1).forceActiveFocus()
                                Keys.onDownPressed: if (index + 1 < win.categories.length) categoryRepeater.itemAt(index + 1).forceActiveFocus()

                                HoverHandler { cursorShape: Qt.PointingHandCursor }

                                contentItem: RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 12
                                    anchors.rightMargin: 10
                                    spacing: 10

                                    CatIcon {
                                        kind: categoryButton.modelData.icon
                                        iconColor: categoryButton.selected ? win.accentColor : win.mutedColor
                                        width: 16
                                        height: 16
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        text: categoryButton.text
                                        color: categoryButton.selected ? win.textColor : win.mutedColor
                                        font.pixelSize: 13
                                        font.weight: categoryButton.selected ? Font.DemiBold : Font.Normal
                                        verticalAlignment: Text.AlignVCenter
                                        elide: Text.ElideRight
                                    }
                                }
                                background: Rectangle {
                                    radius: 10
                                    color: categoryButton.selected ? win.selectionColor
                                          : categoryButton.hovered ? win.hoverColor : "transparent"
                                    Behavior on color { enabled: !Settings.cfg.reduce_motion; ColorAnimation { duration: 110 } }
                                    border.width: categoryButton.visualFocus ? 1 : 0
                                    border.color: win.accentColor

                                    Rectangle {
                                        visible: categoryButton.selected
                                        width: 3
                                        height: 18
                                        radius: 1.5
                                        anchors.left: parent.left
                                        anchors.verticalCenter: parent.verticalCenter
                                        color: win.accentColor
                                    }
                                }
                            }
                        }

                        Item { Layout.fillHeight: true }
                    }

                    // Bottom Quick Action
                    M3Btn {
                        Layout.fillWidth: true
                        text: win.t("btn_toggle_island", "Adayı Aç / Gizle")
                        kind: "outline"
                        onClicked: Settings.sendPreviewCmd("toggle", "", "")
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

                Item {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true

                    Flickable {
                        id: pageFlick
                        anchors.fill: parent
                        contentWidth: width
                        contentHeight: pageContent.y + pageContent.height + 32
                        boundsBehavior: Flickable.StopAtBounds
                        flickableDirection: Flickable.VerticalFlick

                        ScrollBar.vertical: pageScrollbar

                        ColumnLayout {
                            id: pageContent
                            readonly property int gutter: win.compact ? 16 : 32
                            width: Math.min(760, pageFlick.width - gutter * 2 - 8)
                            x: Math.round((pageFlick.width - width) / 2)
                            y: win.compact ? 14 : 28
                            spacing: 16

                            RowLayout {
                                Layout.fillWidth: true
                                Layout.bottomMargin: 4
                                spacing: 12

                                Rectangle {
                                    implicitWidth: 36
                                    implicitHeight: 36
                                    radius: 11
                                    color: win.selectionColor
                                    border.width: 1
                                    border.color: Qt.rgba(win.accentColor.r, win.accentColor.g, win.accentColor.b, 0.3)

                                    CatIcon {
                                        anchors.centerIn: parent
                                        kind: win.categories[win.activeTab].icon
                                        iconColor: win.accentColor
                                        width: 18
                                        height: 18
                                    }
                                }

                                Label {
                                    Layout.fillWidth: true
                                    text: win.categories[win.activeTab].title
                                    color: win.textColor
                                    font.pixelSize: 23
                                    font.weight: Font.DemiBold
                                    wrapMode: Text.WordWrap
                                    Accessible.role: Accessible.Heading
                                }
                            }

                            Loader {
                                id: pageLoader
                                Layout.fillWidth: true
                                readonly property Item currentPage: item as Item
                                Layout.preferredHeight: currentPage ? currentPage.implicitHeight : 0
                                sourceComponent: win.categories[win.activeTab].page
                                onLoaded: {
                                    if (!Settings.cfg.reduce_motion) {
                                        pageFadeIn.restart();
                                    }
                                }
                                NumberAnimation {
                                    id: pageFadeIn
                                    target: pageLoader
                                    property: "opacity"
                                    from: 0.35
                                    to: 1.0
                                    duration: 130
                                    easing.type: Easing.OutCubic
                                }
                            }
                        }
                    }

                    ScrollBar {
                        id: pageScrollbar
                        anchors.top: parent.top
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        anchors.topMargin: 6
                        anchors.bottomMargin: 6
                        anchors.rightMargin: 3
                        padding: 0
                        width: 6
                        hoverEnabled: true
                        minimumSize: 0.08
                        policy: pageFlick.contentHeight > pageFlick.height + 2 ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff

                        background: Item {}

                        contentItem: Rectangle {
                            implicitWidth: 6
                            radius: 3
                            color: pageScrollbar.pressed
                                ? win.accentColor
                                : (pageScrollbar.hovered || pageScrollbar.active ? "#5a6b82" : "#344154")
                            opacity: pageScrollbar.pressed ? 1.0 : (pageScrollbar.hovered || pageScrollbar.active ? 0.9 : 0.65)
                            Behavior on color { enabled: !Settings.cfg.reduce_motion; ColorAnimation { duration: 120 } }
                            Behavior on opacity { enabled: !Settings.cfg.reduce_motion; NumberAnimation { duration: 120 } }
                        }
                    }
                }
            }
        }
    }
}
