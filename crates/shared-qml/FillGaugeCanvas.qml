import QtQuick
import QtQuick.Window

Canvas {
    required property var hostWindow
    id: fgCanvas
    transform: Scale { origin.x: fgCanvas.width / 2; xScale: fgCanvas.LayoutMirroring.enabled ? -1 : 1 }
    property real frac: 0.0
    property color fillColor: hostWindow.accentCol
    property real cornerRadius: 10 * hostWindow.s
    readonly property bool glassMode: !!hostWindow.look.glass
    antialiasing: true
    onFracChanged: if (visible) requestPaint()
    onFillColorChanged: if (visible) requestPaint()
    onCornerRadiusChanged: if (visible) requestPaint()
    onGlassModeChanged: if (visible) requestPaint()
    onWidthChanged: if (visible) requestPaint()
    onHeightChanged: if (visible) requestPaint()
    onVisibleChanged: if (visible) requestPaint()
    Component.onCompleted: if (visible) requestPaint()
    onPaint: {
        var ctx = getContext("2d");
        ctx.clearRect(0, 0, width, height);
        if (frac <= 0.002 || width <= 2 || height <= 2) return;
        var r = Math.min(cornerRadius, height * 0.5, width * 0.5);
        var fillW = Math.max(0, Math.min(width, width * frac));

        ctx.save();
        ctx.beginPath();
        ctx.moveTo(r, 0);
        ctx.lineTo(width - r, 0);
        ctx.arcTo(width, 0, width, r, r);
        ctx.lineTo(width, height - r);
        ctx.arcTo(width, height, width - r, height, r);
        ctx.lineTo(r, height);
        ctx.arcTo(0, height, 0, height - r, r);
        ctx.lineTo(0, r);
        ctx.arcTo(0, 0, r, 0, r);
        ctx.closePath();
        ctx.clip();

        ctx.globalAlpha = glassMode ? 0.80 : 1.0;
        var grad = ctx.createLinearGradient(0, 0, width, 0);
        grad.addColorStop(0.0, Qt.darker(fillColor, 1.14));
        grad.addColorStop(1.0, fillColor);
        ctx.fillStyle = grad;
        ctx.fillRect(0, 0, fillW, height);

        if (glassMode) {
            ctx.globalAlpha = 1.0;
            var sheen = ctx.createLinearGradient(0, 0, 0, height);
            sheen.addColorStop(0.0, "rgba(255, 255, 255, 0.34)");
            sheen.addColorStop(0.42, "rgba(255, 255, 255, 0.04)");
            sheen.addColorStop(0.65, "rgba(0, 0, 0, 0.0)");
            sheen.addColorStop(1.0, "rgba(140, 210, 255, 0.16)");
            ctx.fillStyle = sheen;
            ctx.fillRect(0, 0, fillW, height);
        }

        if (frac > 0.02 && frac < 0.99) {
            ctx.globalAlpha = 1.0;
            var edgeGrad = ctx.createLinearGradient(Math.max(0, fillW - 6 * hostWindow.s), 0, fillW, 0);
            edgeGrad.addColorStop(0.0, Qt.rgba(1, 1, 1, 0.0));
            edgeGrad.addColorStop(1.0, Qt.rgba(1, 1, 1, glassMode ? 0.42 : 0.28));
            ctx.fillStyle = edgeGrad;
            ctx.fillRect(Math.max(0, fillW - 6 * hostWindow.s), 0, Math.min(fillW, 6 * hostWindow.s), height);
        }
        ctx.restore();
    }
}
