import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

Item {
    required property var hostWindow
    id: comboRow
    property string label: ""
    property var modelList: []
    property int currentIdx: 0
    signal picked(int idx, var option)

    readonly property bool useSegmented: comboRow.modelList && comboRow.modelList.length === 2
    Layout.fillWidth: true
    implicitHeight: fields.implicitHeight + 8

    GridLayout {
        id: fields
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        anchors.margins: 10
        columns: width >= 460 ? 2 : 1
        columnSpacing: 16
        rowSpacing: 8

        Label {
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            Layout.preferredWidth: fields.columns === 2 ? fields.width * 0.44 : fields.width
            text: comboRow.label
            color: hostWindow.textColor
            font.pixelSize: 13
            wrapMode: Text.WordWrap
        }

        // Sleek inline 2-option Segmented Control (zero dropdown clicks!)
        Rectangle {
            visible: comboRow.useSegmented
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            Layout.preferredWidth: fields.columns === 2 ? fields.width * 0.56 : fields.width
            implicitHeight: 36
            radius: 10
            color: hostWindow.fieldColor
            border.width: 1
            border.color: hostWindow.lineColor

            RowLayout {
                anchors.fill: parent
                anchors.margins: 3
                spacing: 3

                Repeater {
                    model: comboRow.useSegmented ? comboRow.modelList : []
                    delegate: Rectangle {
                        id: segBtn
                        required property int index
                        required property var modelData
                        readonly property bool active: comboRow.currentIdx === index
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        radius: 7
                        color: active ? hostWindow.accentColor : (segMa.containsMouse ? hostWindow.hoverColor : "transparent")
                        Behavior on color { enabled: !Settings.cfg.reduce_motion; ColorAnimation { duration: 120; easing.type: Easing.OutCubic } }

                        Text {
                            anchors.centerIn: parent
                            width: parent.width - 12
                            text: segBtn.modelData.label || ""
                            color: segBtn.active ? "#0d1320" : hostWindow.textColor
                            font.pixelSize: 12
                            font.weight: segBtn.active ? Font.DemiBold : Font.Normal
                            horizontalAlignment: Text.AlignHCenter
                            elide: Text.ElideRight
                        }

                        MouseArea {
                            id: segMa
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: comboRow.picked(segBtn.index, segBtn.modelData)
                        }
                    }
                }
            }
        }

        SettingsCombo {
            hostWindow: comboRow.hostWindow
            visible: !comboRow.useSegmented
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            Layout.preferredWidth: fields.columns === 2 ? fields.width * 0.56 : fields.width
            model: comboRow.modelList
            textRole: "label"
            currentIndex: comboRow.currentIdx
            Accessible.name: comboRow.label
            onActivated: function(index) { comboRow.picked(index, comboRow.modelList[index]); }
        }
    }
}
