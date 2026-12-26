import QtQuick
import QtQuick.Templates as T
import QtQuick.Layouts
import QtQuick.Window

T.Switch {
    required property var hostWindow
    id: toggle
    property string label: ""

    Layout.fillWidth: true
    text: label
    hoverEnabled: true
    focusPolicy: Qt.StrongFocus
    verticalPadding: 8 * hostWindow.s
    leftPadding: 12 * hostWindow.s
    rightPadding: 12 * hostWindow.s
    spacing: 12 * hostWindow.s
    implicitHeight: Math.max(hostWindow.design.rowHeight, implicitContentHeight + topPadding + bottomPadding)

    HoverHandler { cursorShape: Qt.PointingHandCursor }

    contentItem: Text {
        textFormat: Text.PlainText
        leftPadding: toggle.mirrored ? toggle.indicator.width + toggle.spacing : 0
        rightPadding: toggle.mirrored ? 0 : toggle.indicator.width + toggle.spacing
        text: toggle.text
        color: hostWindow.textColor
        font.pixelSize: hostWindow.design.body
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.WordWrap
    }

    indicator: Rectangle {
        width: hostWindow.design.switchWidth
        height: hostWindow.design.switchHeight
        x: toggle.mirrored ? toggle.leftPadding : toggle.width - width - toggle.rightPadding
        y: (toggle.height - height) / 2
        radius: hostWindow.look.win10 ? 0 : height / 2
        color: toggle.checked ? hostWindow.look.glassTint(hostWindow.accentColor, 0.86) : (hostWindow.look.glass ? hostWindow.look.glassTrack : hostWindow.fieldColor)
        Behavior on color { enabled: !Settings.cfg.reduce_motion; ColorAnimation { duration: 140; easing.type: Easing.OutCubic } }
        border.width: 1 * hostWindow.s
        border.color: hostWindow.look.glass ? hostWindow.look.glassRim : (toggle.checked ? hostWindow.accentColor : hostWindow.design.outline)

        Rectangle {
            anchors.fill: parent
            visible: toggle.hostWindow.look.glass
            radius: parent.radius
            gradient: Gradient {
                GradientStop { position: 0.0; color: toggle.hostWindow.look.glassTopSheen }
                GradientStop { position: 0.45; color: "transparent" }
                GradientStop { position: 1.0; color: toggle.hostWindow.look.glassBottomSheen }
            }
        }

        Rectangle {
            width: hostWindow.design.knobSize
            height: width
            readonly property real pad: (parent.height - height) / 2
            x: toggle.checked !== toggle.mirrored ? parent.width - width - pad : pad
            anchors.verticalCenter: parent.verticalCenter
            radius: hostWindow.look.win10 ? 0 : width / 2
            color: toggle.checked ? hostWindow.look.inkOn(hostWindow.accentColor) : hostWindow.mutedColor
            Behavior on x { enabled: toggle.hostWindow.motionAllowed; NumberAnimation { duration: 155; easing.type: toggle.hostWindow.look.classic ? Easing.OutBack : Easing.OutCubic; easing.overshoot: .55 } }
        }
    }

    background: Rectangle {
        radius: hostWindow.design.controlRadius
        color: toggle.hovered ? hostWindow.hoverColor : "transparent"
        Behavior on color { enabled: !Settings.cfg.reduce_motion; ColorAnimation { duration: 100 } }
        border.width: toggle.visualFocus ? 1 : 0
        border.color: hostWindow.accentColor
    }
}
