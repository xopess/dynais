import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

M3Card {
    id: picker
    readonly property bool hasWidgets: (Settings.widgetState.items || []).some(item => item.enabled)
    Component.onCompleted: if (!Settings.widgetState.busy) Settings.widgetCommand("list", "", "", "")
    cardTitle: hostWindow.t("island_styles", "Ada ve kontrol merkezi stilleri")
    Flow {
        id: options
        Layout.fillWidth: true
        Layout.preferredWidth: 1
        spacing: 10
        Repeater {
            model: [
                { key: "classic", name: "DynaIS" }, { key: "hyper", name: "HyperOS 4" },
                { key: "one", name: "One UI" }, { key: "win11", name: "Windows 11" },
                { key: "win10", name: "Windows 10" }
            ]
            delegate: AbstractButton {
                id: choice
                required property int index
                required property var modelData
                objectName: "style-" + modelData.key
                readonly property int perRow: options.width >= 504 ? (index < 3 ? 3 : 2) :
                    options.width >= 320 && index < 4 ? 2 : 1
                width: Math.floor((options.width - (perRow - 1) * options.spacing) / perRow)
                height: 224
                hoverEnabled: true
                checked: Settings.cfg.island_style === modelData.key
                text: modelData.name
                Accessible.name: text
                Accessible.role: Accessible.RadioButton
                Accessible.checked: checked
                onClicked: Settings.setStrKey("island_style", modelData.key)
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                background: Rectangle {
                    PointerReveal { shell: picker.hostWindow }
                    color: choice.checked ? picker.hostWindow.selectionColor :
                        choice.hovered ? picker.hostWindow.hoverColor : picker.hostWindow.fieldColor
                    border.width: choice.checked || choice.activeFocus ? 2 : 1
                    border.color: choice.checked || choice.activeFocus ? picker.hostWindow.accentColor : picker.hostWindow.lineColor
                    radius: Math.min(height / 2, picker.hostWindow.design.controlRadius)
                }
                contentItem: Item {
                    StylePreview {
                        anchors.fill: parent
                        anchors.margins: 9
                        anchors.bottomMargin: 35
                        hasWidgets: picker.hasWidgets
                        styleKey: choice.modelData.key
                        colors: !Settings.cfg.auto_theme ? Settings.cfg.style_palettes[choice.index] :
                                Settings.systemLight ? ["#f1f5fc","#1155a9","#132036"] : ["#10141e","#88bfff","#f6f9ff"]
                        profile: Settings.cfg.style_layouts[choice.index]
                    }
                    Text {
                        textFormat: Text.PlainText
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: 9
                        text: choice.text
                        color: picker.hostWindow.textColor
                        font.pixelSize: 13
                        font.weight: choice.checked ? Font.Bold : Font.Medium
                    }
                }
            }
        }
    }
}
