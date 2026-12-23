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
        cardTitle: hostWindow.t("settings_theme_preset", "Hazır Tema")

        M3ComboRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("lbl_theme_select", "Tema Seçimi")
            modelList: Settings.themes
            currentIdx: Math.max(0, Settings.selectedThemeIdx)
            onPicked: function(idx, _) { Settings.selectTheme(idx); }
        }

        M3Btn {
            hostWindow: viewRoot.hostWindow
            Layout.fillWidth: true
            text: hostWindow.t("btn_custom_theme", "Özel Tema Seç / Kaydet")
            kind: "filled"
            onClicked: Settings.createCustomTheme()
        }
    }

    M3Card {
        hostWindow: viewRoot.hostWindow
        cardTitle: hostWindow.t("settings_colors", "Renkler ve Opaklık")

        M3SliderRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("lbl_bg_opacity", "Ada Arka Plan Opaklığı")
            fromVal: 30; toVal: 100
            curVal: Math.round((Settings.cfg.bg_opacity !== undefined ? Settings.cfg.bg_opacity : 0.95) * 100)
            prefix: "%"
            onMovedTo: function(v) { Settings.setOpacityPct(v); }
        }

        ColorButton {
            hostWindow: viewRoot.hostWindow
            text: hostWindow.t("btn_pick_bg", "Arka Plan Rengi Seç")
            colorValue: Settings.cfg.bg_color || "#0d0e13"
            onClicked: Settings.pickColor("bg_color", text)
        }
        ColorButton {
            hostWindow: viewRoot.hostWindow
            text: hostWindow.t("btn_pick_accent", "Vurgu Rengi Seç")
            colorValue: Settings.cfg.accent_color || "#89b4fa"
            onClicked: Settings.pickColor("accent_color", text)
        }
        ColorButton {
            hostWindow: viewRoot.hostWindow
            text: hostWindow.t("btn_pick_text", "Yazı ve Saat Rengi Seç")
            colorValue: Settings.cfg.text_color || "#f8fafc"
            onClicked: Settings.pickColor("text_color", text)
        }
    }

    M3Card {
        hostWindow: viewRoot.hostWindow
        cardTitle: hostWindow.t("progress_appearance", "İlerleme Çubuğu")

        M3ComboRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("progress_effect", "Efekt")
            readonly property var opts: [
                { label: hostWindow.t("progress_gradient", "Akan Gradyan"), value: "gradient" },
                { label: hostWindow.t("progress_wave", "Sıvı Dalga"), value: "wave" },
                { label: hostWindow.t("progress_shimmer", "Işıltı"), value: "shimmer" },
                { label: hostWindow.t("progress_neon", "Neon Nabız"), value: "neon" },
                { label: hostWindow.t("progress_particles", "Parçacık İzi"), value: "particles" },
                { label: hostWindow.t("fx_none", "Kapalı"), value: "none" }
            ]
            modelList: opts
            currentIdx: Math.max(0, opts.findIndex(item => item.value === Settings.cfg.progress_effect))
            onPicked: function(_, item) { Settings.setStrKey("progress_effect", item.value); }
        }

        M3ComboRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("progress_edge_effect", "Kenar efekti")
            readonly property var opts: [
                { label: hostWindow.t("fx_none", "Kapalı"), value: "none" },
                { label: hostWindow.t("fx_orbit", "Yörünge"), value: "orbit" },
                { label: hostWindow.t("fx_neon", "Neon"), value: "neon" },
                { label: hostWindow.t("fx_spectrum", "Spektrum"), value: "spectrum" }
            ]
            modelList: opts
            currentIdx: Math.max(0, opts.findIndex(item => item.value === Settings.cfg.progress_edge_effect))
            onPicked: function(_, item) { Settings.setStrKey("progress_edge_effect", item.value); }
        }

        M3ComboRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("progress_color", "Renk")
            modelList: [
                { label: hostWindow.t("progress_theme", "Tema rengi"), value: "theme" },
                { label: hostWindow.t("progress_custom", "Özel renk"), value: "custom" }
            ]
            currentIdx: Settings.cfg.progress_color_mode === "custom" ? 1 : 0
            onPicked: function(_, item) { Settings.setStrKey("progress_color_mode", item.value); }
        }

        ColorButton {
            hostWindow: viewRoot.hostWindow
            visible: Settings.cfg.progress_color_mode === "custom"
            text: hostWindow.t("progress_custom", "Özel renk")
            colorValue: Settings.cfg.progress_custom_color || "#89b4fa"
            onClicked: Settings.pickColor("progress_custom_color", text)
        }

        M3Btn {
            hostWindow: viewRoot.hostWindow
            Layout.fillWidth: true
            text: hostWindow.t("progress_preview", "Önizle")
            kind: "tonal"
            onClicked: Settings.sendPreviewCmd("PROGRESS_PREVIEW", "", "")
        }
    }
}
