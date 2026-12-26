import QtQuick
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
    implicitHeight: Math.max(hostWindow.design.rowHeight, stepLayout.implicitHeight + 8)
    radius: Math.min(height / 2, hostWindow.design.controlRadius)
    color: "transparent"

    RowLayout {
        id: stepLayout
        anchors.fill: parent
        anchors.leftMargin: 16 * hostWindow.s
        anchors.rightMargin: 10 * hostWindow.s
        spacing: 8 * hostWindow.s

        Text {
            textFormat: Text.PlainText
            Layout.fillWidth: true
            text: spBox.label
            color: hostWindow.textColor
            font.pixelSize: hostWindow.design.body
            wrapMode: Text.WordWrap
        }

        Rectangle {
            radius: Math.min(height / 2, hostWindow.design.controlRadius)
            color: hostWindow.fieldColor
            border.width: 1 * hostWindow.s
            border.color: hostWindow.lineColor
            implicitWidth: stepPillRow.implicitWidth + 8
            implicitHeight: hostWindow.design.controlHeight

            RowLayout {
                id: stepPillRow
                anchors.centerIn: parent
                spacing: 2 * hostWindow.s

                M3Btn {
                    hostWindow: spBox.hostWindow
                    text: "−"
                    kind: "ghost"
                    implicitHeight: 28 * hostWindow.s
                    leftPadding: 10 * hostWindow.s
                    rightPadding: 10 * hostWindow.s
                    enabledBtn: spBox.curVal > spBox.fromVal
                    Accessible.name: spBox.label + " −"
                    onClicked: spBox.changedTo(Math.max(spBox.fromVal, spBox.curVal - spBox.stepVal))
                }

                Text {
                    textFormat: Text.PlainText
                    id: spValTxt
                    Layout.minimumWidth: 64 * hostWindow.s
                    horizontalAlignment: Text.AlignHCenter
                    text: spBox.curVal + spBox.suffix
                    color: hostWindow.design.accentText
                    font.pixelSize: 12 * hostWindow.s
                    font.weight: Font.DemiBold
                }

                M3Btn {
                    hostWindow: spBox.hostWindow
                    text: "+"
                    kind: "ghost"
                    implicitHeight: 28 * hostWindow.s
                    leftPadding: 10 * hostWindow.s
                    rightPadding: 10 * hostWindow.s
                    enabledBtn: spBox.curVal < spBox.toVal
                    Accessible.name: spBox.label + " +"
                    onClicked: spBox.changedTo(Math.min(spBox.toVal, spBox.curVal + spBox.stepVal))
                }
            }
        }
    }
}
