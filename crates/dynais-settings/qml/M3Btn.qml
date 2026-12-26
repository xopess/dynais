import QtQuick
import QtQuick.Templates as T
import QtQuick.Layouts
import QtQuick.Window

T.Button {
    required property var hostWindow
    id: btn
    property string kind: "tonal"
    property bool enabledBtn: true

    enabled: enabledBtn
    hoverEnabled: true
    focusPolicy: Qt.StrongFocus
    leftPadding: (hostWindow.look.mobile ? 16 : 12) * hostWindow.s
    rightPadding: leftPadding
    verticalPadding: (hostWindow.look.mobile ? 9 : 7) * hostWindow.s
    scale: down && hostWindow.motionAllowed && !hostWindow.design.fluent ? .975 : 1
    Behavior on scale {
        enabled: btn.hostWindow.motionAllowed && !btn.hostWindow.design.fluent
        NumberAnimation { duration: 170; easing.type: Easing.OutBack; easing.overshoot: .6 }
    }
    implicitWidth: implicitContentWidth + leftPadding + rightPadding
    implicitHeight: Math.max(hostWindow.design.controlHeight, implicitContentHeight + topPadding + bottomPadding)

    contentItem: Text {
        textFormat: Text.PlainText
        text: btn.text
        color: btn.kind === "filled" ? hostWindow.look.inkOn(btn.background.color)
              : btn.kind === "error" ? hostWindow.design.error : hostWindow.textColor
        opacity: btn.enabled ? 1 : 0.5
        font.pixelSize: hostWindow.design.body
        font.weight: hostWindow.design.weight
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.WordWrap
    }

    background: Rectangle {
        radius: Math.min(height / 2, hostWindow.design.controlRadius)
        PointerReveal { shell: btn.hostWindow }
        color: {
            if (btn.kind === "filled") return btn.down ? Qt.darker(hostWindow.design.focus, 1.12) : hostWindow.design.focus;
            if (btn.kind === "error") return btn.hovered ? Qt.darker(hostWindow.design.errorFill, 1.08) : hostWindow.design.errorFill;
            if (btn.kind === "ghost") return btn.hovered ? hostWindow.hoverColor : "transparent";
            if (btn.hovered) return hostWindow.hoverColor;
            return btn.kind === "tonal" ? hostWindow.selectionColor : hostWindow.fieldColor;
        }
        Behavior on color { enabled: !Settings.cfg.reduce_motion; ColorAnimation { duration: 110 } }
        opacity: btn.enabled ? 1 : 0.48
        border.width: btn.visualFocus ? 2 * hostWindow.s : btn.kind === "ghost" ? 0 : hostWindow.s
        border.color: btn.visualFocus ? (btn.kind === "filled" ? hostWindow.look.inkOn(color) : hostWindow.accentColor)
            : btn.kind === "outline" ? hostWindow.design.outline : btn.kind === "filled" ? "transparent" : hostWindow.lineColor
    }

    HoverHandler { cursorShape: btn.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor }
}
