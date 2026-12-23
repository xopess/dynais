import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

ComboBox {
    required property var hostWindow
    id: combo
    leftPadding: 12
    rightPadding: 30
    verticalPadding: 8
    implicitHeight: Math.max(36, implicitContentHeight + topPadding + bottomPadding)

    contentItem: Text {
        text: combo.displayText
        color: hostWindow.textColor
        font.pixelSize: 13
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.Wrap
    }

    indicator: Text {
        x: combo.width - width - 12
        anchors.verticalCenter: parent.verticalCenter
        text: "▾"
        color: hostWindow.mutedColor
        font.pixelSize: 14
    }

    background: Rectangle {
        radius: 8
        color: combo.hovered ? hostWindow.hoverColor : hostWindow.fieldColor
        border.width: 1
        border.color: combo.activeFocus ? hostWindow.accentColor : hostWindow.lineColor
    }

    popup: Popup {
        y: combo.height + 4
        width: combo.width
        height: Math.min(320, list.contentHeight + topPadding + bottomPadding)
        padding: 4

        contentItem: ListView {
            id: list
            clip: true
            model: combo.popup.visible ? combo.delegateModel : null
            currentIndex: combo.highlightedIndex
            ScrollIndicator.vertical: ScrollIndicator {}
        }
        background: Rectangle {
            color: hostWindow.surfaceColor
            border.color: hostWindow.lineColor
            border.width: 1
            radius: 9
        }
    }

    delegate: ItemDelegate {
        id: option
        required property int index
        required property var modelData

        width: combo.width - combo.popup.leftPadding - combo.popup.rightPadding
        implicitHeight: Math.max(34, implicitContentHeight + topPadding + bottomPadding)
        verticalPadding: 6
        highlighted: combo.highlightedIndex === index
        text: combo.textRole ? modelData[combo.textRole] : String(modelData)
        contentItem: Text {
            text: option.text
            color: option.highlighted ? hostWindow.accentColor : hostWindow.textColor
            font.pixelSize: 13
            verticalAlignment: Text.AlignVCenter
            wrapMode: Text.Wrap
        }
        background: Rectangle {
            radius: 6
            color: option.highlighted ? hostWindow.selectionColor : "transparent"
        }
    }
}
