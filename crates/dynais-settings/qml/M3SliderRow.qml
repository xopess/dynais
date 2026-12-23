import QtQuick
import QtQuick.Controls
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
    implicitHeight: 68
    radius: 8
    color: "transparent"

    ColumnLayout {
        anchors.fill: parent
        anchors.leftMargin: 16
        anchors.rightMargin: 16
        anchors.topMargin: 8
        anchors.bottomMargin: 8
        spacing: 4

        RowLayout {
            Layout.fillWidth: true
            Text {
                Layout.fillWidth: true
                text: sldBox.label
                color: hostWindow.textColor
                font.pixelSize: 13
                wrapMode: Text.WordWrap
            }
            Rectangle {
                radius: 9
                color: hostWindow.selectionColor
                implicitWidth: valTxt.implicitWidth + 18
                implicitHeight: 22
                Text {
                    id: valTxt
                    anchors.centerIn: parent
                    text: sldBox.prefix + Math.round(sldCtrl.value) + sldBox.suffix
                    color: hostWindow.accentColor
                    font.pixelSize: 12
                    font.bold: true
                }
            }
        }

        Slider {
            id: sldCtrl
            Layout.fillWidth: true
            Accessible.name: sldBox.label
            from: sldBox.fromVal
            to: sldBox.toVal
            stepSize: 1
            value: sldBox.curVal
            onMoved: sldBox.movedTo(Math.round(value))

            background: Rectangle {
                x: sldCtrl.leftPadding
                y: sldCtrl.topPadding + sldCtrl.availableHeight / 2 - height / 2
                implicitWidth: 200
                implicitHeight: 5
                width: sldCtrl.availableWidth
                height: implicitHeight
                radius: 2.5
                color: "#263041"

                Rectangle {
                    anchors.left: parent.left
                    width: sldCtrl.position * parent.width
                    height: parent.height
                    color: hostWindow.accentColor
                    radius: 2.5
                }
            }
            handle: Rectangle {
                x: sldCtrl.leftPadding + sldCtrl.visualPosition * (sldCtrl.availableWidth - width)
                y: sldCtrl.topPadding + sldCtrl.availableHeight / 2 - height / 2
                implicitWidth: sldCtrl.pressed ? 18 : 16
                implicitHeight: sldCtrl.pressed ? 18 : 16
                radius: width / 2
                color: sldCtrl.pressed ? "#ffffff" : hostWindow.accentColor
                border.color: "#0c0f14"
                border.width: 2
            }
        }
    }
}
