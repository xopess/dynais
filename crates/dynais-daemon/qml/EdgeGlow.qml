import QtQuick
import QtQuick.Window

Item {
    required property var hostWindow
    id: dndEdgeGlowOverlay
    enabled: false
    property string fx: hostWindow.effectiveGlowFx
    property bool isEdgeFx: true
    visible: true
    property real thick: Math.max(1, Math.min(10, Bridge.dndGlowThickness || 3))
    property real padPx: Math.ceil((6 + thick * 1.4) * hostWindow.s)
    x: hostWindow.islandPill.x - padPx
    readonly property real topPad: Math.min(padPx, Math.max(0, hostWindow.islandPill.y))
    y: hostWindow.islandPill.y - topPad
    width: hostWindow.islandPill.width + padPx * 2
    height: hostWindow.islandPill.height + padPx + topPad
    property color c1: Bridge.dndGlowColor1
    property color c2: Bridge.dndGlowColor2

    // Effect 1: BREATHE (EDGE) — Smooth breathing luminous dual-halo around the pill perimeter
    Rectangle {
        visible: dndEdgeGlowOverlay.fx === "breathe_edge"
        antialiasing: true
        anchors.centerIn: parent
        property real breath: 0.5 - 0.5 * Math.cos(hostWindow.dndGlowProg * Math.PI * 2)
        property real expand: Math.min(dndEdgeGlowOverlay.padPx * 1.2, dndEdgeGlowOverlay.thick * (0.8 + 0.55 * breath) * hostWindow.s)
        width: hostWindow.islandPill.width + expand
        height: hostWindow.islandPill.height + expand / 2 + Math.min(expand / 2, dndEdgeGlowOverlay.topPad)
        anchors.verticalCenterOffset: (dndEdgeGlowOverlay.topPad - dndEdgeGlowOverlay.padPx + expand / 2 - Math.min(expand / 2, dndEdgeGlowOverlay.topPad)) / 2
        radius: Math.min(width * 0.5, height * 0.5, hostWindow.islandPill.radius + expand * 0.5)
        color: "transparent"
        border.width: Math.max(1.0, dndEdgeGlowOverlay.thick * (0.55 + 0.45 * breath) * hostWindow.s)
        border.color: Qt.rgba(dndEdgeGlowOverlay.c1.r, dndEdgeGlowOverlay.c1.g, dndEdgeGlowOverlay.c1.b, (0.45 + 0.50 * breath) * hostWindow.dndGlowAlpha)
    }
    Rectangle {
        visible: dndEdgeGlowOverlay.fx === "breathe_edge"
        antialiasing: true
        anchors.centerIn: parent
        property real breath: 0.5 - 0.5 * Math.cos(hostWindow.dndGlowProg * Math.PI * 2)
        property real expand: Math.min(dndEdgeGlowOverlay.padPx * 1.9, (dndEdgeGlowOverlay.thick * (1.5 + 0.7 * breath) + 2.5) * hostWindow.s)
        width: hostWindow.islandPill.width + expand
        height: hostWindow.islandPill.height + expand / 2 + Math.min(expand / 2, dndEdgeGlowOverlay.topPad)
        anchors.verticalCenterOffset: (dndEdgeGlowOverlay.topPad - dndEdgeGlowOverlay.padPx + expand / 2 - Math.min(expand / 2, dndEdgeGlowOverlay.topPad)) / 2
        radius: Math.min(width * 0.5, height * 0.5, hostWindow.islandPill.radius + expand * 0.5)
        color: "transparent"
        border.width: Math.max(1.0, dndEdgeGlowOverlay.thick * (0.40 + 0.35 * breath) * hostWindow.s)
        border.color: Qt.rgba(dndEdgeGlowOverlay.c2.r, dndEdgeGlowOverlay.c2.g, dndEdgeGlowOverlay.c2.b, (0.18 + 0.28 * breath) * hostWindow.dndGlowAlpha)
    }

    // Effect 2: ORBIT — Seamless glowing dual-comet racing around the rounded island border
    Canvas {
        id: dndOrbitCanvas
        anchors.fill: parent
        antialiasing: true
        visible: dndEdgeGlowOverlay.visible && dndEdgeGlowOverlay.fx === "orbit"
        property real prog: hostWindow.dndGlowProg
        property real alp: hostWindow.dndGlowAlpha
        property real rad: hostWindow.islandPill.radius
        onProgChanged: if (visible) requestPaint()
        onAlpChanged: if (visible) requestPaint()
        onRadChanged: if (visible) requestPaint()
        onWidthChanged: if (visible) requestPaint()
        onHeightChanged: if (visible) requestPaint()
        Component.onCompleted: if (visible) requestPaint()
        onPaint: {
            var ctx = getContext("2d");
            ctx.clearRect(0, 0, width, height);
            if (alp <= 0.005 || width <= 4 || height <= 4) return;
            var pad = dndEdgeGlowOverlay.padPx - 0.5 * hostWindow.s;
            var th = dndEdgeGlowOverlay.thick * hostWindow.s;
            var w = Math.max(8, width - pad * 2);
            var top = Math.max(th / 2, dndEdgeGlowOverlay.topPad - 0.5 * hostWindow.s);
            var h = Math.max(8, height - pad - top);
            var r = Math.min(rad + 0.5 * hostWindow.s, h / 2, w / 2);
            var perim = Math.max(1, 2 * (w - 2 * r) + 2 * (h - 2 * r) + 2 * Math.PI * r);

            ctx.save();
            ctx.translate(0, top - pad);
            ctx.beginPath();
            ctx.moveTo(pad + r, pad);
            ctx.lineTo(pad + w - r, pad);
            ctx.arcTo(pad + w, pad, pad + w, pad + r, r);
            ctx.lineTo(pad + w, pad + h - r);
            ctx.arcTo(pad + w, pad + h, pad + w - r, pad + h, r);
            ctx.lineTo(pad + r, pad + h);
            ctx.arcTo(pad, pad + h, pad, pad + h - r, r);
            ctx.lineTo(pad, pad + r);
            ctx.arcTo(pad, pad, pad + r, pad, r);
            ctx.closePath();

            var c1 = dndEdgeGlowOverlay.c1;
            var c2 = dndEdgeGlowOverlay.c2;

            // Subtle ambient perimeter ring
            ctx.setLineDash([]);
            ctx.strokeStyle = Qt.rgba(c1.r, c1.g, c1.b, 0.20 * alp);
            ctx.lineWidth = Math.max(1.0, th * 0.55);
            ctx.stroke();

            // Seamless dash period: arcLen + gap === perim (zero jump/teleport!)
            var arcLen = Math.min(perim * 0.34, Math.max(20 * hostWindow.s, perim * 0.24));
            var gap = Math.max(1.0, perim - arcLen);
            var offset1 = -prog * perim * 2.0;
            var offset2 = offset1 - perim * 0.5;
            ctx.lineCap = "round";

            // Comet 1 soft bloom + bright core
            ctx.setLineDash([arcLen, gap]);
            ctx.lineDashOffset = offset1;
            ctx.strokeStyle = Qt.rgba(c1.r, c1.g, c1.b, 0.30 * alp);
            ctx.lineWidth = th * 2.1;
            ctx.stroke();

            ctx.strokeStyle = Qt.rgba(c1.r, c1.g, c1.b, 0.96 * alp);
            ctx.lineWidth = th;
            ctx.stroke();

            // Comet 2 (opposite side) soft bloom + core
            ctx.lineDashOffset = offset2;
            ctx.strokeStyle = Qt.rgba(c2.r, c2.g, c2.b, 0.26 * alp);
            ctx.lineWidth = th * 1.85;
            ctx.stroke();

            ctx.strokeStyle = Qt.rgba(c2.r, c2.g, c2.b, 0.85 * alp);
            ctx.lineWidth = Math.max(1.0, th * 0.85);
            ctx.stroke();

            ctx.restore();
        }
    }

    // Effect 3: SHIMMER (EDGE) — Luminous dual-color gradient flow sweeping across the pill border
    Canvas {
        id: dndShimmerCanvas
        anchors.fill: parent
        antialiasing: true
        visible: dndEdgeGlowOverlay.visible && dndEdgeGlowOverlay.fx === "shimmer_edge"
        property real prog: hostWindow.dndGlowProg
        property real alp: hostWindow.dndGlowAlpha
        property real rad: hostWindow.islandPill.radius
        onProgChanged: if (visible) requestPaint()
        onAlpChanged: if (visible) requestPaint()
        onRadChanged: if (visible) requestPaint()
        onWidthChanged: if (visible) requestPaint()
        onHeightChanged: if (visible) requestPaint()
        Component.onCompleted: if (visible) requestPaint()
        onPaint: {
            var ctx = getContext("2d");
            ctx.clearRect(0, 0, width, height);
            if (alp <= 0.005 || width <= 4 || height <= 4) return;
            var pad = dndEdgeGlowOverlay.padPx - 0.5 * hostWindow.s;
            var th = dndEdgeGlowOverlay.thick * hostWindow.s;
            var w = Math.max(8, width - pad * 2);
            var top = Math.max(th / 2, dndEdgeGlowOverlay.topPad - 0.5 * hostWindow.s);
            var h = Math.max(8, height - pad - top);
            var r = Math.min(rad + 0.5 * hostWindow.s, h / 2, w / 2);
            var c1 = dndEdgeGlowOverlay.c1;
            var c2 = dndEdgeGlowOverlay.c2;
            var shift = (prog * 2.2 - 0.6) * w;

            var bloomGrad = ctx.createLinearGradient(pad + shift - w * 0.55, pad, pad + shift + w * 0.55, pad + h);
            bloomGrad.addColorStop(0.0, Qt.rgba(c1.r, c1.g, c1.b, 0.08 * alp));
            bloomGrad.addColorStop(0.35, Qt.rgba(c1.r, c1.g, c1.b, 0.32 * alp));
            bloomGrad.addColorStop(0.52, Qt.rgba(1.0, 1.0, 1.0, 0.26 * alp));
            bloomGrad.addColorStop(0.72, Qt.rgba(c2.r, c2.g, c2.b, 0.32 * alp));
            bloomGrad.addColorStop(1.0, Qt.rgba(c2.r, c2.g, c2.b, 0.08 * alp));

            var grad = ctx.createLinearGradient(pad + shift - w * 0.55, pad, pad + shift + w * 0.55, pad + h);
            grad.addColorStop(0.0, Qt.rgba(c1.r, c1.g, c1.b, 0.22 * alp));
            grad.addColorStop(0.35, Qt.rgba(c1.r, c1.g, c1.b, 0.96 * alp));
            grad.addColorStop(0.52, Qt.rgba(1.0, 1.0, 1.0, 0.88 * alp));
            grad.addColorStop(0.72, Qt.rgba(c2.r, c2.g, c2.b, 0.96 * alp));
            grad.addColorStop(1.0, Qt.rgba(c2.r, c2.g, c2.b, 0.22 * alp));

            ctx.save();
            ctx.translate(0, top - pad);
            ctx.beginPath();
            ctx.moveTo(pad + r, pad);
            ctx.lineTo(pad + w - r, pad);
            ctx.arcTo(pad + w, pad, pad + w, pad + r, r);
            ctx.lineTo(pad + w, pad + h - r);
            ctx.arcTo(pad + w, pad + h, pad + w - r, pad + h, r);
            ctx.lineTo(pad + r, pad + h);
            ctx.arcTo(pad, pad + h, pad, pad + h - r, r);
            ctx.lineTo(pad, pad + r);
            ctx.arcTo(pad, pad, pad + r, pad, r);
            ctx.closePath();

            ctx.strokeStyle = bloomGrad;
            ctx.lineWidth = th * 2.1;
            ctx.stroke();

            ctx.strokeStyle = grad;
            ctx.lineWidth = th;
            ctx.stroke();
            ctx.restore();
        }
    }
}
