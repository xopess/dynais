import QtQuick
import QtQuick.Window
import QtTest
import "../crates/dynais-daemon/qml"

TestCase {
    name: "WeatherBackground"
    when: windowShown
    visible: true
    width: 380
    height: 280

    WeatherBackground {
        id: sky
        anchors.fill: parent
        radius: 24
        exposed: true
        rtl: false
        reduceMotion: true
        kind: "clear"
        isDay: true
    }

    function test_scenes() {
        const names = ["clear","partly","cloudy","fog","rain","snow","storm"]
        for (const kind of names) {
            for (const day of [true, false]) {
                sky.isDay = day
                sky.kind = kind
                const still = findChild(sky, "weatherStill")
                verify(still !== null)
                tryVerify(() => still.isImageLoaded(still.frame))
                compare(sky.scene, names.indexOf(kind))
                verify(!sky.animate)
            }
        }
        sky.reduceMotion = false
        compare(sky.animate, sky.GraphicsInfo.api !== GraphicsInfo.Software)
        sky.exposed = false
        verify(!sky.animate)
        tryVerify(() => !findChild(sky, "weatherLive") && !findChild(sky, "weatherStill"))
        sky.exposed = true
        sky.visible = false
        verify(!sky.animate)
        tryVerify(() => !findChild(sky, "weatherLive") && !findChild(sky, "weatherStill"))
    }
}
