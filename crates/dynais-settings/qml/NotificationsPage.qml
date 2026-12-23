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
        cardTitle: hostWindow.t("settings_delivery", "Bildirim Davranışı")

        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("tgl_notif_click_activate", "Bildirime tıklayınca uygulamayı aç")
            checked: Settings.cfg.notif_click_activate !== false
            onToggled: Settings.setBoolKey("notif_click_activate", checked)
        }

        M3SpinRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("lbl_notif_timeout", "Bildirim Kapanma Süresi")
            fromVal: 1000; toVal: 15000; stepVal: 500
            curVal: Settings.cfg.notification_timeout_ms || 3200
            suffix: " ms"
            onChangedTo: function(v) { Settings.setIntKey("notification_timeout_ms", v); }
        }

        M3Btn {
            hostWindow: viewRoot.hostWindow
            Layout.fillWidth: true
            text: hostWindow.t("test_notif", "Bildirim Testi")
            kind: "filled"
            onClicked: Settings.sendPreviewCmd("notify", "DynaIS", hostWindow.t("test_notif_body", "Örnek bildirim metni."))
        }
    }

    M3Card {
        hostWindow: viewRoot.hostWindow
        cardTitle: hostWindow.t("dnd_fx_card_title", "Bildirim Işığı")
        cardSub: hostWindow.t("dnd_fx_card_sub", "Bildirim geldiğinde ada uygulama renginde parlar. Rahatsız Etme açıkken yalnızca ışık görünür.")

        M3ComboRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("settings_glow_style", "Işık Efekti")
            readonly property var dndOpts: [
                { label: hostWindow.t("dnd_fx_breathe_inner", "İç Nefes"), value: "breathe_inner" },
                { label: hostWindow.t("dnd_fx_breathe_edge", "Kenar Nefes"), value: "breathe_edge" },
                { label: hostWindow.t("dnd_fx_orbit", "Yörünge Işığı"), value: "orbit" },
                { label: hostWindow.t("dnd_fx_wave_inner", "İç Dalga"), value: "wave_inner" },
                { label: hostWindow.t("dnd_fx_shimmer_inner", "İç Renk Akışı"), value: "shimmer_inner" },
                { label: hostWindow.t("dnd_fx_shimmer_edge", "Kenar Renk Akışı"), value: "shimmer_edge" },
                { label: hostWindow.t("dnd_fx_none", "Kapalı"), value: "none" }
            ]
            modelList: dndOpts
            currentIdx: {
                var cur = Settings.cfg.dnd_glow_effect || "breathe_inner";
                for (let i = 0; i < dndOpts.length; i++) if (dndOpts[i].value === cur) return i;
                return 0;
            }
            onPicked: function(_, item) {
                Settings.setStrKey("dnd_glow_effect", String(item.value));
                if (String(item.value) !== "none") {
                    Settings.sendPreviewCmd("DND_GLOW", "", "#f38ba8");
                }
            }
        }

        M3SpinRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("lbl_dnd_glow_thickness", "Işık Kalınlığı")
            fromVal: 1; toVal: 10; stepVal: 1
            curVal: Settings.cfg.dnd_glow_thickness || 3
            suffix: " px"
            onChangedTo: function(v) {
                Settings.setIntKey("dnd_glow_thickness", v);
                if ((Settings.cfg.dnd_glow_effect || "breathe_inner") !== "none") {
                    Settings.sendPreviewCmd("DND_GLOW", "", "#f38ba8");
                }
            }
        }

        M3SpinRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("lbl_dnd_glow_speed", "Efekt Süresi")
            fromVal: 500; toVal: 6000; stepVal: 150
            curVal: Settings.cfg.dnd_glow_speed_ms || 2100
            suffix: " ms"
            onChangedTo: function(v) {
                Settings.setIntKey("dnd_glow_speed_ms", v);
                if ((Settings.cfg.dnd_glow_effect || "breathe_inner") !== "none") {
                    Settings.sendPreviewCmd("DND_GLOW", "", "#f38ba8");
                }
            }
        }

        M3Btn {
            hostWindow: viewRoot.hostWindow
            Layout.fillWidth: true
            text: hostWindow.t("btn_test_dnd_glow", "Efekti Önizle")
            kind: "tonal"
            onClicked: Settings.sendPreviewCmd("DND_GLOW", "", "#f38ba8")
        }
    }
}
