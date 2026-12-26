import QtQuick
import QtQuick.Window

Rectangle {
    id: sky
    required property string kind
    required property bool isDay
    required property bool exposed
    required property bool rtl
    required property bool reduceMotion
    readonly property int scene: Math.max(0, ["clear", "partly", "cloudy", "fog", "rain", "snow", "storm"].indexOf(kind))
    readonly property bool animate: visible && exposed && !reduceMotion && GraphicsInfo.api !== GraphicsInfo.Software
    color: isDay ? "#23558a" : "#111f39"

    Loader {
        anchors.fill: parent
        active: sky.visible && sky.exposed
        sourceComponent: sky.animate ? live : still
    }
    Component {
        id: live
        WeatherSky {
            id: effect
            objectName: "weatherLive"
            scene: sky.scene
            daylight: sky.isDay ? 1 : 0
            mirrorSky: sky.rtl ? 1 : 0
            rounding: sky.radius
            UniformAnimator {
                target: effect
                uniform: "seconds"
                from: 0
                to: 3600
                duration: 3600000
                loops: Animation.Infinite
                running: sky.animate
            }
        }
    }

    // Software and reduced motion use the same shader's baked frames. Canvas
    // only masks a single image when its source, geometry or direction changes.
    Component {
        id: still
        Canvas {
            objectName: "weatherStill"
            readonly property url frame: Qt.resolvedUrl("weather/" + (2*sky.scene + (sky.isDay ? 1 : 0)) + ".jpg")
            readonly property real corner: Math.min(sky.radius, width/2, height/2)
            readonly property bool mirrored: sky.rtl
            property url loaded
            function syncFrame() {
                if (!available || loaded === frame) return
                if (loaded.toString()) unloadImage(loaded)
                loaded = frame
                loadImage(frame)
            }
            onFrameChanged: syncFrame()
            onAvailableChanged: syncFrame()
            Component.onCompleted: syncFrame()
            onImageLoaded: requestPaint()
            onWidthChanged: requestPaint()
            onHeightChanged: requestPaint()
            onCornerChanged: requestPaint()
            onMirroredChanged: requestPaint()
            onPaint: {
                if (!isImageLoaded(frame) || width <= 0 || height <= 0) return
                const ctx = getContext("2d")
                ctx.reset()
                ctx.save()
                ctx.beginPath()
                ctx.roundedRect(0, 0, width, height, corner, corner)
                ctx.clip()
                if (mirrored) { ctx.translate(width, 0); ctx.scale(-1, 1) }
                ctx.drawImage(frame, 0, 0, width, Math.max(height, width*1.5))
                ctx.restore()
            }
        }
    }
}
