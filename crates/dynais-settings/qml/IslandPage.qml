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
        cardTitle: hostWindow.t("tab_size", "Boyut ve Konum")

        M3ComboRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("monitor_follow", "Island display")
            modelList: [
                { label: hostWindow.t("monitor_focused", "Focused display"), value: "focused" },
                { label: hostWindow.t("monitor_primary", "Primary display"), value: "primary" }
            ]
            currentIdx: Settings.cfg.monitor_follow === "primary" ? 1 : 0
            onPicked: function(_, item) { Settings.setStrKey("monitor_follow", String(item.value)); }
        }
        M3SliderRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("lbl_scale", "Genel Ada Ölçeği")
            fromVal: 60; toVal: 150
            curVal: Settings.cfg.scale_pct || 100
            prefix: "%"
            onMovedTo: function(v) { Settings.setIntKey("scale_pct", v); }
        }
        M3SliderRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("lbl_idle_w", "Boşta Ada Genişliği")
            fromVal: 64; toVal: 180
            curVal: Settings.cfg.idle_width || 92
            suffix: " px"
            onMovedTo: function(v) { Settings.setIntKey("idle_width", v); }
        }
        M3SliderRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("lbl_idle_h", "Boşta Ada Yüksekliği")
            fromVal: 18; toVal: 42
            curVal: Settings.cfg.idle_height || 24
            suffix: " px"
            onMovedTo: function(v) { Settings.setIntKey("idle_height", v); }
        }

        M3SliderRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("lbl_margin_top", "Üst Kenar Boşluğu")
            fromVal: 0; toVal: 50
            curVal: Settings.cfg.margin_top !== undefined ? Settings.cfg.margin_top : 6
            suffix: " px"
            onMovedTo: function(v) { Settings.setIntKey("margin_top", v); }
        }
    }

    M3Card {
        hostWindow: viewRoot.hostWindow
        cardTitle: hostWindow.t("settings_visibility", "Görünürlük")

        M3ComboRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("lbl_idle_mode", "Boşta Görünüm Modu")
            modelList: [
                { label: hostWindow.t("idle_always", "Her Zaman Görünür"), value: "pill" },
                { label: hostWindow.t("idle_hidden", "Boştayken Tamamen Gizle"), value: "hidden" }
            ]
            currentIdx: Settings.cfg.idle_mode === "hidden" ? 1 : 0
            onPicked: function(_, item) { Settings.setStrKey("idle_mode", String(item.value)); }
        }

        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("tgl_fs_hide", "Tam ekranda gizle, imleç yaklaşınca göster")
            checked: Settings.cfg.hide_in_fullscreen !== false
            onToggled: Settings.setBoolKey("hide_in_fullscreen", checked)
        }
        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            visible: Settings.cfg.hide_in_fullscreen !== false
            label: hostWindow.t("tgl_browser_fs_show", "Tarayıcıda tam ekran video izlerken adayı göster")
            checked: Boolean(Settings.cfg.show_in_browser_fullscreen)
            onToggled: Settings.setBoolKey("show_in_browser_fullscreen", checked)
        }
    }

    M3Card {
        hostWindow: viewRoot.hostWindow
        cardTitle: hostWindow.t("settings_clock", "Saat ve Yazı")

        M3SpinRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("lbl_font_size", "Yazı ve Saat Boyutu")
            fromVal: 9; toVal: 18; stepVal: 1
            curVal: Settings.cfg.font_size || 11
            suffix: " px"
            onChangedTo: function(v) { Settings.setIntKey("font_size", v); }
        }
        M3ComboRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("lbl_clock_fmt", "Saat Görünümü")
            modelList: [
                { label: hostWindow.t("clock_24h", "24 Saat"), value: true },
                { label: hostWindow.t("clock_12h", "12 Saat"), value: false }
            ]
            currentIdx: Settings.cfg.clock_24h !== false ? 0 : 1
            onPicked: function(_, item) { Settings.setBoolKey("clock_24h", Boolean(item.value)); }
        }
        M3ComboRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("lbl_clock_font", "Saat Fontu")
            modelList: Settings.clockFonts
            currentIdx: {
                var cf = Settings.cfg.clock_font || "original";
                for (let i = 0; i < Settings.clockFonts.length; i++) {
                    if (Settings.clockFonts[i].value === cf) return i;
                }
                return 0;
            }
            onPicked: function(_, item) { Settings.selectClockFont(String(item.value)); }
        }
    }

    M3Card {
        hostWindow: viewRoot.hostWindow
        cardTitle: hostWindow.t("settings_motion", "Animasyonlar")

        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("tgl_reduce_motion", "Animasyonları kapat")
            checked: Boolean(Settings.cfg.reduce_motion)
            onToggled: Settings.setBoolKey("reduce_motion", checked)
        }

        M3SliderRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("lbl_anim_speed", "Ada Büyüme ve Küçülme Animasyon Hızı")
            fromVal: 60; toVal: 600
            curVal: Settings.cfg.anim_duration_ms || 220
            suffix: " ms"
            onMovedTo: function(v) { Settings.setIntKey("anim_duration_ms", v); }
        }
    }
}
