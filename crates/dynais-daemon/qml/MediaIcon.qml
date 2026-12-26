import QtQuick
import QtQuick.Window

Image {
    required property var hostWindow
    id: ic
    property string kind: "play"
    property color iconColor: "#ffffff"
    width: 12 * hostWindow.s
    height: 12 * hostWindow.s
    anchors.centerIn: parent
    fillMode: Image.PreserveAspectFit
    smooth: true
    asynchronous: true
    sourceSize.width: Math.max(24, Math.ceil(width * 2))
    sourceSize.height: Math.max(24, Math.ceil(height * 2))

    function svgFor(k, colStr) {
        var body = "";
        if (k === "play") {
            body = "<path d='M6 4l14 8-14 8z' fill='" + colStr + "'/>";
        } else if (k === "pause") {
            body = "<rect x='5' y='4' width='5' height='16' rx='1' fill='" + colStr + "'/><rect x='14' y='4' width='5' height='16' rx='1' fill='" + colStr + "'/>";
        } else if (k === "prev") {
            body = "<rect x='4' y='4.5' width='3.5' height='15' rx='1' fill='" + colStr + "'/><path d='M20 4.5L9 12l11 7.5z' fill='" + colStr + "'/>";
        } else if (k === "next") {
            body = "<path d='M4 4.5L15 12 4 19.5z' fill='" + colStr + "'/><rect x='16.5' y='4.5' width='3.5' height='15' rx='1' fill='" + colStr + "'/>";
        }
        var svg = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'>" + body + "</svg>";
        return "image://dynais-icon/" + encodeURIComponent(svg);
    }

    // Hidden panels and OSDs have no image request until first shown.
    source: visible ? svgFor(ic.kind, String(ic.iconColor)) : ""
}
