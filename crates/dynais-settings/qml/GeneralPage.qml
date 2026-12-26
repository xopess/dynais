import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

ColumnLayout {
    required property var hostWindow
    id: viewRoot
    spacing: 16

    M3Card {
        hostWindow: viewRoot.hostWindow
        cardTitle: hostWindow.t("desk_clip", "")
        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("desk_keep", "")
            checked: Settings.cfg.clipboard_history === true
            onToggled: Settings.setBoolKey("clipboard_history", checked)
        }
        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("desk_disk", "")
            enabled: Settings.cfg.clipboard_history === true
            checked: enabled && Settings.cfg.clipboard_persist === true
            onToggled: Settings.setBoolKey("clipboard_persist", checked)
        }
    }

    M3Card {
        hostWindow: viewRoot.hostWindow
        cardTitle: hostWindow.t("lang_card_title", "Uygulama Dili")
        cardSub: hostWindow.t("lang_card_sub", "Uygulama arayüz dili")

        M3ComboRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("lbl_language", "Arayüz Dili")
            modelList: Settings.languages
            currentIdx: {
                var cur = Settings.cfg.language || "tr";
                for (let i = 0; i < Settings.languages.length; i++) {
                    if (Settings.languages[i].value === cur) return i;
                }
                return 0;
            }
            onPicked: function(_, item) { Settings.selectLanguage(String(item.value)); }
        }
    }

    M3Card {
        hostWindow: viewRoot.hostWindow
        cardTitle: hostWindow.t("service_title", "DynaIS servisi")

        ActionButton {
            hostWindow: viewRoot.hostWindow
            objectName: "restartServiceButton"
            text: hostWindow.t("service_restart", "Servisi yeniden başlat")
            enabledBtn: Settings.restartStatus !== "service_restarting"
            onClicked: Settings.restartService()
        }
        Text {
            textFormat: Text.PlainText
            Layout.fillWidth: true
            visible: Settings.restartStatus !== ""
            Accessible.role: Accessible.StaticText
            Accessible.name: text
            text: visible ? hostWindow.t(Settings.restartStatus, "") : ""
            color: hostWindow.textColor
            wrapMode: Text.WordWrap
        }
    }


    M3Card {
        hostWindow: viewRoot.hostWindow
        cardTitle: hostWindow.t("backup_card_title", "Ayarları Yedekle ve Geri Yükle")
        cardSub: hostWindow.t("backup_card_sub", "Tüm ayar ve kısayollarınızı dosyaya yedekleyin veya geri yükleyin")

        ActionGrid {
            hostWindow: viewRoot.hostWindow
            ActionButton {
                hostWindow: viewRoot.hostWindow
                text: hostWindow.t("btn_export_backup", "Yedeği Dosyaya Kaydet")
                kind: "filled"
                onClicked: Settings.exportBackupDialog()
            }
            ActionButton {
                hostWindow: viewRoot.hostWindow
                text: hostWindow.t("btn_import_backup", "Dosyadan Yedek Yükle")
                kind: "tonal"
                onClicked: Settings.importBackupDialog()
            }
            ActionButton {
                hostWindow: viewRoot.hostWindow
                text: hostWindow.t("btn_quick_backup", "Hızlı Yedek Oluştur")
                kind: "outline"
                onClicked: Settings.createQuickSnapshot()
            }
            ActionButton {
                hostWindow: viewRoot.hostWindow
                text: hostWindow.t("btn_restore_latest", "Son Hızlı Yedeği Yükle")
                kind: "outline"
                onClicked: Settings.restoreLatestSnapshot()
            }
        }

        Text {
            textFormat: Text.PlainText
            Layout.fillWidth: true
            text: Settings.backupStatus
            color: hostWindow.design.accentText
            font.pixelSize: 12
            wrapMode: Text.WordWrap
            visible: Settings.backupStatus !== ""
        }
    }

    M3Card {
        hostWindow: viewRoot.hostWindow
        cardTitle: hostWindow.t("upd_card_title", "Güncellemeler")
        cardSub: hostWindow.t("upd_card_sub", "Yeni sürümleri denetleyin ve ayarlar bozulmadan güncelleyin")

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 42
            radius: Math.min(height / 2, hostWindow.design.controlRadius)
            color: hostWindow.sidebarColor
            border.width: 1
            border.color: hostWindow.lineColor

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 16
                anchors.rightMargin: 12
                Text {
                    textFormat: Text.PlainText
                    Layout.fillWidth: true
                    text: hostWindow.t("lbl_cur_version", "Kurulu Sürüm")
                    color: hostWindow.textColor
                    font.pixelSize: 13
                }
                Rectangle {
                    radius: Math.min(height / 2, hostWindow.design.controlRadius); color: hostWindow.selectionColor
                    implicitWidth: verLbl.implicitWidth + 18; implicitHeight: 24
                    Text {
                        textFormat: Text.PlainText
                        id: verLbl; anchors.centerIn: parent
                        text: Settings.appVersion
                        color: hostWindow.design.accentText; font.pixelSize: 12; font.bold: true
                    }
                }
            }
        }

        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("tgl_auto_update", "Otomatik Güncelleme")
            checked: Settings.cfg.auto_update !== false
            onToggled: Settings.setBoolKey("auto_update", checked)
        }

        M3ComboRow {
            hostWindow: viewRoot.hostWindow
            visible: Settings.cfg.auto_update !== false
            label: hostWindow.t("lbl_update_interval", "Kontrol Sıklığı")
            modelList: [
                { label: hostWindow.t("upd_interval_1h", "Saatlik"), value: "1" },
                { label: hostWindow.t("upd_interval_6h", "6 saatte bir"), value: "6" },
                { label: hostWindow.t("upd_interval_12h", "12 saatte bir"), value: "12" },
                { label: hostWindow.t("upd_interval_24h", "Günlük"), value: "24" },
                { label: hostWindow.t("upd_interval_168h", "Haftalık"), value: "168" }
            ]
            currentIdx: {
                var cur = String(Settings.cfg.update_check_interval_hours || 24);
                for (let i = 0; i < modelList.length; i++) {
                    if (modelList[i].value === cur) return i;
                }
                return 3;
            }
            onPicked: function(_, item) { Settings.setStrKey("update_check_interval_hours", String(item.value)); }
        }

        ActionGrid {
            hostWindow: viewRoot.hostWindow
            ActionButton {
                hostWindow: viewRoot.hostWindow
                text: hostWindow.t("btn_check_update", "Güncellemeleri Denetle")
                kind: "tonal"
                enabledBtn: !Settings.updateBusy
                onClicked: Settings.checkUpdate()
            }
            ActionButton {
                hostWindow: viewRoot.hostWindow
                text: hostWindow.t("btn_install_update", "İndir ve Güncelle")
                kind: "filled"
                enabledBtn: !Settings.updateBusy && Settings.updateAvailable
                onClicked: Settings.installUpdate()
            }
        }

        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("tgl_island_sudo_prompt", "Sistem güncellemelerinde sudo şifresini Dinamik Ada içinde sor")
            checked: Settings.cfg.island_sudo_prompt === true
            onToggled: Settings.setBoolKey("island_sudo_prompt", checked)
        }

        ActionButton {
            hostWindow: viewRoot.hostWindow
            text: Settings.cfg.island_sudo_prompt ? Settings.tr.update_island : Settings.tr.update_terminal
            kind: "tonal"
            onClicked: Settings.systemUpdate()
        }
        Text {
            Layout.fillWidth: true
            textFormat: Text.PlainText
            text: Settings.updateStatus !== "" ? Settings.updateStatus : hostWindow.t("upd_status_idle", "GitHub sürüm kontrolü için hazır")
            color: hostWindow.mutedColor
            font.pixelSize: 12
            wrapMode: Text.WordWrap
        }
    }
}
