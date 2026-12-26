import QtQuick
import QtQuick.Window

Item {
    required property var hostWindow
    id: background
    readonly property var task: Bridge.progressTask
    readonly property real percent: hostWindow.progressPercentage(task)
    readonly property bool terminal: ["completed", "failed", "cancelled", "ended"].indexOf(task.phase) >= 0
    readonly property bool animate: hostWindow.effectsVisible && !Bridge.reduceMotion && !terminal && task.phase !== "paused" && percent !== 0
    readonly property int effectIndex: hostWindow.mode === "control_center" ? -1
        : ["gradient", "wave", "shimmer", "neon", "particles"].indexOf(Bridge.progressEffect)
    readonly property int rimIndex: Math.max(0, ["none", "orbit", "neon", "spectrum"].indexOf(Bridge.progressEdgeEffect))
    readonly property real rimWidth: 2 * hostWindow.s
    readonly property real corner: Math.max(0, hostWindow.islandPill.radius - 1)
    property real fraction: 1
    property string previousKey: ""
    property real previousPercent: -1

    function updateExtent() {
        const key = task.key || ""
        const next = percent < 0 ? 1 : percent / 100
        advance.stop()
        if (previousKey === key && previousPercent >= 0 && percent > previousPercent && !Bridge.reduceMotion) {
            advance.to = next
            advance.start()
        } else {
            fraction = next
        }
        previousKey = key
        previousPercent = percent
    }
    // Coalesce the task and percentage notifications before reading both.
    onTaskChanged: Qt.callLater(updateExtent)
    Component.onCompleted: updateExtent()
    NumberAnimation { id: advance; target: background; property: "fraction"; duration: 220; easing.type: Easing.OutCubic }

    Item {
        width: background.width * background.fraction
        height: background.height
        clip: true
        Loader {
            width: background.width
            height: background.height
            sourceComponent: GraphicsInfo.api === GraphicsInfo.Software ? rasterEffect : gpuEffect
        }
    }

    Component {
        id: gpuEffect
        ShaderEffect {
            id: shader
            readonly property vector2d dimensions: Qt.vector2d(width, height)
            readonly property real rounding: background.corner
            readonly property color tint: Bridge.progressColor
            readonly property int style: background.effectIndex
            readonly property int rimStyle: background.rimIndex
            readonly property real rimWidth: background.rimWidth
            property real cycle: 0
            fragmentShader: "qrc:/dynais/progress.frag.qsb"
            UniformAnimator {
                target: shader
                uniform: "cycle"
                from: 0; to: 1; duration: 2800; loops: Animation.Infinite
                running: background.animate
            }
        }
    }

    // Only moving stripes and rims need fresh raster artwork on the software backend.
    Component {
        id: rasterEffect
        Canvas {
            id: art
            readonly property color tint: Bridge.progressColor
            readonly property int styleIndex: background.effectIndex
            readonly property real rounding: background.corner
            onWidthChanged: requestPaint()
            onHeightChanged: requestPaint()
            onTintChanged: requestPaint()
            readonly property int rimStyle: background.rimIndex
            readonly property real rimWidth: background.rimWidth
            onRimStyleChanged: requestPaint()
            onRimWidthChanged: requestPaint()
            onStyleIndexChanged: requestPaint()
            onRoundingChanged: requestPaint()
            readonly property bool movingBrush: styleIndex === 2 || rimStyle === 1 || rimStyle === 3
            property real phase: 0
            NumberAnimation on phase {
                running: background.animate && art.movingBrush
                from: 0; to: 1; duration: 2800; loops: Animation.Infinite
            }
            onPhaseChanged: requestPaint()
            SequentialAnimation on opacity {
                running: background.animate && !art.movingBrush
                loops: Animation.Infinite
                OpacityAnimator { from: 1; to: 0.66; duration: 1400; easing.type: Easing.InOutSine }
                OpacityAnimator { from: 0.66; to: 1; duration: 1400; easing.type: Easing.InOutSine }
            }
            onPaint: {
                const c = getContext("2d")
                if (!c || width < 1 || height < 1) return
                const r = Math.min(rounding, height / 2, width / 2)
                c.clearRect(0, 0, width, height)
                c.save()
                c.beginPath()
                c.roundedRect(0, 0, width, height, r, r)
                c.clip()
                const gradient = c.createLinearGradient(0, 0, width, 0)
                gradient.addColorStop(0, Qt.darker(tint, 2.4))
                gradient.addColorStop(styleIndex === 2 ? 0.65 : 0.5, Qt.lighter(tint, styleIndex === 2 ? 1.35 : 1))
                gradient.addColorStop(1, Qt.darker(tint, 2))
                if (styleIndex >= 0) {
                    c.fillStyle = gradient
                    c.fillRect(0, 0, width, height)
                }
                if (styleIndex === 2) {
                    const span = width * 0.12
                    const x = ((phase + 0.5) % 1) * (width + 2 * span) - span
                    const stripe = c.createLinearGradient(x - span, 0, x + span, 0)
                    stripe.addColorStop(0, "transparent")
                    stripe.addColorStop(0.5, "rgba(255,255,255,0.62)")
                    stripe.addColorStop(1, "transparent")
                    c.fillStyle = stripe
                    c.fillRect(x - span, 0, span * 2, height)
                }
                c.fillStyle = "rgba(255,255,255,0.4)"
                if (styleIndex === 1) {
                    c.beginPath()
                    c.moveTo(0, height)
                    for (let x = 0; x <= width + 3; x += 3)
                        c.lineTo(x, height * (0.55 + 0.15 * Math.sin(x / 12)))
                    c.lineTo(width, height)
                    c.fill()
                } else if (styleIndex === 3) {
                    c.strokeStyle = "white"
                    c.lineWidth = 3
                    c.stroke()
                } else if (styleIndex === 4) {
                    for (let i = 0; i < 22; i++) {
                        c.beginPath()
                        c.arc(width * (i + 0.5) / 22, height * (0.5 + 0.38 * Math.sin(i * 5)), 1 + i % 2, 0, 2 * Math.PI)
                        c.fill()
                    }
                }
                if (rimStyle > 0) {
                    const angle = phase * 2 * Math.PI
                    const dx = width * 0.5 * Math.cos(angle)
                    const dy = height * 0.5 * Math.sin(angle)
                    const rim = c.createLinearGradient(width / 2 - dx, height / 2 - dy,
                                                       width / 2 + dx, height / 2 + dy)
                    if (rimStyle === 1) {
                        rim.addColorStop(0, Qt.darker(tint, 1.8))
                        rim.addColorStop(0.75, tint)
                        rim.addColorStop(0.83, "white")
                        rim.addColorStop(1, Qt.darker(tint, 1.8))
                    } else if (rimStyle === 3) {
                        rim.addColorStop(0, "#ff839d")
                        rim.addColorStop(0.33, "#ffc86b")
                        rim.addColorStop(0.66, "#79e1cf")
                        rim.addColorStop(1, "#b195ff")
                    }
                    c.beginPath()
                    c.roundedRect(0, 0, width, height, r, r)
                    c.strokeStyle = rimStyle === 2 ? Qt.lighter(tint, 1.35) : rim
                    c.lineWidth = rimWidth * 2
                    c.stroke()
                }
                c.restore()
            }
        }
    }
}
