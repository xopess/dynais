import QtQuick
import QtQuick.Layouts
import QtQuick.Window

Image {
    required property var hostWindow
    id: cico
    property string kind: "island"
    property color iconColor: hostWindow.mutedColor
    width: 16
    height: 16
    fillMode: Image.PreserveAspectFit
    smooth: true
    asynchronous: true
    sourceSize.width: 32
    sourceSize.height: 32

    function svgFor(k, colStr) {
        var b = "";
        if (k === "island") {
            b = "<rect x='3' y='7.5' width='18' height='9' rx='4.5' fill='none' stroke='" + colStr + "' stroke-width='2'/>"
              + "<circle cx='8.5' cy='12' r='1.5' fill='" + colStr + "'/>";
        } else if (k === "theme") {
            b = "<path d='M12 3a9 9 0 0 0 0 18h1.5a2.5 2.5 0 0 0 0-5H12a2 2 0 0 1 0-4h4.5A4.5 4.5 0 0 0 12 3z' fill='none' stroke='" + colStr + "' stroke-width='1.9' stroke-linejoin='round'/>"
              + "<circle cx='8' cy='10' r='1.1' fill='" + colStr + "'/><circle cx='11.5' cy='7.5' r='1.1' fill='" + colStr + "'/><circle cx='15.5' cy='9' r='1.1' fill='" + colStr + "'/>";
        } else if (k === "controls") {
            b = "<path d='M4 7h16M4 17h16' stroke='" + colStr + "' stroke-width='2' stroke-linecap='round'/>"
              + "<circle cx='9' cy='7' r='2.5' fill='" + colStr + "'/><circle cx='15' cy='17' r='2.5' fill='" + colStr + "'/>";
        } else if (k === "server") {
            b = "<path d='M3 4h18v6H3zM3 14h18v6H3zM7 7h1M7 17h1' fill='none' stroke='" + colStr + "' stroke-width='2' stroke-linejoin='round' stroke-linecap='round'/>";
        } else if (k === "transfer") {
            b = "<path d='M7 20V4L3 8M7 4l4 4M17 4v16l-4-4m4 4 4-4' fill='none' stroke='" + colStr + "' stroke-width='2' stroke-linejoin='round' stroke-linecap='round'/>";
        } else if (k === "clock") {
            b = "<g fill='none' stroke='" + colStr + "' stroke-width='2'><circle cx='12' cy='12' r='9'/><path d='M12 6v6l4 2'/></g>";
        } else if (k === "wifi") {
            b = "<path d='M2 8q10-9 20 0M5 12q7-6 14 0M8 16q4-4 8 0M12 20v-1' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round'/>";
        } else if (k === "bt-computer") {
            b = "<path d='M3 4h18v12H3zM12 16v4M8 20h8' fill='none' stroke='" + colStr + "' stroke-width='2' stroke-linejoin='round'/>";
        } else if (k === "widgets") {
            b = "<path d='M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM17.5 14v7M14 17.5h7' stroke='" + colStr + "' fill='none' stroke-width='2' stroke-linejoin='round' stroke-linecap='round'/>";
        } else if (k === "shortcuts") {
            b = "<rect x='3.5' y='3.5' width='7' height='7' rx='2' fill='none' stroke='" + colStr + "' stroke-width='1.9'/>"
              + "<rect x='13.5' y='3.5' width='7' height='7' rx='2' fill='none' stroke='" + colStr + "' stroke-width='1.9'/>"
              + "<rect x='3.5' y='13.5' width='7' height='7' rx='2' fill='none' stroke='" + colStr + "' stroke-width='1.9'/>"
              + "<rect x='13.5' y='13.5' width='7' height='7' rx='2' fill='none' stroke='" + colStr + "' stroke-width='1.9'/>";
        } else if (k === "media") {
            b = "<path d='M9 17.5V6.5l10-2v11' fill='none' stroke='" + colStr + "' stroke-width='1.9' stroke-linecap='round' stroke-linejoin='round'/>"
              + "<circle cx='6.8' cy='17.5' r='2.3' fill='none' stroke='" + colStr + "' stroke-width='1.9'/>"
              + "<circle cx='16.8' cy='15.5' r='2.3' fill='none' stroke='" + colStr + "' stroke-width='1.9'/>";
        } else if (k === "notifications") {
            b = "<path d='M18 15.5H6l1.5-2V10a4.5 4.5 0 0 1 9 0v3.5z' fill='none' stroke='" + colStr + "' stroke-width='1.9' stroke-linejoin='round'/>"
              + "<path d='M10 18.5a2 2 0 0 0 4 0' fill='none' stroke='" + colStr + "' stroke-width='1.9' stroke-linecap='round'/>";
        } else if (k === "search") {
            b = "<circle cx='10.5' cy='10.5' r='6' fill='none' stroke='" + colStr + "' stroke-width='2'/>"
              + "<path d='M15.2 15.2L20 20' stroke='" + colStr + "' stroke-width='2' stroke-linecap='round'/>";
        } else if (k === "power") {
            b = "<path d='M12 3.5v7.5M17.2 6.8a7.5 7.5 0 1 1-10.4 0' fill='none' stroke='" + colStr + "' stroke-width='2' stroke-linecap='round'/>";
        } else {
            b = "<circle cx='12' cy='12' r='3' fill='none' stroke='" + colStr + "' stroke-width='1.9'/>"
              + "<path d='M12 3.5v2M12 18.5v2M3.5 12h2M18.5 12h2M5.8 5.8l1.4 1.4M16.8 16.8l1.4 1.4M18.2 5.8l-1.4 1.4M7.2 16.8l-1.4 1.4' stroke='" + colStr + "' stroke-width='1.9' stroke-linecap='round'/>";
        }
        return "image://dynais-icon/" + encodeURIComponent("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'>" + b + "</svg>");
    }
    source: svgFor(kind, iconColor.toString())
}
