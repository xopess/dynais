import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

Rectangle {
    required property var hostWindow
    id: spBox
    property string label: ""
    property int fromVal: 0
    property int toVal: 10000
    property int stepVal: 1
    property int curVal: 10
    property string suffix: ""
    signal changedTo(int val)

    Layout.fillWidth: true
    implicitHeight: Math.max(46, stepLayout.implicitHeight + 8)
    radius: 8
    color: "transparent"

    RowLayout {
        id: stepLayout
        anchors.fill: parent
        anchors.leftMargin: 16
        anchors.rightMargin: 10
        spacing: 8

        Text {
            Layout.fillWidth: true
            text: spBox.label
            color: hostWindow.textColor
            font.pixelSize: 13
            wrapMode: Text.WordWrap
        }

        Rectangle {
            radius: 10
            color: hostWindow.fieldColor
            border.width: 1
            border.color: hostWindow.lineColor
            implicitWidth: stepPillRow.implicitWidth + 8
            implicitHeight: 34

            RowLayout {
                id: stepPillRow
                anchors.centerIn: parent
                spacing: 2

                M3Btn {
                    hostWindow: spBox.hostWindow
                    text: "−"
                    kind: "ghost"
                    implicitHeight: 28
                    leftPadding: 10
                    rightPadding: 10
                    enabledBtn: spBox.curVal > spBox.fromVal
                    Accessible.name: spBox.label + " −"
                    onClicked: spBox.changedTo(Math.max(spBox.fromVal, spBox.curVal - spBox.stepVal))
                }

                Text {
                    id: spValTxt
                    Layout.minimumWidth: 64
                    horizontalAlignment: Text.AlignHCenter
                    text: spBox.curVal + spBox.suffix
                    color: hostWindow.accentColor
                    font.pixelSize: 12
                    font.weight: Font.DemiBold
                }

                M3Btn {
                    hostWindow: spBox.hostWindow
                    text: "+"
                    kind: "ghost"
                    implicitHeight: 28
                    leftPadding: 10
                    rightPadding: 10
                    enabledBtn: spBox.curVal < spBox.toVal
                    Accessible.name: spBox.label + " +"
                    onClicked: spBox.changedTo(Math.min(spBox.toVal, spBox.curVal + spBox.stepVal))
                }
            }
        }
    }
}
