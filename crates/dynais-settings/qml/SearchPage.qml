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
        cardTitle: hostWindow.t("settings_desktop_search", "Masaüstü Araması")

        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            objectName: "exchange_rates"
            label: hostWindow.t("rates", "Döviz kurları") + " · ECB (10 USD → TRY)"
            checked: Boolean(Settings.cfg.exchange_rates)
            onToggled: Settings.setBoolKey("exchange_rates", checked)
        }

        M3SliderRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("lbl_search_w", "Arama Kutusu Uzunluğu")
            fromVal: 140; toVal: 460
            curVal: Settings.cfg.search_width || 260
            suffix: " px"
            onMovedTo: function(v) { Settings.setIntKey("search_width", v); }
        }

        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("tgl_desktop_type_search", "Masaüstünde yazmaya başlayınca aramayı aç")
            checked: Settings.cfg.desktop_type_search !== false
            onToggled: Settings.setBoolKey("desktop_type_search", checked)
        }
        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("hover_search", "İmleç adanın üzerindeyken yazarak ara")
            checked: Settings.cfg.hover_type_search !== false
            onToggled: Settings.setBoolKey("hover_type_search", checked)
        }
        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("tgl_suppress_de_search", "Masaüstünde yazarken sistem aramasını gizle")
            checked: Settings.cfg.suppress_de_search !== false
            onToggled: Settings.setBoolKey("suppress_de_search", checked)
        }
    }

    SlashSettings { hostWindow: viewRoot.hostWindow }

    M3Card {
        hostWindow: viewRoot.hostWindow
        cardTitle: hostWindow.t("settings_hotkeys", "Klavye Kısayolları")
        cardSub: hostWindow.t("hotkeys_card_sub", "Menüleri açmak için tuş kombinasyonları atayın")

        M3HotkeyRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("hk_search", "Arama Kısmını Aç")
            shortcutText: Settings.cfg.hotkey_search || ""
            onShortcutPicked: function(sc) { Settings.setStrKey("hotkey_search", sc); }
        }
        M3HotkeyRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("hk_controls", "Kontrol Merkezi")
            shortcutText: Settings.cfg.hotkey_controls || ""
            onShortcutPicked: function(sc) { Settings.setStrKey("hotkey_controls", sc); }
        }
        M3HotkeyRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("hk_calendar", "Takvim & Planlar")
            shortcutText: Settings.cfg.hotkey_calendar || ""
            onShortcutPicked: function(sc) { Settings.setStrKey("hotkey_calendar", sc); }
        }
        M3HotkeyRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("hk_tasks", "Görev Yöneticisi")
            shortcutText: Settings.cfg.hotkey_tasks || ""
            onShortcutPicked: function(sc) { Settings.setStrKey("hotkey_tasks", sc); }
        }
        M3HotkeyRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("hk_apps", "Uygulamalar & Ek Kontroller")
            shortcutText: Settings.cfg.hotkey_apps || ""
            onShortcutPicked: function(sc) { Settings.setStrKey("hotkey_apps", sc); }
        }
        M3HotkeyRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("hk_notifications", "Bildirimler")
            shortcutText: Settings.cfg.hotkey_notifications || ""
            onShortcutPicked: function(sc) { Settings.setStrKey("hotkey_notifications", sc); }
        }
    }
}
