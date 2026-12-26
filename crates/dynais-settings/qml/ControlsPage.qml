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
        cardTitle: hostWindow.t("settings_panel", "Panel Davranışı")

        M3ComboRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("lbl_default_cc_tab", "Varsayılan Açılacak Merkez")
            readonly property var opts: [
                { label: hostWindow.t("tab_opt_controls", "Kontrol Merkezi"), value: "controls" },
                { label: hostWindow.t("tab_opt_calendar", "Takvim & Planlar"), value: "calendar" },
                { label: hostWindow.t("tab_opt_tasks", "Görev Yöneticisi"), value: "tasks" },
                { label: hostWindow.t("tab_opt_apps", "Uygulamalar & Ek Kontroller"), value: "apps" },
                { label: hostWindow.t("tab_opt_notifications", "Bildirimler"), value: "notifications" }
            ]
            modelList: opts
            currentIdx: {
                var cur = Settings.cfg.default_cc_tab || "controls";
                for (let i = 0; i < opts.length; i++) if (opts[i].value === cur) return i;
                return 0;
            }
            onPicked: function(_, item) { Settings.setStrKey("default_cc_tab", String(item.value)); }
        }

        M3ComboRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("cc_navigation", "Control center navigation")
            modelList: [
                { label: hostWindow.t("cc_compact", "Default (compact)"), value: false },
                { label: hostWindow.t("cc_icons", "Icon buttons"), value: true }
            ]
            currentIdx: Settings.cfg.cc_icon_navigation ? 1 : 0
            onPicked: function(_, item) { Settings.setBoolKey("cc_icon_navigation", Boolean(item.value)); }
        }

        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("tgl_cc_outside_close", "Dışarı tıklayınca Kontrol Merkezini kapat")
            checked: Settings.cfg.cc_close_on_outside_click !== false
            onToggled: Settings.setBoolKey("cc_close_on_outside_click", checked)
        }
        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("tgl_show_cc_tile_labels", "Butonların altında isim göster")
            checked: Settings.cfg.show_cc_tile_labels !== false
            onToggled: Settings.setBoolKey("show_cc_tile_labels", checked)
        }
        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("tgl_bt_unnamed", "İsmi olmayan Bluetooth cihazlarını gizle")
            checked: Boolean(Settings.cfg.bt_hide_unnamed)
            onToggled: Settings.setBoolKey("bt_hide_unnamed", checked)
        }
    }

    M3Card {
        hostWindow: viewRoot.hostWindow
        cardTitle: hostWindow.t("settings_tile_animation", "Düğme Animasyonları")
        cardSub: hostWindow.t("cc_anim_card_sub", "Butonlara tıklayınca çalışacak animasyon")

        M3ComboRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("cc_anim_card_title", "Buton Animasyonu")
            readonly property var btnAnimOpts: [
                { label: hostWindow.t("cc_anim_bounce", "Yaylanma"), value: "bounce" },
                { label: hostWindow.t("cc_anim_pulse", "Dalga Halkası"), value: "pulse" },
                { label: hostWindow.t("cc_anim_flip", "3B Dönüş"), value: "flip" },
                { label: hostWindow.t("cc_anim_glow", "Parlama"), value: "glow" },
                { label: hostWindow.t("cc_anim_shake", "Titreşim"), value: "shake" },
                { label: hostWindow.t("cc_anim_press", "Yumuşak Basış"), value: "press" },
                { label: hostWindow.t("cc_anim_none", "Kapalı"), value: "none" }
            ]
            modelList: btnAnimOpts
            currentIdx: {
                var cur = Settings.cfg.cc_btn_anim || "bounce";
                for (let i = 0; i < btnAnimOpts.length; i++) if (btnAnimOpts[i].value === cur) return i;
                return 0;
            }
            onPicked: function(_, item) { Settings.setStrKey("cc_btn_anim", String(item.value)); }
        }

        M3SliderRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("lbl_cc_anim_speed", "Buton Animasyon Hızı")
            fromVal: 80; toVal: 800
            curVal: Settings.cfg.cc_btn_anim_speed_ms || 240
            suffix: " ms"
            onMovedTo: function(v) { Settings.setIntKey("cc_btn_anim_speed_ms", v); }
        }
    }

    M3Card {
        hostWindow: viewRoot.hostWindow
        cardTitle: hostWindow.t("settings_indicators", "Sistem Göstergeleri")
        cardSub: hostWindow.t("sys_metrics_sub", "Alt satırda görünecek göstergeler")

        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            visible: !!Settings.cfg.hardware?.has_battery
            label: hostWindow.t("tgl_show_bat", "Pil Yüzdesini ve Şarj Durumunu Göster")
            checked: Settings.cfg.show_battery !== false
            onToggled: Settings.setBoolKey("show_battery", checked)
        }
        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("tgl_show_cpu", "CPU Kullanım Yüzdesini Göster")
            checked: Settings.cfg.show_cpu !== false
            onToggled: Settings.setBoolKey("show_cpu", checked)
        }
        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("tgl_show_ram", "RAM Kullanım Yüzdesini Göster")
            checked: Settings.cfg.show_ram !== false
            onToggled: Settings.setBoolKey("show_ram", checked)
        }
    }
}
