import QtQuick

// Settings uses Qt's logical desktop pixels. Overlay magnification is independent.
QtObject {
    required property var look
    required property real u
    readonly property bool light: look.light
    readonly property bool fluent: look.win10 || look.win11
    readonly property real cardRadius: (look.classic ? 18 : look.cardRadius) * u
    readonly property real controlRadius: (look.win10 ? 0 : look.win11 ? 5 : look.hyper ? 15 : look.one ? 20 : 16) * u
    readonly property real inset: (look.one ? 22 : look.hyper ? 20 : fluent ? 16 : 18) * u
    readonly property real gap: (look.one ? 10 : look.hyper ? 9 : fluent ? 5 : 6) * u
    readonly property real controlHeight: (look.one ? 42 : look.hyper ? 40 : fluent ? 34 : 36) * u
    readonly property real rowHeight: controlHeight + (look.mobile ? 10 : 8) * u
    readonly property real heading: (look.one ? 18 : look.hyper ? 16 : 15) * u
    readonly property real body: (look.one ? 14 : 13) * u
    readonly property real title: (look.one ? 29 : look.hyper ? 26 : look.win10 ? 24 : 23) * u
    readonly property int weight: look.win10 ? Font.Normal : look.one ? Font.Bold : Font.DemiBold
    readonly property real switchWidth: (look.one ? 50 : look.hyper ? 46 : look.win10 ? 44 : look.win11 ? 40 : 42) * u
    readonly property real switchHeight: (look.one ? 29 : look.hyper ? 26 : fluent ? 20 : 24) * u
    readonly property real knobSize: switchHeight - (fluent ? 8 : 6) * u
    readonly property bool customPalette: !Settings.cfg.auto_theme && look.bgColor.a > 0.01
    readonly property color styleBase: light
        ? (look.win10 ? "#ffffff" : look.win11 ? "#f3f3f3" : look.one ? "#f1f1f5" : look.hyper ? "#e9effa" : "#eceef2")
        : (look.win10 ? "#1f1f1f" : look.win11 ? "#202020" : look.one ? "#111216" : look.hyper ? "#14171f" : "#101116")
    readonly property color base: customPalette ? look.mixColor(styleBase, look.bgColor, 0.80, 1.0) : styleBase
    readonly property color sidebar: customPalette
        ? look.mixColor(base, light ? "#000000" : "#ffffff", light ? 0.04 : 0.045, 1.0)
        : (light ? (fluent ? "#e9e9e9" : look.one ? "#f8f8fb" : "#e0e6ef")
                 : (look.win10 ? "#292929" : look.win11 ? "#252525" : look.one ? "#16171c" : look.hyper ? "#1b2130" : "#191a20"))
    readonly property color card: customPalette
        ? look.mixColor(look.mixColor(base, "#ffffff", light ? 0.55 : 0.08, 1.0), accent, 0.07, 1.0)
        : (light ? (look.hyper ? "#fafcff" : "#ffffff")
                 : look.win10 ? "#2b2b2b" : look.win11 ? "#2c2c2c" : look.one ? "#1e1f24" : look.hyper ? "#202735" : "#202127")
    readonly property color field: customPalette
        ? look.mixColor(look.mixColor(base, light ? "#000000" : "#ffffff", light ? 0.05 : 0.14, 1.0), accent, 0.10, 1.0)
        : (light ? (fluent ? "#f5f5f5" : "#eef1f7")
                 : fluent ? "#383838" : look.one ? "#303138" : look.hyper ? "#2c3648" : "#303138")
    readonly property color hover: customPalette
        ? look.mixColor(field, accent, light ? 0.16 : 0.22, 1.0)
        : (light ? "#dfe6f1" : fluent ? "#414141" : "#363d4b")
    readonly property color edge: look.win10 ? (light ? "#787878" : "#898989")
        : look.one ? "transparent" : light ? "#200f2544" : look.hyper ? "#32dcf0ff" : "#20ffffff"
    readonly property color outline: light ? "#697585" : "#9daabc"
    readonly property color text: light ? "#171c27" : "#f8f9fc"
    readonly property color muted: light ? "#485468" : "#c0c8d6"
    readonly property color error: light ? "#891832" : "#ffe2e6"
    readonly property color errorFill: light ? "#fce2e7" : "#512d3a"
    readonly property color accent: Settings.cfg.auto_theme
        ? (light ? "#1155a9" : "#88bfff") : Settings.cfg.accent_color || "#89b4fa"
    // Keep the original hue for filled controls while ensuring small coloured text is readable.
    readonly property color focus: contrastAccent(accent, field, 3.35)
    readonly property color selection: Qt.tint(card, Qt.rgba(focus.r,focus.g,focus.b,light ? .10 : .13))
    readonly property color accentText: contrastAccent(accent, hover, 4.6)
    function contrastAccent(c, background, ratio) {
        const baseL = look.luminance(background) + .05
        for (let i = 0; i <= 10; ++i) {
            const v = light ? 0 : 1
            const candidate = Qt.tint(c, Qt.rgba(v,v,v,i/10))
            const lum = look.luminance(candidate) + .05
            if (Math.max(lum,baseL) >= ratio*Math.min(lum,baseL)) return candidate
        }
        return text
    }
}
