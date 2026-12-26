import QtQuick

// Keep navigation geometry identical in Control Center and its settings preview.
Row {
    id: pager
    required property var look
    required property real unit
    required property color ink
    required property color accent
    required property var tabs
    required property bool rtl
    required property int current
    property bool animate: false
    property var titleFor: null
    signal selected(int page)
    spacing: 7 * unit
    component Arrow: Text {
        required property int step
        readonly property int destination: pager.current + step
        anchors.verticalCenter: parent.verticalCenter
        textFormat: Text.PlainText
        text: (step < 0) !== pager.rtl ? "‹" : "›"
        color: destination >= 0 && destination < pager.tabs.length ? pager.ink : Qt.rgba(1,1,1,0.24)
        font.pixelSize: 13 * pager.unit
        font.bold: true
        MouseArea {
            anchors.fill: parent
            anchors.margins: -3 * pager.unit
            enabled: !!pager.titleFor && parent.destination >= 0 && parent.destination < pager.tabs.length
            onClicked: pager.selected(parent.destination)
        }
    }
    Arrow { step: -1 }
    Row {
        anchors.verticalCenter: parent.verticalCenter
        spacing: 5 * pager.unit
        Repeater {
            model: pager.tabs
            Rectangle {
                id: dot
                required property int index
                required property string modelData
                readonly property bool chosen: pager.current === index
                width: (chosen ? 16 : 6) * pager.unit
                height: 6 * pager.unit
                radius: pager.look.win10 ? 0 : height / 2
                color: chosen ? pager.accent : Qt.rgba(1,1,1,0.48)
                Behavior on width { enabled: pager.animate; NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
                border.width: activeFocus ? pager.unit : 0
                border.color: pager.look.inkOn(color)
                activeFocusOnTab: !!pager.titleFor
                Accessible.ignored: !pager.titleFor
                Accessible.role: Accessible.PageTab
                Accessible.name: pager.titleFor ? pager.titleFor(modelData) : ""
                Accessible.selected: chosen
                Accessible.onPressAction: pager.selected(index)
                Keys.onSpacePressed: pager.selected(index)
                Keys.onReturnPressed: pager.selected(index)
                MouseArea {
                    anchors.fill: parent
                    anchors.margins: -2.5 * pager.unit
                    anchors.topMargin: -5 * pager.unit
                    anchors.bottomMargin: -5 * pager.unit
                    enabled: !!pager.titleFor
                    onClicked: pager.selected(dot.index)
                }
            }
        }
    }
    Arrow { step: 1 }
}
