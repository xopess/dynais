import QtQuick
import QtQuick.Window

Window {
    id: overlay
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
    visibility: Window.FullScreen
    color: "black"
    title: "DynaIS"
    onClosing: Studio.stop()
    Component.onCompleted: requestActivate()
    Shortcut { sequence: "Escape"; onActivated: Studio.stop() }
    Image {
        id: picture
        anchors.fill: parent
        source: Studio.preview
        cache: false
        asynchronous: true
        fillMode: Image.PreserveAspectFit
        onStatusChanged: if (status === Image.Error) Studio.stop()
    }
    MouseArea {
        id: selection
        LayoutMirroring.enabled: false
        anchors.centerIn: parent
        width: picture.paintedWidth
        height: picture.paintedHeight
        enabled: picture.status === Image.Ready
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        cursorShape: Qt.CrossCursor
        property real sx
        property real sy
        onPressed: function(mouse) {
            if (mouse.button === Qt.RightButton) { Studio.stop(); return }
            sx = mouse.x
            sy = mouse.y
        }
        onReleased: function(mouse) {
            if (mouse.button !== Qt.LeftButton) return
            if (Studio.operation === "picker") Studio.select(sx/width,sy/height,0,0)
            else Studio.select(box.x/width,box.y/height,box.width/width,box.height/height)
        }
        Rectangle {
            id: box
            visible: selection.pressed && Studio.operation !== "picker"
            readonly property real endX: Math.max(0,Math.min(selection.width,selection.mouseX))
            readonly property real endY: Math.max(0,Math.min(selection.height,selection.mouseY))
            x: Math.min(selection.sx,endX)
            y: Math.min(selection.sy,endY)
            width: Math.abs(selection.sx-endX)
            height: Math.abs(selection.sy-endY)
            color: "#2254a4ff"
            border.width: 2
            border.color: "white"
        }
    }
}
