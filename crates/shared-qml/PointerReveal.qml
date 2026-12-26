import QtQuick

// A passive pointer observer + optional Liquid Glass specular finish.
// Only the hovered button owns a Canvas; static glass uses a zero-CPU Rectangle gradient.
Item {
    id: reveal
    required property var shell
    property Item surface: parent
    property real rounding: surface.radius || 0
    // Observe the painted face above hover-enabled MouseAreas without grabbing taps.
    z: 10
    width: surface.width
    height: surface.height
    anchors.top: parent.top
    anchors.horizontalCenter: parent.horizontalCenter

    Rectangle {
        objectName: "glassFinish"
        anchors.fill: parent
        visible: reveal.visible && reveal.enabled && !!reveal.shell.look.glass && width > 2 && height > 2
        radius: Math.min(reveal.rounding, width / 2, height / 2)
        border.width: Math.max(1, reveal.shell.s)
        border.color: reveal.shell.look.glassRim
        gradient: Gradient {
            GradientStop { position: 0.0; color: reveal.shell.look.glassTopSheen }
            GradientStop { position: 0.36; color: reveal.shell.look.glassMidSheen }
            GradientStop { position: 0.64; color: "transparent" }
            GradientStop { position: 1.0; color: reveal.shell.look.glassBottomSheen }
        }
    }

    HoverHandler {
        id: tracking
        enabled: reveal.visible && reveal.enabled && reveal.shell.motionAllowed
        blocking: false
    }

    Loader {
        anchors.fill: parent
        active: reveal.visible && reveal.enabled && tracking.hovered && reveal.shell.motionAllowed
        sourceComponent: Canvas {
            objectName: "pointerLight"
            readonly property point cursor: tracking.point.position
            readonly property real corner: reveal.rounding
            readonly property var look: reveal.shell.look
            readonly property color accent: reveal.shell.accentCol
            readonly property string style: look.key
            readonly property bool light: look.light
            onCursorChanged: requestPaint()
            onCornerChanged: requestPaint()
            onStyleChanged: requestPaint()
            onAccentChanged: requestPaint()
            onLightChanged: requestPaint()
            onWidthChanged: requestPaint()
            onHeightChanged: requestPaint()
            onPaint: {
                if (!available || width <= 0 || height <= 0) return
                const ctx = getContext("2d")
                ctx.reset()
                const u = reveal.shell.s
                const r = Math.min(corner, width/2, height/2)
                const reach = u * (look.hyper ? 132 : look.one ? 62 : look.classic ? 80 : 74)
                const tint = light ? Qt.darker(accent, 1.25) : look.one ? Qt.lighter(accent, 1.4) : Qt.rgba(1,1,1,1)
                function radial(alpha, size) {
                    const g = ctx.createRadialGradient(cursor.x,cursor.y,0,cursor.x,cursor.y,size)
                    g.addColorStop(0, Qt.rgba(tint.r,tint.g,tint.b,alpha))
                    g.addColorStop(1, Qt.rgba(tint.r,tint.g,tint.b,0))
                    return g
                }
                ctx.save()
                ctx.beginPath()
                ctx.roundedRect(0,0,width,height,r,r)
                ctx.clip()
                ctx.fillStyle = radial(look.hyper ? .14 : look.one ? .17 : look.classic ? .065 : .09, reach)
                ctx.fillRect(0,0,width,height)
                ctx.lineWidth = u * (look.win10 ? 4 : look.one ? 3 : 2)
                ctx.strokeStyle = radial(look.win10 ? .95 : look.win11 ? .76 : look.one ? .28 : .44, reach*.83)
                ctx.stroke()
                ctx.restore()
            }
        }
    }
}
