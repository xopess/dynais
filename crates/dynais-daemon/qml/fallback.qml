import QtQuick
import QtQuick.Window

IslandWindow {
    x: Bridge.screenGeomX + Math.round((Bridge.screenGeomW - width) / 2)
    y: Bridge.screenGeomY + (Bridge.fullscreenActive ? 0 : Bridge.screenTopInset)
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.Tool | Qt.BypassWindowManagerHint
           | (Bridge.fullscreenActive ? Qt.WindowDoesNotAcceptFocus : 0)
           | (Bridge.gamePointerGrabbed ? Qt.WindowTransparentForInput : 0)
}
