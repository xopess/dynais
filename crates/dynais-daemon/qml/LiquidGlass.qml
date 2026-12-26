import QtQuick
import QtQuick.Window

// Loaded only for visible surfaces. No time uniform or continuously running animation.
Item {
    id: glass
    objectName: "liquidSurface"
    readonly property var shell: parent.shell
    readonly property real u: shell.s
    readonly property real corner: parent.rounding
    readonly property bool light: shell.look.light
    readonly property color base: shell.look.bgColor
    readonly property color hue: shell.accentCol
    readonly property real alpha: Math.min(.93, Math.max(light ? .85 : .79, shell.look.bgOpacity * .91))
    readonly property var pointer: parent.observer || localPointer
    readonly property bool follows: shell.motionAllowed && pointer.hovered
    property real fx: follows ? pointer.point.position.x / Math.max(width,1) : .28
    property real fy: follows ? pointer.point.position.y / Math.max(height,1) : .03
    Behavior on fx { enabled: glass.shell.motionAllowed; NumberAnimation { duration: 115; easing.type: Easing.OutQuad } }
    Behavior on fy { enabled: glass.shell.motionAllowed; NumberAnimation { duration: 115; easing.type: Easing.OutQuad } }
    HoverHandler {
        id: localPointer
        enabled: !glass.parent.observer && glass.shell.motionAllowed
        blocking: false
    }
    Loader {
        anchors.fill: parent
        sourceComponent: GraphicsInfo.api === GraphicsInfo.Software ? layered : optical
    }
    Component {
        id: optical
        ShaderEffect {
            objectName: "glassOptics"
            readonly property vector2d dimensions: Qt.vector2d(width,height)
            readonly property vector2d focusPoint: Qt.vector2d(glass.fx,glass.fy)
            readonly property color tint: glass.base
            readonly property color accent: glass.hue
            readonly property real rounding: glass.corner
            readonly property real unit: glass.u
            readonly property real density: glass.alpha
            readonly property real lightMode: glass.light ? 1 : 0
            fragmentShader: "liquid_glass.frag.qsb"
        }
    }
    Component {
        id: layered
        Rectangle {
            objectName: "glassSoftware"
            radius: glass.corner
            color: Qt.rgba(glass.base.r,glass.base.g,glass.base.b,glass.alpha)
            border.width: glass.u
            border.color: glass.light ? "#6495a5bc" : "#72d4eaff"
            Rectangle {
                anchors.fill: parent
                anchors.margins: glass.u
                radius: Math.max(0,parent.radius-glass.u)
                gradient: Gradient {
                    GradientStop { position: 0; color: "#37ffffff" }
                    GradientStop { position: .22 + .16*glass.fy; color: "#0affffff" }
                    GradientStop { position: .65; color: "transparent" }
                    GradientStop { position: 1; color: glass.light ? "#267789ad" : "#166ea2d6" }
                }
                border.width: glass.u
                border.color: "#28000000"
            }
            Rectangle {
                anchors.fill: parent
                radius: parent.radius
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0; color: "transparent" }
                    GradientStop { position: Math.max(.01,Math.min(.99,glass.fx)); color: "#12daefff" }
                    GradientStop { position: 1; color: "transparent" }
                }
            }
        }
    }
}
