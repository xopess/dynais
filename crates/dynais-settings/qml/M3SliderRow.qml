import QtQuick
import QtQuick.Templates as T
import QtQuick.Layouts
import QtQuick.Window

Rectangle {
    required property var hostWindow
    id: sldBox
    property string label: ""
    property int fromVal: 0
    property int toVal: 100
    property int curVal: 50
    property string suffix: ""
    property string prefix: ""
    signal movedTo(int val)

    Layout.fillWidth: true
    readonly property var look: hostWindow.look
    readonly property real u: hostWindow.s
    implicitHeight: sliderColumn.implicitHeight + 16 * u
    radius: hostWindow.design.controlRadius
    color: "transparent"

    ColumnLayout {
        id: sliderColumn
        anchors.fill: parent
        anchors.leftMargin: 16 * hostWindow.s
        anchors.rightMargin: 16 * hostWindow.s
        anchors.topMargin: 8 * hostWindow.s
        anchors.bottomMargin: 8 * hostWindow.s
        spacing: 4 * hostWindow.s

        RowLayout {
            Layout.fillWidth: true
            Text {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                text: sldBox.label
                color: hostWindow.textColor
                font.pixelSize: hostWindow.design.body
                wrapMode: Text.WordWrap
            }
            Rectangle {
                radius: Math.min(height / 2, hostWindow.design.controlRadius)
                color: hostWindow.selectionColor
                implicitWidth: valTxt.implicitWidth + 18
                implicitHeight: 22 * hostWindow.s
                Text {
                    textFormat: Text.PlainText
                    id: valTxt
                    anchors.centerIn: parent
                    text: sldBox.prefix + Math.round(sldCtrl.value) + sldBox.suffix
                    color: hostWindow.design.accentText
                    font.pixelSize: 12 * hostWindow.s
                    font.bold: true
                }
            }
        }

        T.Slider {
            id: sldCtrl
            Layout.fillWidth: true
            objectName: "settingsSlider"
            padding: 0
            hoverEnabled: true
            focusPolicy: Qt.StrongFocus
            implicitWidth: 200 * sldBox.u
            implicitHeight: Math.max(26 * sldBox.u, sldBox.look.trackHeight * sldBox.u)
            Accessible.name: sldBox.label
            from: sldBox.fromVal
            to: sldBox.toVal
            stepSize: 1
            value: sldBox.curVal
            onMoved: sldBox.movedTo(Math.round(value))

            background: Rectangle {
                x: sldCtrl.leftPadding
                y: sldCtrl.topPadding + sldCtrl.availableHeight / 2 - height / 2
                implicitWidth: 200 * sldBox.u
                implicitHeight: (sldBox.look.classic ? 6 : sldBox.look.trackHeight) * sldBox.u
                width: sldCtrl.availableWidth
                height: implicitHeight
                radius: sldBox.look.win10 ? 0 : height / 2
                color: hostWindow.look.glass ? hostWindow.look.glassTrack : (hostWindow.look.light ? "#c4cedd" : "#51596a")
                border.width: hostWindow.look.glass ? sldBox.u : 0
                border.color: hostWindow.look.glassRim

                Rectangle {
                    anchors.left: parent.left
                    width: sldBox.look.hyper ? Math.min(parent.width, Math.max(height, sldCtrl.position * parent.width))
                                              : sldCtrl.position * parent.width
                    height: parent.height
                    color: hostWindow.accentColor
                    radius: Math.min(width / 2, parent.radius)
                }
                Rectangle {
                    visible: sldBox.look.hyper
                    anchors.fill: parent
                    radius: parent.radius
                    border.width: sldBox.u
                    color: "transparent"
                    border.color: hostWindow.lineColor
                }
            }
            handle: Rectangle {
                readonly property real inset: sldBox.look.hyper ? 9 * sldBox.u : 0
                x: sldCtrl.leftPadding + inset + sldCtrl.visualPosition * (sldCtrl.availableWidth - width - 2 * inset)
                y: sldCtrl.topPadding + sldCtrl.availableHeight / 2 - height / 2
                implicitWidth: (sldBox.look.win10 ? 8 : sldBox.look.hyper ? 5 : sldBox.look.one ? 22 : 20) * sldBox.u
                implicitHeight: sldBox.look.win10 ? 24 * sldBox.u : sldBox.look.hyper ? 16 * sldBox.u : width
                radius: sldBox.look.win10 ? 0 : width / 2
                color: sldBox.look.win10 ? hostWindow.accentColor : "#ffffff"
                border.color: sldCtrl.visualFocus ? hostWindow.textColor : hostWindow.design.outline
                border.width: sldCtrl.visualFocus ? 2 * sldBox.u : sldBox.look.win10 ? 0 : sldBox.u
                Rectangle {
                    visible: sldBox.look.win11
                    anchors.centerIn: parent
                    width: (sldCtrl.pressed ? 9 : sldCtrl.hovered ? 14 : 11) * sldBox.u
                    height: width
                    radius: width / 2
                    color: hostWindow.look.light ? hostWindow.accentColor : Qt.darker(hostWindow.accentColor,1.7)
                }
            }
        }
    }
}
