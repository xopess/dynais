import QtQuick

Text {
    id: face
    required property var hostWindow
    required property int modeIndex
    readonly property var counter: Bridge.timing.counters[modeIndex]
    readonly property bool active: visible && Live.exposed && hostWindow.effectsVisible &&
        hostWindow.visible && counter.start != null
    readonly property bool useFrameAnim: Bridge.timerCs && !Bridge.reduceMotion
    property bool expired: false
    property double now: 0
    readonly property double elapsed: counter.elapsed + (counter.start == null ? 0 : Math.max(0, now - counter.start))
    readonly property double value: modeIndex === 2 ? elapsed : Math.max(0, counter.duration - elapsed)
    function format(ms, cs, remaining) {
        const units = remaining ? Math.ceil(ms / (cs ? 10 : 1000)) : Math.floor(ms / (cs ? 10 : 1000))
        const sec = cs ? Math.floor(units / 100) : units
        const pad = function(n) { return n < 10 ? "0" + n : String(n) }
        return (sec >= 3600 ? pad(Math.floor(sec/3600)) + ":" : "") +
            pad(Math.floor(sec / 60) % 60) + ":" + pad(sec % 60) + (cs ? "." + pad(units % 100) : "")
    }
    function refresh() {
        if (!beat) return
        beat.stop()
        expired = false
        if (!active) return
        now = Live.bootMs()
        if (modeIndex !== 2 && value <= 0) {
            expired = true
            return
        }
        if (useFrameAnim) return
        beat.interval = Math.max(1, modeIndex === 2 ? 1000 - value % 1000 : (value % 1000 || 1000))
        beat.start()
    }
    Component.onCompleted: {
        // Qt 6.5 has FrameAnimation but no font.features. Keep the monospace fallback.
        if (font.features !== undefined) font.features = { "tnum": 1 }
        refresh()
    }
    onActiveChanged: refresh()
    onCounterChanged: if (counter) refresh()
    Connections { target: Bridge; function onConfigChanged() { face.refresh() } }
    FrameAnimation {
        running: face.active && face.useFrameAnim && !face.expired
        onTriggered: {
            face.now = Live.bootMs()
            if (face.modeIndex !== 2 && face.value <= 0) face.expired = true
        }
    }
    Timer { id: beat; repeat: false; onTriggered: face.refresh() }
    text: format(value, Bridge.timerCs, modeIndex !== 2)
    textFormat: Text.PlainText
    color: Bridge.textColor
    font.family: "monospace"
    font.bold: true
    fontSizeMode: Text.Fit
    minimumPixelSize: 8 * hostWindow.s
    horizontalAlignment: Text.AlignHCenter
    verticalAlignment: Text.AlignVCenter
}
