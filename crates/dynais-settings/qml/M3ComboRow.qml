import QtQuick
import QtQuick.Layouts
import QtQuick.Window

Item {
    required property var hostWindow
    id: comboRow
    property string label: ""
    property var modelList: []
    property int currentIdx: 0
    property string emptyText: ""
    signal picked(int idx, var option)

    readonly property bool useSegmented: comboRow.modelList && comboRow.modelList.length === 2
    Layout.fillWidth: true
    implicitHeight: fields.implicitHeight + 8

    GridLayout {
        id: fields
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        anchors.margins: 10 * hostWindow.s
        columns: width >= 460 ? 2 : 1
        columnSpacing: 16 * hostWindow.s
        rowSpacing: 8 * hostWindow.s

        Text {
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            Layout.preferredWidth: fields.columns === 2 ? fields.width * 0.44 : fields.width
            textFormat: Text.PlainText
            text: comboRow.label
            color: hostWindow.textColor
            font.pixelSize: hostWindow.design.body
            wrapMode: Text.WordWrap
        }

        // Sleek inline 2-option Segmented Control (zero dropdown clicks!)
        Rectangle {
            visible: comboRow.useSegmented
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            Layout.preferredWidth: fields.columns === 2 ? fields.width * 0.56 : fields.width
            implicitHeight: hostWindow.design.controlHeight
            radius: Math.min(height / 2, hostWindow.design.controlRadius)
            color: hostWindow.fieldColor
            border.width: 1 * hostWindow.s
            border.color: hostWindow.lineColor

            RowLayout {
                anchors.fill: parent
                anchors.margins: 3 * hostWindow.s
                spacing: 3 * hostWindow.s

                Repeater {
                    model: comboRow.useSegmented ? comboRow.modelList : []
                    delegate: Rectangle {
                        id: segBtn
                        required property int index
                        required property var modelData
                        readonly property bool active: comboRow.currentIdx === index
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        activeFocusOnTab: true
                        Accessible.role: Accessible.RadioButton
                        Accessible.name: modelData.label
                        Accessible.checked: active
                        Accessible.onPressAction: comboRow.picked(index, modelData)
                        Keys.onSpacePressed: comboRow.picked(index, modelData)
                        Keys.onReturnPressed: comboRow.picked(index, modelData)
                        border.width: activeFocus ? 1 : 0
                        border.color: active ? hostWindow.look.inkOn(hostWindow.accentColor) : hostWindow.textColor
                        radius: Math.min(height / 2, hostWindow.design.controlRadius)
                        PointerReveal { shell: comboRow.hostWindow }
                        color: active ? hostWindow.accentColor : (segMa.containsMouse ? hostWindow.hoverColor : "transparent")
                        Behavior on color { enabled: !Settings.cfg.reduce_motion; ColorAnimation { duration: 120; easing.type: Easing.OutCubic } }

                        Text {
                            textFormat: Text.PlainText
                            anchors.centerIn: parent
                            width: parent.width - 12
                            text: segBtn.modelData.label || ""
                            color: segBtn.active ? hostWindow.look.inkOn(hostWindow.accentColor) : hostWindow.textColor
                            font.pixelSize: 12 * hostWindow.s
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

        ComboLoader {
            active: !comboRow.useSegmented
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            Layout.preferredWidth: fields.columns === 2 ? fields.width * 0.56 : fields.width
            hostWindow: comboRow.hostWindow
            options: comboRow.modelList
            selection: comboRow.currentIdx
            label: comboRow.label
            emptyText: comboRow.emptyText
            onPicked: function(index) { comboRow.picked(index, comboRow.modelList[index]) }
        }
    }
}
