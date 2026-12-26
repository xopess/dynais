import QtQuick
import QtQuick.Window

Image {
    required property var hostWindow
    id: sic
    mirror: kind === "back" && LayoutMirroring.enabled
    property string kind: "wifi"
    property color iconColor: "#f8fafc"
    width: 14 * hostWindow.s
    height: 14 * hostWindow.s
    fillMode: Image.PreserveAspectFit
    smooth: true
    asynchronous: true
    sourceSize.width: Math.max(24, Math.ceil(width * 2))
    sourceSize.height: Math.max(24, Math.ceil(height * 2))

    function svgFor(k, colStr) {
        var body = "";
        if (k === "wifi" || k === "wifi-3") {
            body = "<circle cx='12' cy='19' r='1.7' fill='" + colStr + "'/>"
                 + "<path d='M8.5 15.5a5 5 0 0 1 7 0M5.2 12.2a9.5 9.5 0 0 1 13.6 0M2 9a14 14 0 0 1 20 0' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round'/>";
        } else if (k === "wifi-2") {
            body = "<circle cx='12' cy='19' r='1.7' fill='" + colStr + "'/>"
                 + "<path d='M8.5 15.5a5 5 0 0 1 7 0M5.2 12.2a9.5 9.5 0 0 1 13.6 0' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round'/>"
                 + "<path d='M2 9a14 14 0 0 1 20 0' fill='none' stroke='" + colStr + "' stroke-opacity='0.26' stroke-width='2.1' stroke-linecap='round'/>";
        } else if (k === "wifi-1") {
            body = "<circle cx='12' cy='19' r='1.7' fill='" + colStr + "'/>"
                 + "<path d='M8.5 15.5a5 5 0 0 1 7 0' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round'/>"
                 + "<path d='M5.2 12.2a9.5 9.5 0 0 1 13.6 0M2 9a14 14 0 0 1 20 0' fill='none' stroke='" + colStr + "' stroke-opacity='0.26' stroke-width='2.1' stroke-linecap='round'/>";
        } else if (k === "wifi-0") {
            body = "<circle cx='12' cy='19' r='1.7' fill='" + colStr + "' fill-opacity='0.65'/>"
                 + "<path d='M8.5 15.5a5 5 0 0 1 7 0M5.2 12.2a9.5 9.5 0 0 1 13.6 0M2 9a14 14 0 0 1 20 0' fill='none' stroke='" + colStr + "' stroke-opacity='0.32' stroke-width='2.1' stroke-linecap='round'/>";
        } else if (k === "wifi-off") {
            body = "<circle cx='12' cy='19' r='1.6' fill='" + colStr + "' fill-opacity='0.55'/>"
                 + "<path d='M8.5 15.5a5 5 0 0 1 7 0M5.2 12.2a9.5 9.5 0 0 1 13.6 0M2 9a14 14 0 0 1 20 0' fill='none' stroke='" + colStr + "' stroke-opacity='0.35' stroke-width='2.0' stroke-linecap='round'/>"
                 + "<path d='M4 4l16 16' fill='none' stroke='" + colStr + "' stroke-width='2.2' stroke-linecap='round'/>";
        } else if (k === "ethernet") {
            body = "<path d='M3 5h18v12h-4v3H7v-3H3zM7 6v5m3-5v5m4-5v5m3-5v5' fill='none' stroke='" + colStr + "' stroke-width='1.8' stroke-linejoin='round'/>";
        } else if (k === "eye" || k === "eye-off") {
            body = "<path d='M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12z' fill='none' stroke='" + colStr + "' stroke-width='1.8'/><circle cx='12' cy='12' r='2.6' fill='" + colStr + "'/>";
            if (k === "eye-off") body += "<path d='M3 3l18 18' stroke='" + colStr + "' stroke-width='2'/>";
        } else if (k === "bluetooth") {
            body = "<path d='M7 7l10 10-5 5V2l5 5L7 17' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round' stroke-linejoin='round'/>";
        } else if (k === "bt-phone") {
            body = "<rect x='6.5' y='2.5' width='11' height='19' rx='2.2' fill='none' stroke='" + colStr + "' stroke-width='1.9'/>"
                 + "<path d='M10.5 18.2h3' fill='none' stroke='" + colStr + "' stroke-width='1.9' stroke-linecap='round'/>";
        } else if (k === "bt-tv") {
            body = "<rect x='2.5' y='4.5' width='19' height='12.5' rx='2' fill='none' stroke='" + colStr + "' stroke-width='1.9'/>"
                 + "<path d='M8.5 20h7M12 17v3' fill='none' stroke='" + colStr + "' stroke-width='1.9' stroke-linecap='round'/>";
        } else if (k === "bt-headphones") {
            body = "<path d='M4 13v-1a8 8 0 0 1 16 0v1' fill='none' stroke='" + colStr + "' stroke-width='1.9' stroke-linecap='round'/>"
                 + "<rect x='3' y='13' width='4' height='7' rx='1.8' fill='none' stroke='" + colStr + "' stroke-width='1.8'/>"
                 + "<rect x='17' y='13' width='4' height='7' rx='1.8' fill='none' stroke='" + colStr + "' stroke-width='1.8'/>";
        } else if (k === "bt-speaker") {
            body = "<rect x='5' y='2.5' width='14' height='19' rx='2.4' fill='none' stroke='" + colStr + "' stroke-width='1.9'/>"
                 + "<circle cx='12' cy='7.5' r='1.4' fill='" + colStr + "'/>"
                 + "<circle cx='12' cy='14.5' r='3.6' fill='none' stroke='" + colStr + "' stroke-width='1.8'/>";
        } else if (k === "bt-gamepad") {
            body = "<path d='M6.5 8h11a4.5 4.5 0 0 1 4.3 5.7l-1 3.4a2.3 2.3 0 0 1-3.9.9L15 16H9l-1.9 2a2.3 2.3 0 0 1-3.9-.9l-1-3.4A4.5 4.5 0 0 1 6.5 8z' fill='none' stroke='" + colStr + "' stroke-width='1.8' stroke-linejoin='round'/>"
                 + "<path d='M7.5 11.2v3M6 12.7h3' fill='none' stroke='" + colStr + "' stroke-width='1.7' stroke-linecap='round'/>"
                 + "<circle cx='15.6' cy='11.8' r='1' fill='" + colStr + "'/><circle cx='17.6' cy='13.4' r='1' fill='" + colStr + "'/>";
        } else if (k === "bt-keyboard") {
            body = "<rect x='2.5' y='6' width='19' height='12' rx='2' fill='none' stroke='" + colStr + "' stroke-width='1.8'/>"
                 + "<path d='M6 10h1.5M9.5 10H11M13 10h1.5M16.5 10H18M6 13.5h1.5M9.5 13.5h5M16.5 13.5H18' fill='none' stroke='" + colStr + "' stroke-width='1.8' stroke-linecap='round'/>";
        } else if (k === "bt-mouse") {
            body = "<rect x='6.5' y='3' width='11' height='18' rx='5.5' fill='none' stroke='" + colStr + "' stroke-width='1.9'/>"
                 + "<path d='M12 7v3.2' fill='none' stroke='" + colStr + "' stroke-width='2' stroke-linecap='round'/>";
        } else if (k === "bt-computer" || k === "server") {
            body = "<rect x='4' y='4.5' width='16' height='11' rx='1.6' fill='none' stroke='" + colStr + "' stroke-width='1.8'/>"
                 + "<path d='M2 18.5h20' fill='none' stroke='" + colStr + "' stroke-width='2' stroke-linecap='round'/>";
        } else if (k === "bt-watch") {
            body = "<rect x='6.5' y='6' width='11' height='12' rx='2.5' fill='none' stroke='" + colStr + "' stroke-width='1.9'/>"
                 + "<path d='M9 6V3h6v3M9 18v3h6v-3' fill='none' stroke='" + colStr + "' stroke-width='1.7' stroke-linejoin='round'/>";
        } else if (k === "bt-camera") {
            body = "<path d='M4 8.5h3l1.5-2.5h7L17 8.5h3a1.5 1.5 0 0 1 1.5 1.5v8A1.5 1.5 0 0 1 20 19.5H4A1.5 1.5 0 0 1 2.5 18v-8A1.5 1.5 0 0 1 4 8.5z' fill='none' stroke='" + colStr + "' stroke-width='1.8' stroke-linejoin='round'/>"
                 + "<circle cx='12' cy='14' r='3' fill='none' stroke='" + colStr + "' stroke-width='1.8'/>";
        } else if (k === "bt-printer") {
            body = "<path d='M7 8V4h10v4M6 15H4a1.5 1.5 0 0 1-1.5-1.5v-4A1.5 1.5 0 0 1 4 8h16a1.5 1.5 0 0 1 1.5 1.5v4A1.5 1.5 0 0 1 20 15h-2' fill='none' stroke='" + colStr + "' stroke-width='1.8' stroke-linejoin='round'/>"
                 + "<rect x='7' y='13.5' width='10' height='6.5' rx='1' fill='none' stroke='" + colStr + "' stroke-width='1.8'/>";
        } else if (k === "transfer") {
            body = "<path d='M3 8.5V6a1.5 1.5 0 0 1 1.5-1.5H9L11.5 7H19A1.5 1.5 0 0 1 20.5 8.5V10M3 9h12M3 9v9.5H11m3-3h7m-3-3 3 3-3 3' fill='none' stroke='" + colStr + "' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'/>";
        } else if (k === "update") {
            body = "<path d='M4 10a8 8 0 0 1 13.4-3.8L20 9m0-4v4h-4M20 14a8 8 0 0 1-13.4 3.8L4 15m0 4v-4h4' fill='none' stroke='" + colStr + "' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'/>";
        } else if (k === "clock") {
            body = "<circle cx='12' cy='12' r='9' fill='none' stroke='" + colStr + "' stroke-width='2.1'/>"
                 + "<path d='M12 6.5V12l4 2.5' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round' stroke-linejoin='round'/>";
        } else if (k === "volume" || k === "volume-low" || k === "mute") {
            body = "<path d='M3 9h4l5-4v14l-5-4H3z' fill='" + colStr + "'/>";
            if (k === "mute") {
                body += "<path d='M16 9l5 6m0-6l-5 6' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round'/>";
            } else if (k === "volume-low") {
                body += "<path d='M15.5 8.5a5 5 0 0 1 0 7' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round'/>";
            } else {
                body += "<path d='M15.5 8.5a5 5 0 0 1 0 7M18.5 5.5a9.2 9.2 0 0 1 0 13' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round'/>";
            }
        } else if (k === "brightness") {
            body = "<circle cx='12' cy='12' r='4.5' fill='" + colStr + "'/>"
                 + "<path d='M12 2v2.5M12 19.5V22M2 12h2.5M19.5 12H22M4.9 4.9l1.8 1.8M17.3 17.3l1.8 1.8M19.1 4.9l-1.8 1.8M6.7 17.3l-1.8 1.8' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round'/>";
        } else if (k === "moon" || k === "nightlight") {
            body = "<path d='M20.5 14.5A8.5 8.5 0 0 1 9.5 3.5a8.5 8.5 0 1 0 11 11z' fill='" + colStr + "'/>";
            if (k === "nightlight") {
                body += "<circle cx='18' cy='6' r='1.7' fill='" + colStr + "'/>";
            }
        } else if (k === "power") {
            body = "<path d='M12 3v8M17.5 6.5a8 8 0 1 1-11 0' fill='none' stroke='" + colStr + "' stroke-width='2.2' stroke-linecap='round'/>";
        } else if (k === "widgets") {
            body = "<path d='M3 3h7v10H3zM14 3h7v5h-7zM3 17h7v4H3zM14 12h7v9h-7z' fill='none' stroke='" + colStr + "' stroke-width='1.8' stroke-linejoin='round'/>"
        } else if (k === "clipboard") {
            body = "<path d='M8 5H5v16h14V5h-3M9 3h6v4H9zM9 12h6M9 16h4' fill='none' stroke='" + colStr + "' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'/>"
        } else if (k === "vpn") {
            body = "<path d='M12 2 3 6v5q0 7 9 11 9-4 9-11V6zM8 12l3 3 5-6' fill='none' stroke='" + colStr + "' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'/>"
        } else if (k === "lock") {
            body = "<rect x='5' y='11' width='14' height='10' rx='2' fill='" + colStr + "'/>"
                 + "<path d='M8 11V7a4 4 0 0 1 8 0v4' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round'/>";
        } else if (k === "reboot") {
            body = "<path d='M20 12a8 8 0 1 1-2.4-5.7' fill='none' stroke='" + colStr + "' stroke-width='2.2' stroke-linecap='round'/>"
                 + "<path d='M20 3v5h-5' fill='none' stroke='" + colStr + "' stroke-width='2.2' stroke-linecap='round' stroke-linejoin='round'/>";
        } else if (k === "back") {
            body = "<path d='M15 5l-7 7 7 7' fill='none' stroke='" + colStr + "' stroke-width='2.3' stroke-linecap='round' stroke-linejoin='round'/>";
        } else if (k === "settings") {
            body = "<circle cx='12' cy='12' r='3.5' fill='none' stroke='" + colStr + "' stroke-width='2.1'/>"
                 + "<path d='M12 2.5v2.5M12 19v2.5M2.5 12H5M19 12h2.5M5.3 5.3l1.8 1.8M16.9 16.9l1.8 1.8M18.7 5.3l-1.8 1.8M7.1 16.9l-1.8 1.8' fill='none' stroke='" + colStr + "' stroke-width='2.2' stroke-linecap='round'/>";
        } else if (k === "close") {
            body = "<path d='M6 6l12 12M18 6L6 18' fill='none' stroke='" + colStr + "' stroke-width='2.3' stroke-linecap='round'/>";
        } else if (k === "music") {
            body = "<circle cx='7' cy='17.5' r='2.8' fill='" + colStr + "'/><circle cx='17' cy='15.5' r='2.8' fill='" + colStr + "'/>"
                 + "<path d='M9.5 17.5V6l10-2v11.5' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round' stroke-linejoin='round'/>";
        } else if (k === "calendar" || k === "tasks" || k === "controls" || k === "apps") {
            const paths = {
                calendar: "M4 5H20V21H4ZM8 3V7M16 3V7M4 10H20M8 14H10M14 14H16M8 17H10",
                tasks: "M3 4H21V20H3ZM6 13H9L11 8L14 16L16 12H18",
                controls: "M3 7H6M12 7H21M3 17H12M18 17H21M6 7a3 3 0 1 0 6 0a3 3 0 1 0 -6 0M12 17a3 3 0 1 0 6 0a3 3 0 1 0 -6 0",
                apps: "M4 4H10V10H4ZM14 4H20V10H14ZM4 14H10V20H4ZM14 14H20V20H14Z"
            };
            body = "<path d='" + paths[k] + "' fill='none' stroke='" + colStr + "' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'/>";
        } else if (k === "bell") {
            body = "<path d='M18 16H6l1.5-2.5V10a4.5 4.5 0 0 1 9 0v3.5z' fill='" + colStr + "'/>"
                 + "<path d='M10 18a2 2 0 0 0 4 0' fill='" + colStr + "'/>";
        } else if (k === "search") {
            body = "<circle cx='10.5' cy='10.5' r='6.5' fill='none' stroke='" + colStr + "' stroke-width='2.2'/>"
                 + "<path d='M15.5 15.5L21 21' fill='none' stroke='" + colStr + "' stroke-width='2.2' stroke-linecap='round'/>";
        } else if (k === "hotspot") {
            body = "<circle cx='12' cy='12.5' r='2.2' fill='" + colStr + "'/>"
                 + "<path d='M8.2 8.7a5.4 5.4 0 0 0 0 7.6M15.8 8.7a5.4 5.4 0 0 1 0 7.6M5.2 5.7a9.6 9.6 0 0 0 0 13.6M18.8 5.7a9.6 9.6 0 0 1 0 13.6' fill='none' stroke='" + colStr + "' stroke-width='2.0' stroke-linecap='round'/>";
        } else if (k === "airplane") {
            body = "<path d='M12 2l2 6.5 7 3.5v2l-7-1.8v5l2.5 2v1.5L12 19.5 7.5 20.7v-1.5l2.5-2v-5L3 14v-2l7-3.5z' fill='" + colStr + "'/>";
        } else if (k === "dnd") {
            body = "<circle cx='12' cy='12' r='9' fill='none' stroke='" + colStr + "' stroke-width='2.2'/>"
                 + "<rect x='7' y='10.6' width='10' height='2.8' rx='1' fill='" + colStr + "'/>";
        } else if (k === "edit") {
            body = "<path d='M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4L16.5 3.5z' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round' stroke-linejoin='round'/>";
        } else if (k === "battery" || k === "charging") {
            body = "<rect x='2.5' y='6.5' width='16.5' height='11' rx='2' fill='none' stroke='" + colStr + "' stroke-width='2.0'/>"
                 + "<rect x='19.5' y='9.5' width='2.2' height='5' rx='0.8' fill='" + colStr + "'/>";
            if (k === "charging") {
                body += "<path d='M12 7.8L8.8 12.4h3l-1 4.2 3.8-5.2h-3z' fill='" + colStr + "'/>";
            } else {
                body += "<rect x='4.8' y='8.8' width='11.8' height='6.4' rx='1' fill='" + colStr + "'/>";
            }
        } else if (k === "caffeine") {
            body = "<path d='M4.5 9.5h11v4.8a4.5 4.5 0 0 1-4.5 4.5H9a4.5 4.5 0 0 1-4.5-4.5V9.5z' fill='" + colStr + "'/>"
                 + "<path d='M15.5 10.5h1.8a2.2 2.2 0 0 1 0 4.4h-1.8M7.8 3.6c0 1.4 1.3 1.4 1.3 2.8M11.8 3.6c0 1.4 1.3 1.4 1.3 2.8' fill='none' stroke='" + colStr + "' stroke-width='1.9' stroke-linecap='round'/>";
        } else if (k === "power-saver") {
            body = "<path d='M19.2 4.2C11.2 4.2 5.2 9.6 5.2 17c0 1.1.3 2.1.8 2.9 4.4-4.4 8-6.4 11-7.4-2.5 2-5.1 4.2-7.2 7.2 6-0.2 10.2-5.5 9.4-15.5z' fill='" + colStr + "'/>";
        } else if (k === "power-balanced") {
            body = "<path d='M4.5 17.5a9 9 0 1 1 15 0' fill='none' stroke='" + colStr + "' stroke-width='2.1' stroke-linecap='round'/>"
                 + "<path d='M12 13.5l2.6-5.5' fill='none' stroke='" + colStr + "' stroke-width='2.2' stroke-linecap='round'/>"
                 + "<circle cx='12' cy='13.8' r='1.9' fill='" + colStr + "'/>";
        } else if (k === "power-perf") {
            body = "<path d='M13.2 2.2L5.8 13.2h5.4L9.8 21.8l8.6-11.2h-5.4z' fill='" + colStr + "'/>";
        } else if (k === "refresh") {
            body = "<path d='M20 10a8 8 0 1 0-.65 5M20 4v6h-6' fill='none' stroke='" + colStr + "' stroke-width='2.2' stroke-linecap='round' stroke-linejoin='round'/>"
        } else if (k === "rotate") {
            body = "<rect x='5' y='4.5' width='10.5' height='15' rx='2' fill='none' stroke='" + colStr + "' stroke-width='2.0'/>"
                 + "<path d='M18.8 8.5a5 5 0 0 1 0 7m0 0l-2-1.8m2 1.8l1.8-2' fill='none' stroke='" + colStr + "' stroke-width='1.9' stroke-linecap='round' stroke-linejoin='round'/>";
        }
        var svg = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'>" + body + "</svg>";
        return "image://dynais-icon/" + encodeURIComponent(svg);
    }

    // Hidden panels and OSDs have no image request until first shown.
    source: visible ? svgFor(sic.kind, String(sic.iconColor)) : ""
}
