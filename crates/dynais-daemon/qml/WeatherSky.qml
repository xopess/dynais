import QtQuick

// Also used by the offline baker. Keep the scene in width-relative units
// so that opening the city drawer never stretches the sun or the moon.
ShaderEffect {
    id: sky
    readonly property vector2d dimensions: Qt.vector2d(width, height)
    property real rounding: 0
    property int scene: 0
    property real daylight: 1
    property real mirrorSky: 0
    property real seconds: 0
    property var lattice: Image {
        source: "weather/lattice.png"
        visible: false
        smooth: true
        cache: false
    }
    fragmentShader: "weather.frag.qsb"
}
