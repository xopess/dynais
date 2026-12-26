import QtQuick

// The panel and picker use the same logical dimensions. The caller supplies scale.
QtObject {
    required property string key
    property color bgColor: "transparent"
    property color accentColor: "#89b4fa"
    property bool light: false
    property real bgOpacity: 1
    property bool glass: false
    readonly property color surface: Qt.rgba(bgColor.r, bgColor.g, bgColor.b, bgColor.a * bgOpacity)
    readonly property bool classic: key === "classic"
    readonly property bool one: key === "one"
    readonly property bool hyper: key === "hyper"
    readonly property bool win10: key === "win10"
    readonly property bool win11: key === "win11"
    readonly property bool mobile: one || hyper
    readonly property real panelWidth: classic ? 340 : win10 ? 352 : 364
    readonly property real panelRadius: win10 ? 0 : win11 ? 10 : mobile ? 28 : 22
    readonly property real pillRadius: win10 ? 0 : win11 ? 8 : 40
    readonly property real cardRadius: one ? 26 : hyper ? 22 : win11 ? 8 : win10 ? 0 : 11
    readonly property real tileGap: win10 ? 4 : win11 ? 10 : 8
    readonly property real sectionGap: mobile ? 10 : 8
    readonly property real sliderHeight: hyper ? 38 : one ? 26 : win11 ? 32 : 30
    readonly property real trackHeight: win10 ? 2 : win11 ? 4 : sliderHeight
    readonly property bool hasThemeBg: bgColor.a > 0.01
    function mixColor(a, b, t, alpha) {
        const ca = Qt.color(a), cb = Qt.color(b)
        const k = Math.max(0, Math.min(1, t))
        const outAlpha = alpha === undefined ? 1.0 : alpha
        return Qt.rgba(ca.r + (cb.r - ca.r) * k, ca.g + (cb.g - ca.g) * k, ca.b + (cb.b - ca.b) * k, outAlpha)
    }
    readonly property color themeBase: hasThemeBg ? bgColor : (light ? Qt.rgba(0.93, 0.95, 0.98, 1) : Qt.rgba(0.08, 0.09, 0.12, 1))
    readonly property color themeCard: light
        ? mixColor(themeBase, accentColor, 0.10, 1.0)
        : mixColor(mixColor(themeBase, Qt.rgba(1, 1, 1, 1), one ? 0.09 : 0.12, 1.0), accentColor, 0.10, 1.0)
    readonly property color themeTile: light
        ? mixColor(themeBase, accentColor, 0.16, 1.0)
        : mixColor(mixColor(themeBase, Qt.rgba(1, 1, 1, 1), one ? 0.15 : 0.14, 1.0), accentColor, 0.16, 1.0)
    readonly property color glassFill: light
        ? mixColor(Qt.rgba(1, 1, 1, 1), accentColor, 0.14, 0.42)
        : mixColor(mixColor(themeBase, Qt.rgba(1, 1, 1, 1), 0.18, 1.0), accentColor, 0.22, 0.28)
    readonly property color glassHover: light
        ? mixColor(Qt.rgba(1, 1, 1, 1), accentColor, 0.22, 0.60)
        : mixColor(mixColor(themeBase, Qt.rgba(1, 1, 1, 1), 0.26, 1.0), accentColor, 0.32, 0.40)
    readonly property color glassRim: light
        ? mixColor(Qt.rgba(1, 1, 1, 1), accentColor, 0.24, 0.78)
        : mixColor(Qt.rgba(0.88, 0.94, 1.0, 1), accentColor, 0.42, 0.44)
    readonly property color glassTopSheen: light ? Qt.rgba(1, 1, 1, 0.52) : Qt.rgba(1, 1, 1, 0.22)
    readonly property color glassMidSheen: light ? Qt.rgba(1, 1, 1, 0.06) : Qt.rgba(1, 1, 1, 0.03)
    readonly property color glassBottomSheen: Qt.rgba(accentColor.r, accentColor.g, accentColor.b, light ? 0.20 : 0.22)
    readonly property color glassTrack: light
        ? mixColor(Qt.rgba(0.08, 0.16, 0.28, 1), accentColor, 0.18, 0.18)
        : mixColor(Qt.rgba(1, 1, 1, 1), accentColor, 0.24, 0.18)
    function glassTint(c, alpha) {
        const col = Qt.color(c)
        if (!glass) return col
        return Qt.rgba(col.r, col.g, col.b, alpha === undefined ? (light ? 0.86 : 0.82) : alpha)
    }
    readonly property color card: glass
        ? (light ? mixColor(Qt.rgba(1, 1, 1, 1), accentColor, 0.10, 0.36) : mixColor(themeCard, accentColor, 0.14, 0.28))
        : (classic ? mixColor(themeCard, accentColor, 0.08, 0.55) : themeCard)
    readonly property color tile: glass
        ? (light ? mixColor(Qt.rgba(1, 1, 1, 1), accentColor, 0.16, 0.46) : mixColor(themeTile, accentColor, 0.20, 0.36))
        : (classic ? mixColor(themeTile, accentColor, 0.12, 0.62) : themeTile)
    readonly property color hairline: glass ? glassRim
        : (light ? mixColor(Qt.rgba(0.72, 0.78, 0.86, 1), accentColor, 0.22, 1.0)
                 : mixColor(Qt.rgba(1, 1, 1, 1), accentColor, 0.28, hyper ? 0.22 : 0.14))
    readonly property color footer: glass
        ? (light ? mixColor(Qt.rgba(1, 1, 1, 1), accentColor, 0.08, 0.30) : mixColor(themeBase, accentColor, 0.10, 0.26))
        : (light ? mixColor(themeBase, Qt.rgba(0, 0, 0, 1), 0.05, 1.0) : mixColor(themeBase, Qt.rgba(0, 0, 0, 1), 0.20, 1.0))
    function footerHeight(nav, stats) {
        return win11 ? (nav ? 72 : 40) : nav ? (stats ? 54 : 34) : 20
    }
    function percent(value, localeCode) {
        const locale = Qt.locale(localeCode)
        const n = Number(value).toLocaleString(locale, "f", 0)
        const sign = locale.percent || "%"
        if (/^(tr|az)(_|$)/.test(locale.name)) return sign + n
        return n + (/^(fr|de|ru|uk|sv|fi|cs|sk|no)(_|$)/.test(locale.name) ? "\u00a0" : "") + sign
    }
    readonly property real classicTrackStart: 8 + 22 + 6
    readonly property real classicTrackEnd: 6 + 22 + 30 + 2*6
    readonly property real pagerMargin: win11 ? 78 : 6
    function insideSurface(surface, p) {
        const r = Math.min(surface.radius, surface.width / 2, surface.height / 2)
        const dx = Math.max(r - p.x, p.x - surface.width + r, 0)
        const dy = Math.max(r - p.y, p.y - surface.height + r, 0)
        return dx * dx + dy * dy <= r * r
    }
    function corner(normal) {
        return win10 ? 0 : win11 ? Math.min(5, normal) : one ? 24 : hyper ? 20 : normal
    }
    function columns(size, count) {
        if (count <= 3) return Math.max(1, count)
        return win11 ? 3 : classic && size === "large" ? 2 : 4
    }
    function faceHeight(size, hero) {
        const d = size === "compact" ? -1 : size === "large" ? 1 : 0
        if (hero) return one ? 48 + 4*d : 60 + 4*d
        if (win11) return 44 + 4*d
        if (win10) return 57 + 3*d
        return one ? 42 + 2*d : 44 + 4*d
    }
    function cellHeight(size, hero, labels) {
        if (classic) return labels ? (size === "compact" ? 34 : size === "large" ? 40 : 44)
                                   : (size === "compact" ? 30 : 36)
        return faceHeight(size, hero) + (labels && !hero && !win10 ? 18 : 0)
    }
    function activeColor(accent, kind, profile) {
        if (!hyper || !Qt.colorEqual(accent, "#3b82f6")) return accent
        if (kind === "powerprofile") return profile === "performance" ? "#f59e0b" : "#22c55e"
        if (kind === "caffeine" || kind === "hotspot") return "#22c55e"
        if (kind === "dnd" || kind === "airplane") return "#f59e0b"
        return accent
    }
    function channel(c) { return c <= 0.04045 ? c / 12.92 : Math.pow((c+0.055)/1.055,2.4) }
    function luminance(c) { return 0.2126*channel(c.r) + 0.7152*channel(c.g) + 0.0722*channel(c.b) }
    function legibleAccent(c, bg) {
        const light = Qt.lighter(c, 1.55)
        return textOn(bg, light)
    }
    function inkOn(c) { return luminance(c) > 0.179 ? "#000000" : "#ffffff" }
    function textOn(c, preferred) {
        const a = luminance(c) + 0.05, b = luminance(preferred) + 0.05
        return Math.max(a,b) >= 4.5*Math.min(a,b) ? preferred : inkOn(c)
    }
    // Adjacent sliders share one card in One UI. Reordering a section must
    // never cause another section to jump or change its saved index.
    function sections(input, editing) {
        const groups = []
        for (let i = 0; i < input.length; ++i) {
            const item = input[i]
            if (!editing && !item.visible) continue
            const control = item.id === "volume" || item.id === "brightness"
            const entry = {id:item.id, label:item.label, visible:item.visible, pos:i}
            if (control && one && groups.length && groups[groups.length-1].sliders)
                groups[groups.length-1].items.push(entry)
            else groups.push({id:item.id, sliders:control, items:[entry]})
        }
        return groups
    }
}
