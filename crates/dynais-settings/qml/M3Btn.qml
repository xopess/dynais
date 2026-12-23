import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

Button {
    required property var hostWindow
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
              : btn.kind === "error" ? "#ffd8dc" : hostWindow.textColor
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
            if (btn.kind === "filled") return btn.down ? Qt.darker(hostWindow.accentColor, 1.15) : btn.hovered ? Qt.lighter(hostWindow.accentColor, 1.08) : hostWindow.accentColor;
            if (btn.kind === "error") return btn.hovered ? "#663944" : "#452b36";
            if (btn.kind === "ghost") return btn.hovered ? hostWindow.hoverColor : "transparent";
            if (btn.hovered) return hostWindow.hoverColor;
            return btn.kind === "tonal" ? hostWindow.selectionColor : hostWindow.fieldColor;
        }
        Behavior on color { enabled: !Settings.cfg.reduce_motion; ColorAnimation { duration: 110 } }
        opacity: btn.enabled ? 1 : 0.48
        border.width: btn.kind === "ghost" ? (btn.visualFocus ? 1 : 0) : 1
        border.color: btn.visualFocus ? hostWindow.accentColor : (btn.kind === "filled" ? "transparent" : hostWindow.lineColor)
    }

    HoverHandler { cursorShape: btn.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor }
}
