import QtQuick

// The preview uses this same geometry with sample amplitudes and no audio input.
QtObject {
    property var lastBands: []
    property bool live: false
    property bool smooth: false
    property real mix: live ? 1 : 0
    Behavior on mix {
        enabled: smooth
        NumberAnimation { duration: 180; easing.type: Easing.InOutCubic }
    }
    function draw(ctx, w, h, count, options, bands, phase, ink) {
        if (bands && bands.length === count) lastBands = bands
        if (w <= 0 || h <= 0 || count < 2) return
        const pitch = w / count
        const thickness = pitch * (options.width || 66) / 100
        const gain = (options.gain || 100) / 100
        const span = h * (options.height || 100) / 100
        const shape = options.shape
        const line = shape === "wave"
        const mirror = shape === "mirror"
        const bead = Math.min(thickness, span / 4)
        const stroke = Math.min(thickness, h * 0.18)
        ctx.save()
        ctx.fillStyle = ink
        if (line) {
            ctx.lineWidth = stroke
            ctx.lineCap = "round"
            ctx.lineJoin = "round"
            ctx.strokeStyle = ink
            ctx.beginPath()
        }
        for (let i = 0; i < count; ++i) {
            const x = (i + 0.5) * pitch
            const u = i / (count - 1)
            const simulation =
                0.47 + 0.27 * Math.sin(u * 10 - phase * 2) + 0.16 * Math.cos(u * 24 + phase * 3)
            const source = bands && bands.length === count ? bands : lastBands
            const blend = smooth ? mix : (bands ? 1 : 0)
            const sample = source.length === count ? simulation + (source[i] - simulation) * blend : simulation
            const level = Math.max(0, Math.min(1, sample * gain))
            const length = span * (0.08 + 0.92 * level)
            if (line) {
                const y = h - stroke / 2 - length * (h - stroke) / h
                if (i === 0) ctx.moveTo(x, y)
                else ctx.lineTo(x, y)
            } else if (shape === "dots") {
                const step = Math.max(bead * 1.45, h / 18)
                for (let dy = 0; dy < length && dy + bead <= span; dy += step) {
                    ctx.beginPath()
                    ctx.arc(x, h - dy - bead / 2, bead / 2, 0, Math.PI * 2)
                    ctx.fill()
                }
            } else {
                const r = Math.min(thickness, length) / 2
                ctx.beginPath()
                ctx.roundedRect(x - thickness/2, mirror ? (h - length) / 2 : h - length,
                                thickness, length, r, r)
                ctx.fill()
            }
        }
        if (line) ctx.stroke()
        ctx.restore()
    }
}
