import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

ColumnLayout {
    required property var hostWindow
    id: viewRoot
    Component.onCompleted: Settings.loadInstalledApps()
    spacing: 16

    M3Card {
        hostWindow: viewRoot.hostWindow
        cardTitle: hostWindow.t("settings_shortcut_list", "Hızlı Başlatıcılar")
        cardSub: hostWindow.t("sc_card_sub", "Kontrol Merkezi üzerindeki hızlı başlatıcılar")

        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("sc_show_labels", "Uygulamaların altındaki yazıyı göster")
            checked: Settings.cfg.show_shortcut_labels !== false
            onToggled: Settings.setBoolKey("show_shortcut_labels", checked)
        }

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 12 + Math.max(1, Math.min(3, Settings.shortcuts.length)) * 49
            radius: Math.min(height / 2, hostWindow.design.controlRadius)
            color: hostWindow.sidebarColor
            border.width: 1
            border.color: hostWindow.lineColor

            Label {
                anchors.centerIn: parent
                visible: Settings.shortcuts.length === 0
                text: hostWindow.t("settings_shortcuts_empty", "Henüz kısayol yok")
                color: hostWindow.mutedColor
                font.pixelSize: 13
            }

            ListView {
                id: scListView
                anchors.fill: parent
                anchors.margins: 6
                clip: true
                spacing: 3
                model: Settings.shortcuts

                ScrollIndicator.vertical: ScrollIndicator {}
                currentIndex: hostWindow.selectedScRow

                delegate: ItemDelegate {
                    id: shortcutRow
                    required property int index
                    required property var modelData

                    width: scListView.width
                    implicitHeight: 46
                    highlighted: hostWindow.selectedScRow === index
                    text: modelData.name
                    Accessible.description: modelData.cmd
                    Accessible.selected: highlighted
                    onClicked: {
                        hostWindow.selectedScRow = index;
                        hostWindow.scNameDraft = modelData.name;
                        hostWindow.scIconDraft = modelData.icon;
                        hostWindow.scCmdDraft = modelData.cmd;
                    }

                    contentItem: ColumnLayout {
                        spacing: 2

                        Text {
                            textFormat: Text.PlainText
                            Layout.fillWidth: true
                            text: shortcutRow.text
                            color: shortcutRow.highlighted ? hostWindow.accentColor : hostWindow.textColor
                            font.pixelSize: 13
                            font.weight: Font.DemiBold
                            elide: Text.ElideRight
                        }
                        Text {
                            textFormat: Text.PlainText
                            Layout.fillWidth: true
                            text: shortcutRow.modelData.cmd
                            color: hostWindow.mutedColor
                            font.pixelSize: 12
                            elide: Text.ElideRight
                        }
                    }

                    background: Rectangle {
                        radius: Math.min(height / 2, hostWindow.design.controlRadius)
                        color: shortcutRow.highlighted ? hostWindow.selectionColor
                              : shortcutRow.hovered ? hostWindow.hoverColor : "transparent"
                        border.width: shortcutRow.visualFocus ? 1 : 0
                        border.color: hostWindow.accentColor
                    }
                }
            }
        }

        ActionGrid {
            hostWindow: viewRoot.hostWindow
            ActionButton {
                hostWindow: viewRoot.hostWindow
                text: hostWindow.t("btn_move_up", "Yukarı Taşı")
                kind: "outline"
                enabledBtn: hostWindow.selectedScRow > 0
                onClicked: { Settings.moveShortcut(hostWindow.selectedScRow, -1); hostWindow.selectedScRow -= 1; }
            }
            ActionButton {
                hostWindow: viewRoot.hostWindow
                text: hostWindow.t("btn_move_down", "Aşağı Taşı")
                kind: "outline"
                enabledBtn: hostWindow.selectedScRow >= 0 && hostWindow.selectedScRow + 1 < Settings.shortcuts.length
                onClicked: { Settings.moveShortcut(hostWindow.selectedScRow, 1); hostWindow.selectedScRow += 1; }
            }
            ActionButton {
                hostWindow: viewRoot.hostWindow
                text: hostWindow.t("btn_delete_sel", "Seçiliyi Sil")
                kind: "error"
                enabledBtn: hostWindow.selectedScRow >= 0
                onClicked: { Settings.deleteShortcut(hostWindow.selectedScRow); hostWindow.selectedScRow = -1; }
            }
            ActionButton {
                hostWindow: viewRoot.hostWindow
                text: hostWindow.t("btn_defaults", "Varsayılanlar")
                kind: "outline"
                onClicked: { Settings.resetShortcuts(); hostWindow.selectedScRow = -1; }
            }
        }
    }

    M3Card {
        hostWindow: viewRoot.hostWindow
        cardTitle: hostWindow.t("sc_add_title", "Kısayol Ekle veya Düzenle")
        cardSub: hostWindow.t("sc_add_sub", "Yüklü uygulamalardan seçin veya komut yazın")

        M3ComboRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("settings_installed_apps", "Yüklü Uygulamalar")
            modelList: Settings.installedApps
            currentIdx: 0
            onPicked: function(_, item) {
                if (item && item.cmd) {
                    hostWindow.scNameDraft = String(item.name || "").slice(0, 16);
                    hostWindow.scIconDraft = String(item.icon || "application-x-executable");
                    hostWindow.scCmdDraft = String(item.cmd);
                }
            }
        }

        ActionGrid {
            hostWindow: viewRoot.hostWindow
            ShortcutField {
                hostWindow: viewRoot.hostWindow
                label: hostWindow.t("sc_name_ph", "Kısayol Adı")
                value: hostWindow.scNameDraft
                onEdited: function(entered) { hostWindow.scNameDraft = entered; }
            }
            ShortcutField {
                hostWindow: viewRoot.hostWindow
                label: hostWindow.t("sc_icon_ph", "İkon Adı")
                value: hostWindow.scIconDraft
                onEdited: function(entered) { hostWindow.scIconDraft = entered; }
            }
            ShortcutField {
                hostWindow: viewRoot.hostWindow
                Layout.columnSpan: parent.columns
                label: hostWindow.t("settings_shortcut_command", "Komut")
                value: hostWindow.scCmdDraft
                onEdited: function(entered) { hostWindow.scCmdDraft = entered; }
            }
        }

        ActionGrid {
            hostWindow: viewRoot.hostWindow
            ActionButton {
                hostWindow: viewRoot.hostWindow
                text: hostWindow.t("btn_update_sel", "Seçiliyi Güncelle")
                kind: "tonal"
                enabledBtn: hostWindow.selectedScRow >= 0 && hostWindow.scCmdDraft.trim() !== ""
                onClicked: Settings.updateShortcut(hostWindow.selectedScRow, hostWindow.scNameDraft, hostWindow.scIconDraft, hostWindow.scCmdDraft)
            }
            ActionButton {
                hostWindow: viewRoot.hostWindow
                text: hostWindow.t("btn_add_new", "Yeni Kısayol Ekle")
                kind: "filled"
                enabledBtn: hostWindow.scCmdDraft.trim() !== ""
                onClicked: Settings.addShortcut(hostWindow.scNameDraft, hostWindow.scIconDraft, hostWindow.scCmdDraft)
            }
        }
    }
}
