import QtQuick

// The compact clock must stay still throughout hover, including intermediate frames.
QtObject {
    property var window
    property var clock
    property var before
    property bool moved: false
    readonly property var geometry: window && clock
        ? [window.islandPill.width, window.islandPill.height, window.islandPill.radius, clock.font.pixelSize] : []
    onGeometryChanged: {
        if (before && geometry.some((v,i) => v !== before[i])) moved = true
    }
    function beginHover() {
        before = geometry
        moved = false
    }
    function measure(compact, scale) {
        const [w,h,r] = geometry
        if (!isFinite(r) || window.isSearching) return "invalid geometry"
        if (compact) {
            before = null
            if (moved || !window.showingClock || window.expandedCard || !clock.visible ||
                    w !== window.targetW || h !== window.targetH)
                return "clock moved " + geometry
        } else if (!window.expandedCard || w !== 296 * scale || h !== 78 * scale) {
            return "media " + geometry
        }
        return ""
    }
}
