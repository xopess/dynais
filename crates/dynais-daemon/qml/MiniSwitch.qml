import QtQuick
import QtQuick.Window

Rectangle {
    required property var hostWindow
    id: msw
    property bool checked: false
    signal toggled()
    activeFocusOnTab: enabled && visible
    Accessible.role: Accessible.CheckBox
    Accessible.checkable: true
    Accessible.checked: checked
    Accessible.onPressAction: toggled()
    Keys.onSpacePressed: toggled()
    Keys.onReturnPressed: toggled()
    Keys.onEnterPressed: toggled()
    border.width: activeFocus || hostWindow.look.glass ? hostWindow.s : 0
    border.color: activeFocus ? (checked ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor) : hostWindow.look.glassRim
    width: 34 * hostWindow.s
    height: 18 * hostWindow.s
    radius: hostWindow.look.win10 ? 0 : 9 * hostWindow.s
    color: checked ? hostWindow.look.glassTint(hostWindow.accentCol, 0.85) : (hostWindow.look.glass ? hostWindow.look.glassTrack : Qt.rgba(1, 1, 1, 0.16))
    Behavior on color { enabled: !Bridge.reduceMotion; ColorAnimation { duration: 140; easing.type: Easing.OutCubic } }

    Rectangle {
        anchors.fill: parent
        visible: msw.hostWindow.look.glass
        radius: parent.radius
        gradient: Gradient {
            GradientStop { position: 0.0; color: msw.hostWindow.look.glassTopSheen }
            GradientStop { position: 0.45; color: "transparent" }
            GradientStop { position: 1.0; color: msw.hostWindow.look.glassBottomSheen }
        }
    }

    Rectangle {
        width: 14 * hostWindow.s
        height: 14 * hostWindow.s
        radius: hostWindow.look.win10 ? 0 : 7 * hostWindow.s
        y: 2 * hostWindow.s
        x: msw.checked !== Bridge.rtl ? (msw.width - width - 2 * hostWindow.s) : (2 * hostWindow.s)
        color: msw.checked ? hostWindow.look.inkOn(hostWindow.accentCol) : "#cbd5e1"
        Behavior on x { enabled: !Bridge.reduceMotion; NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
    }

    MouseArea {
        anchors.fill: parent
        onClicked: msw.toggled()
    }
}
