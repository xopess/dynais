import QtQuick
import QtTest
import "../crates/shared-qml"
import "../crates/dynais-daemon/qml"

TestCase {
    id: test
    name: "SurfaceEffects"
    when: windowShown
    visible: true
    width: 320
    height: 110
    property bool motionAllowed: true
    readonly property real s: 1
    readonly property color accentCol: "#88bfff"
    readonly property IslandLook look: IslandLook { key: "classic"; bgColor: "#10141e" }

    Rectangle {
        id: tile
        width: 130
        height: 44
        radius: test.look.corner(12)
        color: test.look.bgColor
        PointerReveal { id: reveal; shell: test }
        MouseArea {
            id: tap
            property int clicks: 0
            anchors.fill: parent
            hoverEnabled: true
            onClicked: ++clicks
        }
    }
    Loader {
        id: glass
        readonly property var shell: test
        readonly property var observer: null
        readonly property real rounding: test.look.corner(20)
        width: 160
        height: 64
        anchors.right: parent.right
        active: false
        sourceComponent: LiquidGlass {}
    }

    function test_reveal() {
        for (const style of ["classic","hyper","one","win11","win10"]) {
            look.key = style
            test.motionAllowed = true
            mouseMove(tile,25,20)
            tryVerify(() => reveal.item !== null)
            compare(reveal.item.cursor.x,25)
            mouseMove(tile,73,18)
            tryCompare(reveal.item,"cursor",Qt.point(73,18))
            const n = tap.clicks
            mouseClick(tile,73,18)
            compare(tap.clicks,n+1)
            test.motionAllowed = false
            tryCompare(reveal,"item",null)
            mouseMove(test,20,90)
            test.motionAllowed = true
            verify(!reveal.active)
        }
    }
    function test_glass() {
        glass.active = true
        tryCompare(glass,"status",Loader.Ready)
        const software = glass.GraphicsInfo.api === GraphicsInfo.Software
        tryVerify(() => !!findChild(glass, software ? "glassSoftware" : "glassOptics"))
        mouseMove(glass,120,40)
        tryVerify(() => glass.item.follows)
        test.motionAllowed = false
        verify(!glass.item.follows)
        verify(!!glass.item)
        glass.active = false
        tryCompare(glass,"item",null)
        test.motionAllowed = true
    }
}
