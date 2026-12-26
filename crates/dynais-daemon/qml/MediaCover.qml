import QtQuick
import QtQuick.Window

Rectangle {
    required property var hostWindow
    id: cover
    property real artInset: 0
    property real fallbackIconSize: 16
    readonly property string artUrl: Bridge.trackArt !== "" ? Bridge.trackArt : Bridge.playerIconUrl

    radius: hostWindow.look.win10 ? 0 : width * 0.29
    color: Qt.rgba(1, 1, 1, 0.10)

    Image {
        id: art
        anchors.fill: parent
        anchors.margins: cover.artInset
        source: cover.artUrl !== "" ? "image://media-cover/" + encodeURIComponent(cover.artUrl) : ""
        asynchronous: true
        sourceSize: hostWindow.coverThumbnailSize
        visible: status === Image.Ready && implicitWidth > 1
    }

    SysIcon {
        hostWindow: cover.hostWindow
        anchors.centerIn: parent
        kind: "music"
        iconColor: hostWindow.accentCol
        width: cover.fallbackIconSize
        height: width
        visible: !art.visible
    }
}
