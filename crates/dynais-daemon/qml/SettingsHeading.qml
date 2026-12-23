import QtQuick
import QtQuick.Window

Text {
    required property var hostWindow
    id: viewRoot
    width: parent.width
    topPadding: 4 * hostWindow.s
    bottomPadding: 2 * hostWindow.s
    color: hostWindow.accentCol
    font.bold: true
    font.pixelSize: 11 * hostWindow.s
}
