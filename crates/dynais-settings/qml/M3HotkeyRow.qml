import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

Rectangle {
    required property var hostWindow
    id: hkRow
    property string label: ""
    property string shortcutText: ""
    property bool recording: false
    signal shortcutPicked(string sc)

    Layout.fillWidth: true
    implicitHeight: Math.max(hostWindow.design.rowHeight, hotkeyLayout.implicitHeight + 8)
    radius: Math.min(height / 2, hostWindow.design.controlRadius)
    color: hkRow.recording ? hostWindow.selectionColor : "transparent"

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
        anchors.leftMargin: 10 * hostWindow.s
        anchors.rightMargin: 10 * hostWindow.s
        spacing: 8 * hostWindow.s

        Text {
            textFormat: Text.PlainText
            Layout.fillWidth: true
            text: hkRow.label
            color: hostWindow.textColor
            font.pixelSize: hostWindow.design.body
            wrapMode: Text.WordWrap
        }

        M3Btn {
            hostWindow: hkRow.hostWindow
            id: recordButton
            Layout.maximumWidth: Math.max(120, hotkeyLayout.width / 2)
            text: hkRow.recording ? hostWindow.t("hk_press", "Bir tuşa basın...")
                : hkRow.shortcutText || hostWindow.t("hk_assign", "Tuş Ata")
            Accessible.name: hkRow.label + " · " + text
            kind: hkRow.recording ? "tonal" : "outline"
            onClicked: {
                hkRow.recording = !hkRow.recording;
                if (hkRow.recording) hkRow.forceActiveFocus();
            }
        }

        M3Btn {
            hostWindow: hkRow.hostWindow
            visible: hkRow.shortcutText !== "" && !hkRow.recording
            text: "×"
            Accessible.name: hostWindow.t("settings_clear_hotkey", "Kısayolu Temizle") + " · " + hkRow.label
            kind: "outline"
            onClicked: hkRow.shortcutPicked("")
        }
    }
}
