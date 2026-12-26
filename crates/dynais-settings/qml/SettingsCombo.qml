import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

ComboBox {
    required property var hostWindow
    id: combo
    required property int selection
    currentIndex: selection
    required property string fieldLabel
    required property string emptyText
    Accessible.name: fieldLabel
    // A custom palette has no current model row, even if Qt selects index zero.
    displayText: emptyText.length ? (model[selection]?.label || emptyText) : currentText
    leftPadding: (mirrored ? 30 : 12) * hostWindow.s
    rightPadding: (mirrored ? 12 : 30) * hostWindow.s
    verticalPadding: 8 * hostWindow.s
    implicitHeight: Math.max(hostWindow.design.controlHeight, implicitContentHeight + topPadding + bottomPadding)

    contentItem: Text {
        textFormat: Text.PlainText
        text: combo.displayText
        color: hostWindow.textColor
        font.pixelSize: hostWindow.design.body
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.Wrap
    }

    indicator: Text {
        x: combo.mirrored ? 12 * hostWindow.s : combo.width - width - 12 * hostWindow.s
        anchors.verticalCenter: parent.verticalCenter
        text: "▾"
        color: hostWindow.mutedColor
        font.pixelSize: 14 * hostWindow.s
    }

    background: Rectangle {
        radius: Math.min(height / 2, hostWindow.design.controlRadius)
        PointerReveal { shell: combo.hostWindow }
        color: combo.hovered ? hostWindow.hoverColor : hostWindow.fieldColor
        border.width: 1 * hostWindow.s
        border.color: combo.activeFocus ? hostWindow.accentColor : hostWindow.lineColor
    }

    popup: Popup {
        y: combo.height + 4
        width: combo.width
        height: Math.min(320, list.contentHeight + topPadding + bottomPadding)
        padding: 4 * hostWindow.s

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
            border.width: 1 * hostWindow.s
            radius: Math.min(height / 2, hostWindow.design.controlRadius)
        }
    }

    delegate: ItemDelegate {
        id: option
        required property int index
        required property var modelData

        width: combo.width - combo.popup.leftPadding - combo.popup.rightPadding
        implicitHeight: Math.max(34, implicitContentHeight + topPadding + bottomPadding)
        verticalPadding: 6 * hostWindow.s
        highlighted: combo.highlightedIndex === index
        text: combo.textRole ? modelData[combo.textRole] : String(modelData)
        contentItem: Text {
            textFormat: Text.PlainText
            text: option.text
            color: option.highlighted ? hostWindow.design.accentText : hostWindow.textColor
            font.pixelSize: hostWindow.design.body
            verticalAlignment: Text.AlignVCenter
            wrapMode: Text.Wrap
        }
        background: Rectangle {
            radius: Math.min(height / 2, hostWindow.design.controlRadius)
            color: option.highlighted ? hostWindow.selectionColor : "transparent"
        }
    }
}
