import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

ColumnLayout {
    required property var hostWindow
    id: viewRoot
    spacing: 16
    readonly property bool backlight: !!Settings.cfg.hardware?.has_backlight
    readonly property bool battery: !!Settings.cfg.hardware?.has_battery

    M3Card {
        hostWindow: viewRoot.hostWindow
        cardTitle: hostWindow.t("settings_power_menu", "Güç Menüsü")
        cardSub: hostWindow.t("pwr_card_sub", "Güç butonuna basıldığında açılan seçenekleri düzenleyin")

        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("tgl_pwr_lock", "Kilitle seçeneğini göster")
            checked: Settings.cfg.power_lock !== false
            onToggled: Settings.setBoolKey("power_lock", checked)
        }
        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("tgl_pwr_suspend", "Uyku seçeneğini göster")
            checked: Settings.cfg.power_suspend !== false
            onToggled: Settings.setBoolKey("power_suspend", checked)
        }
        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("tgl_pwr_logout", "Oturumu Kapat seçeneğini göster")
            checked: Boolean(Settings.cfg.power_logout)
            onToggled: Settings.setBoolKey("power_logout", checked)
        }
        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("tgl_pwr_reboot", "Yeniden Başlat seçeneğini göster")
            checked: Settings.cfg.power_reboot !== false
            onToggled: Settings.setBoolKey("power_reboot", checked)
        }
        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("tgl_pwr_poweroff", "Kapat seçeneğini göster")
            checked: Settings.cfg.power_poweroff !== false
            onToggled: Settings.setBoolKey("power_poweroff", checked)
        }
        M3ComboRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("lbl_pwr_style", "Kapat Menüsü Görünümü")
            modelList: [
                { label: hostWindow.t("pwr_style_normal", "Normal"), value: false },
                { label: hostWindow.t("pwr_style_compact", "Kompakt"), value: true }
            ]
            currentIdx: Settings.cfg.power_compact ? 1 : 0
            onPicked: function(_, item) { Settings.setBoolKey("power_compact", Boolean(item.value)); }
        }
    }

    M3Card {
        hostWindow: viewRoot.hostWindow
        cardTitle: viewRoot.backlight && viewRoot.battery ? Settings.tr.settings_osd
            : [Settings.tr.sec_volume, viewRoot.backlight ? Settings.tr.sec_brightness : ""].filter(Boolean).join(" · ")

        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: viewRoot.backlight ? Settings.tr.tgl_show_osd : Settings.tr.tgl_show_volume
            checked: Settings.cfg.show_osd !== false
            onToggled: Settings.setBoolKey("show_osd", checked)
        }

        M3ComboRow {
            hostWindow: viewRoot.hostWindow
            label: viewRoot.backlight ? Settings.tr.lbl_osd_style : Settings.tr.lbl_volume_style
            modelList: [
                { label: hostWindow.t("osd_style_classic", "Klasik"), value: "classic" },
                { label: hostWindow.t("osd_style_fill", "Tam Dolgu"), value: "fill" }
            ]
            currentIdx: (Settings.cfg.osd_style || "classic") === "fill" ? 1 : 0
            onPicked: function(_, item) {
                Settings.setStrKey("osd_style", String(item.value));
                Settings.sendPreviewCmd("volume", "65", "");
            }
        }

        M3SpinRow {
            hostWindow: viewRoot.hostWindow
            label: viewRoot.backlight ? Settings.tr.lbl_slider_timeout : Settings.tr.lbl_volume_timeout
            fromVal: 600; toVal: 6000; stepVal: 200
            curVal: Settings.cfg.slider_timeout_ms || 1400
            suffix: " ms"
            onChangedTo: function(v) { Settings.setIntKey("slider_timeout_ms", v); }
        }

        ActionGrid {
            hostWindow: viewRoot.hostWindow
            ActionButton {
                hostWindow: viewRoot.hostWindow
                text: hostWindow.t("test_vol", "Ses Testi %75")
                kind: "tonal"
                onClicked: Settings.sendPreviewCmd("volume", "75", "")
            }
            ActionButton {
                hostWindow: viewRoot.hostWindow
                visible: viewRoot.backlight
                text: hostWindow.t("test_bri", "Parlaklık Testi %85")
                kind: "tonal"
                onClicked: Settings.sendPreviewCmd("brightness", "85", "")
            }
            ActionButton {
                hostWindow: viewRoot.hostWindow
                visible: viewRoot.battery
                text: hostWindow.t("test_bat", "Şarj Testi %92")
                kind: "tonal"
                onClicked: Settings.sendPreviewCmd("battery", "92", "charging")
            }
        }
    }
}
