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
        cardTitle: hostWindow.t("fx_spectrum", "Spektrum")
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 90
            radius: Math.min(height / 2, hostWindow.design.controlRadius)
            color: viewRoot.hostWindow.fieldColor
            SpectrumPainter { id: painter }
            Canvas {
                objectName: "spectrumPreview"
                anchors.fill: parent
                anchors.margins: 14
                readonly property var cfg: Settings.cfg
                readonly property color ink: viewRoot.hostWindow.accentColor
                onCfgChanged: requestPaint()
                onInkChanged: requestPaint()
                onPaint: {
                    const ctx = getContext("2d")
                    ctx.clearRect(0,0,width,height)
                    painter.draw(ctx, width, height, cfg.visualizer_bars || 14,
                        {shape: cfg.spectrum_shape, height: cfg.spectrum_height,
                         width: cfg.spectrum_width, gain: cfg.spectrum_gain}, null, 0, ink)
                }
            }
        }
        M3ComboRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("spectrum_shape", "Şekil")
            modelList: [
                { label: hostWindow.t("shape_bars", "Çubuklar"), value: "bars" },
                { label: hostWindow.t("shape_mirror", "Simetrik"), value: "mirror" },
                { label: hostWindow.t("shape_dots", "Noktalar"), value: "dots" },
                { label: hostWindow.t("shape_wave", "Dalga"), value: "wave" }
            ]
            currentIdx: Math.max(0, modelList.findIndex(item => item.value === Settings.cfg.spectrum_shape))
            onPicked: function(idx, option) { Settings.setStrKey("spectrum_shape", option.value) }
        }
        M3SliderRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("visualizer_bars", "Çizgi sayısı")
            fromVal: 4; toVal: 32
            curVal: Settings.cfg.visualizer_bars || 14
            onMovedTo: function(v) { Settings.setIntKey("visualizer_bars", v) }
        }
        M3SliderRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("spectrum_height", "Yükseklik")
            fromVal: 25; toVal: 100; suffix: "%"
            curVal: Settings.cfg.spectrum_height || 100
            onMovedTo: function(v) { Settings.setIntKey("spectrum_height", v) }
        }
        M3SliderRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("spectrum_width", "Kalınlık")
            fromVal: 15; toVal: 95; suffix: "%"
            curVal: Settings.cfg.spectrum_width || 66
            onMovedTo: function(v) { Settings.setIntKey("spectrum_width", v) }
        }
        M3SliderRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("spectrum_gain", "Hassasiyet")
            fromVal: 30; toVal: 200; suffix: "%"
            curVal: Settings.cfg.spectrum_gain || 100
            onMovedTo: function(v) { Settings.setIntKey("spectrum_gain", v) }
        }
    }

    M3Card {
        hostWindow: viewRoot.hostWindow
        cardTitle: hostWindow.t("synced_lyrics", "")
        cardSub: hostWindow.t("lyrics_consent", "")
        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("synced_lyrics", "")
            checked: Settings.cfg.synced_lyrics === true
            onToggled: Settings.setBoolKey("synced_lyrics", checked)
        }
    }

    M3Card {
        hostWindow: viewRoot.hostWindow
        cardTitle: hostWindow.t("settings_playback", "Oynatıcı Davranışı")

        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("tgl_hover_exp", "Üzerine gelince medya kontrollerini aç")
            checked: Settings.cfg.hover_expand !== false
            onToggled: Settings.setBoolKey("hover_expand", checked)
        }
        M3ToggleRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("tgl_expand_on_track", "Şarkı değişince oynatıcıyı büyüt")
            checked: Settings.cfg.expand_on_track_change !== false
            onToggled: Settings.setBoolKey("expand_on_track_change", checked)
        }
        M3ComboRow {
            hostWindow: viewRoot.hostWindow
            visible: Settings.cfg.hover_expand === false
            label: hostWindow.t("lbl_media_click_mode", "Ada Tıklama Davranışı")
            modelList: [
                { label: hostWindow.t("media_click_double", "Tek tıkla medya, çift tıkla kontrol merkezi"), value: "double" },
                { label: hostWindow.t("media_click_single", "Tek tıkla kontrol merkezi"), value: "single" }
            ]
            currentIdx: Settings.cfg.media_cc_click_mode === "single" ? 1 : 0
            onPicked: function(_, item) { Settings.setStrKey("media_cc_click_mode", String(item.value)); }
        }

        M3SpinRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("lbl_media_timeout", "Şarkı Değişiminde Geniş Kalma Süresi")
            fromVal: 1000; toVal: 15000; stepVal: 500
            curVal: Settings.cfg.media_collapse_ms || 2800
            suffix: " ms"
            onChangedTo: function(v) { Settings.setIntKey("media_collapse_ms", v); }
        }
    }

    M3Card {
        hostWindow: viewRoot.hostWindow
        cardTitle: hostWindow.t("settings_visual_effect", "Görsel Efekt")
        cardSub: hostWindow.t("spectrum_mix", "")

        M3ComboRow {
            hostWindow: viewRoot.hostWindow
            label: hostWindow.t("fx_card_title", "Medya Animasyon Efekti")
            readonly property var fxOpts: [
                { label: hostWindow.t("fx_aurora", "Kutup Işıkları"), value: "aurora" },
                { label: hostWindow.t("fx_orbit", "Yörünge"), value: "orbit" },
                { label: hostWindow.t("fx_spectrum", "Spektrum"), value: "spectrum" },
                { label: hostWindow.t("fx_starfield", "Yıldız Tozu"), value: "starfield" },
                { label: hostWindow.t("fx_wave", "Dalga"), value: "wave" },
                { label: hostWindow.t("fx_particles", "Küreler"), value: "particles" },
                { label: hostWindow.t("fx_neon", "Neon"), value: "neon" },
                { label: hostWindow.t("fx_none", "Kapalı"), value: "none" }
            ]
            modelList: fxOpts
            currentIdx: {
                const cur = Settings.cfg.media_effect || "aurora";
                for (let i = 0; i < fxOpts.length; i++) if (fxOpts[i].value === cur) return i;
                return 0;
            }
            onPicked: function(_, item) { Settings.setStrKey("media_effect", String(item.value)); }
        }
    }
}
