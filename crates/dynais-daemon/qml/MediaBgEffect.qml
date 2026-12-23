import QtQuick
import QtQuick.Window

Item {
    required property var hostWindow
    id: mfx
    readonly property string effectKind: Bridge.mediaEffect
    readonly property color col1: hostWindow.mediaColor1
    readonly property color col2: hostWindow.mediaColor2
    property real cornerRadius: height * 0.5
    readonly property bool playing: Bridge.isPlaying && effectKind !== "none"
    readonly property bool activeAnim: hostWindow.effectsVisible && playing && visible && !Bridge.reduceMotion

    anchors.fill: parent
    opacity: playing ? 1 : 0
    Behavior on opacity {
        enabled: !Bridge.reduceMotion
        NumberAnimation { duration: 250 }
    }

    function repaintActive() {
        if (artCanvas.visible) artCanvas.requestPaint();
        if (waveCanvas.visible) waveCanvas.requestPaint();
    }
    onCol1Changed: repaintActive()
    onCol2Changed: repaintActive()
    onCornerRadiusChanged: repaintActive()

    Canvas {
        id: artCanvas
        width: visible ? parent.width : 0
        height: visible ? parent.height : 0
        visible: hostWindow.effectsVisible && mfx.opacity > 0 && mfx.effectKind !== "wave" && mfx.effectKind !== "none"
        property real time: 0
        readonly property real tau: Math.PI * 2
        readonly property color primary: lift(mfx.col1)
        readonly property color secondary: lift(mfx.col2)
        readonly property color frost: "#eaf3ff"
        // Unit-height brushes follow each ray's transform. Only palette changes
        // require rebuilding the color stops.
        property var brushes: ({})
        readonly property int bandCount: Bridge.visualizerBars
        onBandCountChanged: {
            // The spectrum gradient at each index depends on the band count.
            brushes = ({});
            if (visible && mfx.effectKind === "spectrum") requestPaint();
        }
        onPrimaryChanged: brushes = ({})
        onSecondaryChanged: brushes = ({})
        onAvailableChanged: brushes = ({})

        function verticalBrush(ctx, family, index, count, start, end) {
            let row = brushes[family];
            if (!row) row = brushes[family] = [];
            if (row[index]) return row[index];
            const color = mix(start, end, index / (count - 1));
            const brush = ctx.createLinearGradient(0, 0, 0, 1);
            if (family === "spectrum") {
                brush.addColorStop(0, tint(mix(color, frost, 0.40), 0.73));
                brush.addColorStop(0.24, color);
                brush.addColorStop(0.67, tint(color, 0.44));
            } else {
                brush.addColorStop(0, tint(color, 0));
                brush.addColorStop(0.55, tint(color, 0.33));
                brush.addColorStop(0.86, color);
            }
            brush.addColorStop(1, tint(color, 0));
            row[index] = brush;
            return brush;
        }

        // Coordinates and sizes stay stable between frames and palette changes.
        readonly property var orbs: [
            [0.12, 0.82, 0.21, 0.23], [0.82, 0.31, 0.33, 0.29],
            [0.59, 0.94, 0.26, 0.34], [0.36, 0.53, 0.13, 0.47],
            [0.94, 0.77, 0.19, 0.42], [0.71, 0.57, 0.12, 0.56],
            [0.25, 0.24, 0.084, 0.64], [0.49, 0.75, 0.064, 0.71]
        ]

        FrameAnimation {
            running: mfx.activeAnim && artCanvas.visible
            onTriggered: {
                artCanvas.time += Math.min(frameTime, 0.05);
                artCanvas.requestPaint();
            }
        }
        onVisibleChanged: {
            if (visible) requestPaint();
            else brushes = ({});
        }
        onWidthChanged: if (visible) requestPaint()
        onHeightChanged: if (visible) requestPaint()
        Connections {
            target: mfx
            function onEffectKindChanged() {
                if (artCanvas.visible) artCanvas.requestPaint();
            }
        }

        function tint(color, opacity) {
            return Qt.rgba(color.r, color.g, color.b, opacity);
        }

        function mix(a, b, amount) {
            return Qt.rgba(a.r + (b.r - a.r) * amount,
                           a.g + (b.g - a.g) * amount,
                           a.b + (b.b - a.b) * amount, 1);
        }

        function lift(color) {
            const peak = Math.max(color.r, color.g, color.b);
            return mix(color, frost, 0.10 + (1 - peak) * 0.22);
        }

        function disc(ctx, x, y, radius) {
            ctx.beginPath();
            ctx.arc(x, y, radius, 0, tau);
        }

        function glow(ctx, x, y, radius, color, opacity) {
            const light = ctx.createRadialGradient(x, y, 0, x, y, radius);
            light.addColorStop(0, tint(color, opacity));
            light.addColorStop(0.48, tint(color, opacity * 0.32));
            light.addColorStop(1, tint(color, 0));
            ctx.fillStyle = light;
            ctx.fillRect(x - radius, y - radius, radius * 2, radius * 2);
        }

        function wash(ctx, strength) {
            const wash = ctx.createLinearGradient(0, height, width, 0);
            wash.addColorStop(0, tint(primary, strength));
            wash.addColorStop(0.53, tint(primary, strength * 0.24));
            wash.addColorStop(1, tint(secondary, strength * 1.1));
            ctx.fillStyle = wash;
            ctx.fillRect(0, 0, width, height);
        }

        function curtainY(u, phase, offset) {
            return height * (0.63 + offset - 0.27 * u
                - 0.155 * Math.sin(tau * u + phase)
                + 0.055 * Math.sin(tau * 2 * u - phase * 0.55));
        }

        function auroraCurtain(ctx, phase, offset, depth, start, end, intensity) {
            const first = width * 0.09;
            const last = width * 1.02;
            const step = (last - first) / 39;

            // Adjacent vertical rays form the curtain. Their bright ends follow the same fold.
            for (let i = 0; i < 40; i++) {
                const u = i / 39;
                const x = first + step * i;
                const y = curtainY(u, phase, offset);
                const length = height * depth * (0.79 + 0.21 * Math.cos(tau * u + phase));
                const fade = Math.sin(Math.PI * u) * (0.35 + 0.65 * u);
                const shimmer = 0.80 + 0.20 * Math.sin(i * 2.10 + phase);
                ctx.save();
                ctx.translate(x, y - length);
                ctx.scale(1, length + height * 0.08);
                ctx.globalAlpha = intensity * fade * shimmer;
                ctx.fillStyle = verticalBrush(ctx, offset < 0 ? "rear" : "front", i, 40, start, end);
                ctx.fillRect(-step * 0.52, 0, step * 1.04, 1);
                ctx.restore();
            }

            const edge = ctx.createLinearGradient(first, 0, last, 0);
            edge.addColorStop(0, tint(start, 0));
            edge.addColorStop(0.35, tint(start, intensity * 0.47));
            edge.addColorStop(0.72, tint(mix(end, frost, 0.42), intensity * 0.92));
            edge.addColorStop(1, tint(end, 0));
            ctx.beginPath();
            ctx.moveTo(first, curtainY(0, phase, offset) + height * 0.012);
            for (let i = 1; i < 40; i++) {
                ctx.lineTo(first + step * i, curtainY(i / 39, phase, offset) + height * 0.012);
            }
            ctx.strokeStyle = edge;
            ctx.lineWidth = Math.max(0.65, 1.05 * hostWindow.s);
            ctx.stroke();
        }

        function aurora(ctx) {
            wash(ctx, 0.09);
            const drift = Math.sin(time * 0.44);
            glow(ctx, width * 0.71, height * 0.28, height * 1.53, secondary, 0.27);
            auroraCurtain(ctx, 0.86 + drift * 0.58, -0.10, 0.59, secondary, primary, 0.40);
            auroraCurtain(ctx, -0.69 - drift * 0.73, 0.12, 0.51, primary, secondary, 0.61);
        }

        function orbit(ctx) {
            wash(ctx, 0.10);
            const x = width * 0.70;
            const y = height * 0.53;
            const tilt = -0.26 + Math.sin(time * 0.43) * 0.08;
            glow(ctx, x, y, height * 1.45, secondary, 0.27);
            glow(ctx, x, y, height * 0.29, primary, 0.23);

            ctx.save();
            ctx.translate(x, y);
            ctx.rotate(tilt);
            for (let i = 0; i < 2; i++) {
                const rx = width * (i === 0 ? 0.28 : 0.37);
                const ry = height * (i === 0 ? 0.23 : 0.36);
                const color = i === 0 ? primary : secondary;
                const angle = i === 0 ? time * 0.79 + 2.18 : -time * 0.55 - 0.62;

                const rail = ctx.createLinearGradient(-rx, 0, rx, 0);
                rail.addColorStop(0, tint(color, 0.08));
                rail.addColorStop(0.36, tint(color, 0.34));
                rail.addColorStop(1, tint(color, 0.22));
                ctx.beginPath();
                ctx.ellipse(-rx, -ry, rx * 2, ry * 2);
                ctx.lineWidth = Math.max(0.75, 0.90 * hostWindow.s);
                ctx.strokeStyle = rail;
                ctx.stroke();

                const sx = Math.cos(angle) * rx;
                const sy = Math.sin(angle) * ry;
                const head = mix(color, frost, 0.57);
                for (let j = 4; j > 0; j--) {
                    const trail = angle + (i === 0 ? -1 : 1) * j * 0.083;
                    disc(ctx, Math.cos(trail) * rx, Math.sin(trail) * ry,
                         (1.64 - j * 0.23) * hostWindow.s);
                    ctx.fillStyle = tint(color, 0.46 - j * 0.08);
                    ctx.fill();
                }
                glow(ctx, sx, sy, 9 * hostWindow.s, color, 0.66);
                disc(ctx, sx, sy, (i === 0 ? 2.0 : 1.6) * hostWindow.s);
                ctx.fillStyle = tint(head, 0.91);
                ctx.fill();
            }
            ctx.restore();
        }

        function spectrum(ctx) {
            wash(ctx, 0.08);
            const center = width * (0.68 + 0.13 * Math.sin(time * 0.51));
            glow(ctx, center, height * 0.52, height * 1.34, primary, 0.26);
            const left = width * 0.15;
            const span = width - left;
            const count = bandCount;
            const pitch = span / count;
            const baseline = height * 0.84;

            // Several slow envelopes keep the bands moving together without a flashing peak.
            for (let i = 0; i < count; i++) {
                const u = i / (count - 1);
                const x = left + (i + 0.5) * pitch;
                const carrier = 0.47 + 0.27 * Math.sin(u * 10 - time * 1.54)
                                     + 0.14 * Math.cos(u * 21 + time * 1.18);
                const level = 0.19 + carrier * (0.65 + 0.35 * Math.sin(Math.PI * u));
                const light = Math.max(0, 1 - Math.abs(x - center) / (width * 0.41));
                const length = (0.18 + 0.71 * level) * height;
                const top = baseline - length;
                const opacity = (0.16 + 0.49 * light) * Math.sin(Math.PI * (0.1 + 0.88 * u));
                const widthOfBand = pitch * (i % 3 === 0 ? 0.43 : 0.60);
                const radius = widthOfBand / 2;
                const bandHeight = length + height * 0.15;
                ctx.save();
                ctx.translate(x, top);
                ctx.scale(1, bandHeight);
                ctx.globalAlpha = opacity;
                ctx.fillStyle = verticalBrush(ctx, "spectrum", i, count, primary, secondary);
                ctx.beginPath();
                ctx.roundedRect(-radius, 0, widthOfBand, 1, radius, radius / bandHeight);
                ctx.fill();
                ctx.restore();
            }
        }

        function starfield(ctx) {
            wash(ctx, 0.10);
            glow(ctx, width * 0.77, height * 0.45, height * 1.55, secondary, 0.26);
            glow(ctx, width * 0.28, height * 0.84, height * 0.89, primary, 0.14);

            const count = Math.max(16, Math.min(32, Math.round(width / (10 * hostWindow.s))));
            for (let index = 0; index < count; index++) {
                // Incommensurate steps distribute stars without changing their seed while drawing.
                const depth = (index % 5) / 4;
                const u = (index * 0.618033989 + 0.21 + time * (0.006 + depth * 0.008)) % 1;
                const v = (index * 0.381966011 + index * index * 0.017 + 0.19) % 1;
                const x = u * width;
                const y = (0.12 + 0.76 * v) * height;
                const twinkle = 0.70 + 0.30 * Math.sin(time * (1.25 + depth) + index * 2.4);
                const fade = Math.min(1, 10 * u, 10 * (1 - u)) * (0.58 + 0.42 * u);
                const sparkle = index % 9 === 4;
                const color = mix(index % 2 === 0 ? primary : secondary, frost, 0.56);
                const brightness = fade * twinkle * (0.36 + depth * 0.34);
                const radius = (0.48 + depth * 0.62) * hostWindow.s;
                if (sparkle) {
                    glow(ctx, x, y, 5.5 * hostWindow.s, color, brightness * 0.45);
                    ctx.strokeStyle = tint(color, brightness * 0.60);
                    ctx.lineWidth = Math.max(0.65, 0.62 * hostWindow.s);
                    ctx.beginPath();
                    ctx.moveTo(x - 3.1 * hostWindow.s, y);
                    ctx.lineTo(x + 3.1 * hostWindow.s, y);
                    ctx.moveTo(x, y - 2.5 * hostWindow.s);
                    ctx.lineTo(x, y + 2.5 * hostWindow.s);
                    ctx.stroke();
                }
                disc(ctx, x, y, radius);
                ctx.fillStyle = tint(color, brightness);
                ctx.fill();
            }
        }

        function particles(ctx) {
            wash(ctx, 0.10);
            const size = Math.min(height, width * 0.43);
            for (let index = 0; index < orbs.length; index++) {
                const orb = orbs[index];
                const phase = time * orb[3] + index * 1.14;
                const cx = width * orb[0] + size * 0.20 * Math.sin(phase);
                const cy = height * orb[1] + size * 0.15 * Math.cos(phase * 0.82);
                const radius = size * orb[2];
                const color = index % 2 === 0 ? primary : secondary;
                const rim = mix(color, frost, 0.32);
                const front = index >= 3;
                const sphere = ctx.createRadialGradient(cx - radius * 0.29, cy - radius * 0.35, 0,
                                                       cx, cy, radius);
                sphere.addColorStop(0, tint(rim, front ? 0.52 : 0.35));
                sphere.addColorStop(0.18, tint(color, front ? 0.36 : 0.23));
                sphere.addColorStop(0.59, tint(color, 0.10));
                sphere.addColorStop(0.88, tint(color, 0.23));
                sphere.addColorStop(0.96, tint(rim, front ? 0.44 : 0.25));
                sphere.addColorStop(1, tint(color, 0));
                disc(ctx, cx, cy, radius);
                ctx.fillStyle = sphere;
                ctx.fill();
            }
        }

        function neon(ctx, radius) {
            wash(ctx, 0.11);
            const pad = Math.min(2.6 * hostWindow.s, height * 0.12, width * 0.12);
            const innerHeight = height - pad * 2;
            const innerWidth = width - pad * 2;
            const innerRadius = Math.max(0, Math.min(radius - pad, innerWidth / 2, innerHeight / 2));
            const drift = 0.50 + 0.24 * Math.sin(time * 0.78);
            const tube = ctx.createLinearGradient(0, height * 0.75, width, height * 0.20);
            tube.addColorStop(0, tint(primary, 0.77));
            tube.addColorStop(drift, tint(mix(mix(primary, secondary, drift), frost, 0.45), 0.92));
            tube.addColorStop(1, tint(secondary, 0.77));

            ctx.beginPath();
            ctx.roundedRect(pad, pad, innerWidth, innerHeight, innerRadius, innerRadius);
            ctx.strokeStyle = tube;
            ctx.globalAlpha = 0.11;
            ctx.lineWidth = 11 * hostWindow.s;
            ctx.stroke();
            ctx.globalAlpha = 0.22;
            ctx.lineWidth = 5 * hostWindow.s;
            ctx.stroke();
            ctx.globalAlpha = 0.58;
            ctx.lineWidth = 2.3 * hostWindow.s;
            ctx.stroke();
            ctx.globalAlpha = 1;
            ctx.lineWidth = Math.max(0.7, 0.95 * hostWindow.s);
            ctx.stroke();
        }

        onPaint: {
            const ctx = getContext("2d");
            ctx.clearRect(0, 0, width, height);
            if (width <= 6 || height <= 6) return;
            const radius = Math.min(mfx.cornerRadius, width / 2, height / 2);
            ctx.save();
            ctx.beginPath();
            ctx.roundedRect(0, 0, width, height, radius, radius);
            ctx.clip();
            switch (mfx.effectKind) {
            case "aurora": aurora(ctx); break;
            case "orbit": orbit(ctx); break;
            case "starfield": starfield(ctx); break;
            case "spectrum": spectrum(ctx); break;
            case "particles": particles(ctx); break;
            case "neon": neon(ctx, radius); break;
            }
            ctx.restore();
        }
    }

    // The wave keeps its existing paths and phase speed.
    Canvas {
        id: waveCanvas
        width: visible ? parent.width : 0
        height: visible ? parent.height : 0
        visible: hostWindow.effectsVisible && mfx.opacity > 0 && mfx.visible && mfx.effectKind === "wave"
        property real phase: 0.0
        FrameAnimation {
            running: mfx.activeAnim && mfx.effectKind === "wave"
            onTriggered: {
                waveCanvas.phase += 3.333 * Math.min(0.05, Math.max(0.002, frameTime));
                waveCanvas.requestPaint();
            }
        }
        onWidthChanged: if (visible) requestPaint()
        onHeightChanged: if (visible) requestPaint()
        onPaint: {
            var ctx = getContext("2d");
            ctx.clearRect(0, 0, width, height);
            if (width <= 0 || height <= 0) return;
            ctx.save();
            ctx.beginPath();
            ctx.roundedRect(0, 0, width, height, mfx.cornerRadius, mfx.cornerRadius);
            ctx.clip();

            var waves = [
                { amp: height * 0.16, freq: 0.026, speed: 1.0, base: height * 0.62, col: mfx.col1, alpha: 0.26 },
                { amp: height * 0.13, freq: 0.034, speed: -1.35, base: height * 0.68, col: mfx.col2, alpha: 0.24 },
                { amp: height * 0.10, freq: 0.045, speed: 1.7, base: height * 0.74, col: mfx.col1, alpha: 0.18 }
            ];
            for (var w = 0; w < waves.length; w++) {
                var cfg = waves[w];
                ctx.beginPath();
                ctx.moveTo(0, height);
                for (var x = 0; x <= width; x += 6) {
                    var y = cfg.base + Math.sin(x * cfg.freq + phase * cfg.speed + w * 1.4) * cfg.amp;
                    ctx.lineTo(x, y);
                }
                ctx.lineTo(width, height);
                ctx.closePath();
                ctx.fillStyle = Qt.rgba(cfg.col.r, cfg.col.g, cfg.col.b, cfg.alpha);
                ctx.fill();
            }
            ctx.restore();
        }
    }
}
