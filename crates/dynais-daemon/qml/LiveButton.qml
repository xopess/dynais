import QtQuick
Rectangle {
    id: button
    required property var hostWindow
    required property string label
    property bool highlighted: false
    property bool preview: false
    property color ink: highlighted ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
    activeFocusOnTab: enabled && visible
    Keys.onReturnPressed: clicked()
    Keys.onSpacePressed: clicked()
    Keys.onEnterPressed: clicked()
    border.width: activeFocus ? hostWindow.s : 0
    border.color: ink
    property QtObject hitMask: null
    signal clicked()
    height: 27 * hostWindow.s
    radius: hostWindow.look.win10 ? 0 : height * 0.36
    opacity: enabled ? 1 : 0.45
    color: highlighted ? hostWindow.look.glassTint(hostWindow.accentCol)
        : hostWindow.look.glass ? (pointer.containsMouse ? hostWindow.look.glassHover : hostWindow.look.glassFill)
        : hostWindow.look.light ?
        Qt.rgba(0.09, 0.23, 0.46, pointer.containsMouse ? 0.22 : 0.12) :
        Qt.rgba(1, 1, 1, pointer.containsMouse ? 0.17 : 0.09)
    Accessible.role: Accessible.Button
    Accessible.name: label
    Accessible.onPressAction: if (enabled) clicked()
    PointerReveal { shell: button.hostWindow }
    Text {
        anchors.fill: parent
        anchors.margins: 3 * button.hostWindow.s
        text: button.label
        textFormat: Text.PlainText
        color: button.ink
        font.pixelSize: 11 * button.hostWindow.s
        font.bold: button.highlighted
        minimumPixelSize: 8 * button.hostWindow.s
        fontSizeMode: button.preview ? Text.FixedSize : Text.Fit
        elide: Text.ElideRight
        horizontalAlignment: button.preview ? Text.AlignLeft : Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
    }
    MouseArea {
        id: pointer
        containmentMask: button.hitMask
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: button.clicked()
    }
}
