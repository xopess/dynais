import QtQuick

Item {
    id: widget
    objectName: "toolsPanel"
    required property var hostWindow
    readonly property real u: hostWindow.s
    readonly property var info: Bridge.desktopTools
    readonly property var w: info.weather || {}
    readonly property var locations: w.locations || []
    readonly property int activeIndex: w.activeIndex || 0
    readonly property var daily: w.daily || []
    readonly property var hourly: w.hourly || []
    readonly property var cityList: w.results || []
    readonly property var pinnedList: info.pinned || []
    readonly property bool isPinned: pinnedList.indexOf("weather") >= 0
    readonly property bool hasLocation: !!w.point
    readonly property bool isDay: w.isDay !== false
    readonly property string kind: w.kind || "clear"
    readonly property bool trLang: String(Bridge.localeCode || "").toLowerCase().startsWith("tr")
    property bool settingsOpen: false
    property bool hourlyMode: false
    readonly property bool showSettings: !hasLocation || settingsOpen

    width: parent ? parent.width : hostWindow.panelWidth
    implicitHeight: contentCol.implicitHeight + 24 * u
    height: implicitHeight

    function conditionText(k, day) {
        if (trLang) {
            switch (k) {
            case "clear": return day ? "Güneşli" : "Açık Gece"
            case "partly": return "Parçalı Bulutlu"
            case "cloudy": return "Bulutlu"
            case "fog": return "Sisli"
            case "rain": return "Yağmurlu"
            case "snow": return "Karlı"
            case "storm": return "Fırtınalı"
            default: return "Açık"
            }
        }
        switch (k) {
        case "clear": return day ? "Sunny" : "Clear Night"
        case "partly": return "Partly Cloudy"
        case "cloudy": return "Cloudy"
        case "fog": return "Foggy"
        case "rain": return "Rainy"
        case "snow": return "Snowy"
        case "storm": return "Thunderstorm"
        default: return "Clear"
        }
    }

    function shortDay(dateStr, idx) {
        if (idx === 0) return trLang ? "Bugün" : "Today"
        if (!dateStr || dateStr.length < 10) return ""
        const parts = dateStr.split("-")
        const d = new Date(Number(parts[0]), Number(parts[1]) - 1, Number(parts[2]))
        if (isNaN(d.getTime())) return ""
        const name = Qt.locale(Bridge.localeCode).dayName(d.getDay(), Locale.ShortFormat)
        return name.charAt(0).toUpperCase() + name.slice(1).replace(/\.$/, "")
    }

    function shortCity(label) {
        const s = String(label || "")
        const comma = s.indexOf(",")
        return comma > 0 ? s.slice(0, comma) : s
    }

    function cycleLocation(delta) {
        if (locations.length < 2) return
        const next = (activeIndex + delta + locations.length) % locations.length
        Bridge.toolAction("select", String(next))
    }

    readonly property var weekBounds: {
        let lo = 999, hi = -999
        for (let i = 0; i < daily.length; ++i) {
            if (daily[i].min < lo) lo = daily[i].min
            if (daily[i].max > hi) hi = daily[i].max
        }
        if (lo > hi) { lo = 0; hi = 20 }
        return { lo: lo, span: Math.max(1, hi - lo) }
    }

    readonly property var hourBounds: {
        let lo = 999, hi = -999
        for (let i = 0; i < hourly.length; ++i) {
            if (hourly[i].temp < lo) lo = hourly[i].temp
            if (hourly[i].temp > hi) hi = hourly[i].temp
        }
        if (lo > hi) { lo = 0; hi = 20 }
        return { lo: lo, span: Math.max(1, hi - lo) }
    }

    readonly property color glass: "#b0071930"
    readonly property color hovered: "#cf193855"

    WeatherBackground {
        anchors.fill: parent
        radius: widget.hostWindow.islandPill.radius
        kind: widget.kind
        isDay: widget.isDay
        rtl: Bridge.rtl
        reduceMotion: Bridge.reduceMotion
        exposed: widget.visible && widget.hostWindow.effectsVisible && Live.exposed
    }

    // Mouse-wheel switches between saved city cards when not in settings
    WheelHandler {
        enabled: !widget.showSettings && widget.locations.length > 1
        onWheel: function(event) {
            const d = event.angleDelta.y !== 0 ? event.angleDelta.y : event.angleDelta.x
            if (d !== 0) {
                widget.cycleLocation(d < 0 ? 1 : -1)
                event.accepted = true
            }
        }
    }

    // Foreground content
    Column {
        id: contentCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: 12 * widget.u
        spacing: 8 * widget.u

        // Top Bar: Back + City Title + Refresh + Settings Gear
        Rectangle {
            width: parent.width
            height: 32 * widget.u
            radius: hostWindow.look.corner(13) * widget.u
            color: widget.glass

            Row {
                anchors.leftMargin: 4 * widget.u
                anchors.left: parent.left
                anchors.right: topBtns.left
                anchors.rightMargin: 6 * widget.u
                anchors.verticalCenter: parent.verticalCenter
                spacing: 6 * widget.u

                Rectangle {
                    width: 24 * widget.u
                    height: 24 * widget.u
                    radius: hostWindow.look.corner(12) * widget.u
                    color: backMa.containsMouse ? Qt.rgba(1, 1, 1, 0.26) : Qt.rgba(0, 0, 0, 0.24)
                    Text {
                        anchors.centerIn: parent
                        text: Bridge.rtl ? "›" : "‹"
                        color: "#ffffff"
                        font.pixelSize: 13 * widget.u
                        font.bold: true
                    }
                    PointerReveal { shell: widget.hostWindow }
                    MouseArea {
                        id: backMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            if (widget.settingsOpen && widget.hasLocation) widget.settingsOpen = false
                            else Bridge.openSubMenu("tools")
                        }
                    }
                }

                Item {
                    width: parent.width - 30 * widget.u
                    height: 24 * widget.u
                    anchors.verticalCenter: parent.verticalCenter
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width
                        textFormat: Text.PlainText
                        text: widget.showSettings
                            ? (Bridge.tr.weather + "  ·  " + (Bridge.tr.settings || "Ayarlar"))
                            : (widget.hasLocation
                                ? (widget.w.city || widget.w.point) + "  ·  " + (widget.w.provider === "metno" ? "Yr.no" : widget.w.provider === "wttr" ? "wttr.in" : "Open-Meteo")
                                : Bridge.tr.weather)
                        color: "#ffffff"
                        font.pixelSize: 11.5 * widget.u
                        font.bold: true
                        elide: Text.ElideRight
                    }
                }
            }

            Row {
                id: topBtns
                anchors.rightMargin: 4 * widget.u
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                spacing: 5 * widget.u

                // Refresh button
                Rectangle {
                    visible: widget.hasLocation && !widget.showSettings
                    width: 24 * widget.u
                    height: 24 * widget.u
                    radius: hostWindow.look.corner(12) * widget.u
                    color: refMa.containsMouse ? Qt.rgba(1, 1, 1, 0.24) : Qt.rgba(0, 0, 0, 0.24)
                    SysIcon {
                        hostWindow: widget.hostWindow
                        anchors.centerIn: parent
                        width: 12 * widget.u
                        height: width
                        kind: "refresh"
                        iconColor: "#ffffff"
                    }
                    PointerReveal { shell: widget.hostWindow }
                    MouseArea {
                        id: refMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Bridge.toolAction("refresh", "")
                    }
                }

                // Weather Settings Gear
                Rectangle {
                    objectName: "weatherSettingsBtn"
                    visible: widget.hasLocation
                    width: 24 * widget.u
                    height: 24 * widget.u
                    radius: hostWindow.look.corner(12) * widget.u
                    color: widget.settingsOpen ? "#ffffff" : (gearMa.containsMouse ? Qt.rgba(1, 1, 1, 0.24) : Qt.rgba(0, 0, 0, 0.24))
                    SysIcon {
                        hostWindow: widget.hostWindow
                        anchors.centerIn: parent
                        width: 13 * widget.u
                        height: width
                        kind: "settings"
                        iconColor: widget.settingsOpen ? "#12385b" : "#ffffff"
                    }
                    PointerReveal { shell: widget.hostWindow }
                    MouseArea {
                        id: gearMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: widget.settingsOpen = !widget.settingsOpen
                    }
                }
            }
        }

        // ==================== MAIN WEATHER VIEW ====================
        Column {
            visible: widget.hasLocation && !widget.showSettings
            width: parent.width
            spacing: 8 * widget.u

            // Multi-location City Cards Strip (like Control Center media player cards!)
            Item {
                visible: widget.locations.length > 1
                width: parent.width
                height: 46 * widget.u

                Row {
                    anchors.fill: parent
                    spacing: 5 * widget.u

                    Repeater {
                        model: widget.locations
                        Rectangle {
                            id: locCard
                            required property var modelData
                            required property int index
                            readonly property bool active: index === widget.activeIndex
                            width: (parent.width - Math.max(0, widget.locations.length - 1) * 5 * widget.u) / Math.max(1, widget.locations.length)
                            height: parent.height
                            radius: hostWindow.look.corner(11) * widget.u
                            color: active ? "#d6183b66" : (locCardMa.containsMouse ? widget.hovered : widget.glass)
                            border.width: active ? 1.4 * widget.u : widget.u
                            border.color: active ? "#a8ffffff" : "#2effffff"

                            Column {
                                anchors.centerIn: parent
                                width: parent.width - 8 * widget.u
                                spacing: 2 * widget.u
                                Text {
                                    width: parent.width
                                    horizontalAlignment: Text.AlignHCenter
                                    textFormat: Text.PlainText
                                    text: widget.shortCity(locCard.modelData.city || locCard.modelData.point)
                                    color: "#ffffff"
                                    font.pixelSize: 9.2 * widget.u
                                    font.bold: locCard.active
                                    elide: Text.ElideRight
                                }
                                Text {
                                    width: parent.width
                                    horizontalAlignment: Text.AlignHCenter
                                    textFormat: Text.PlainText
                                    text: (locCard.modelData.glyph || "☀") + " " + (locCard.modelData.temp != null ? locCard.modelData.temp + "°" : (locCard.modelData.busy ? "…" : "—"))
                                    color: locCard.active ? "#ffffff" : "#dbeafe"
                                    font.pixelSize: 10.5 * widget.u
                                    font.bold: true
                                    elide: Text.ElideRight
                                }
                            }
                            PointerReveal { shell: widget.hostWindow }
                            MouseArea {
                                id: locCardMa
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: Bridge.toolAction("select", String(locCard.index))
                            }
                        }
                    }
                }
            }

            // Hero Current Weather Card (keeps trailing light source unobstructed)
            Item {
                width: parent.width
                height: 82 * widget.u
                Rectangle {
                    anchors.left: parent.left
                    width: parent.width * 0.68
                    height: parent.height
                    radius: hostWindow.look.corner(16) * widget.u
                    color: widget.glass
                    border.width: widget.u
                    border.color: "#38ffffff"
                    Row {
                        anchors.fill: parent
                        anchors.margins: 11 * widget.u
                        spacing: 10 * widget.u
                        Text {
                            id: currentTemp
                            anchors.verticalCenter: parent.verticalCenter
                            textFormat: Text.PlainText
                            text: widget.w.temp != null ? Number(widget.w.temp).toLocaleString(Qt.locale(Bridge.localeCode), "f", 0) + "°" : (widget.w.busy ? "…" : "—")
                            color: "white"
                            font.pixelSize: 39 * widget.u
                            font.weight: Font.DemiBold
                        }
                        Column {
                            width: parent.width - currentTemp.width - parent.spacing
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 3 * widget.u
                            Text {
                                width: parent.width
                                text: widget.conditionText(widget.kind, widget.isDay)
                                color: "white"
                                font.pixelSize: 13 * widget.u
                                font.bold: true
                                elide: Text.ElideRight
                            }
                            Text {
                                width: parent.width
                                color: "#eef7ff"
                                font.pixelSize: 10 * widget.u
                                visible: text.length > 0
                                fontSizeMode: Text.HorizontalFit
                                minimumPixelSize: 8 * widget.u
                                elide: Text.ElideRight
                                text: {
                                    const parts = []
                                    if (widget.w.apparent != null)
                                        parts.push((widget.trLang ? "Hissedilen " : "Feels ") + widget.w.apparent + "°")
                                    if (widget.daily.length)
                                        parts.push("↑" + widget.daily[0].max + "°  ↓" + widget.daily[0].min + "°")
                                    return parts.join("  ·  ")
                                }
                            }
                            Text {
                                width: parent.width
                                visible: text.length > 0
                                font.pixelSize: 10 * widget.u
                                font.weight: Font.DemiBold
                                color: "white"
                                fontSizeMode: Text.HorizontalFit
                                minimumPixelSize: 8 * widget.u
                                elide: Text.ElideRight
                                text: [widget.w.humidity != null ? "💧 " + widget.hostWindow.percent(widget.w.humidity) : "",
                                       widget.w.wind != null ? "💨 " + widget.w.wind + (widget.trLang ? " km/sa" : " km/h") : ""]
                                    .filter(Boolean).join("    ")
                            }
                        }
                    }
                }
            }

            // 5-Day / Hourly Forecast Card with Text-Free Icon-Only Toggle Button
            Rectangle {
                visible: widget.daily.length > 0 || widget.hourly.length > 0
                width: parent.width
                height: 102 * widget.u
                radius: hostWindow.look.corner(13) * widget.u
                color: widget.glass
                border.width: widget.u
                border.color: Qt.rgba(1, 1, 1, 0.16)

                // Daily 5-Day Forecast Columns
                Row {
                    visible: !widget.hourlyMode || widget.hourly.length === 0
                    anchors.left: parent.left
                    anchors.right: modeToggleBtn.left
                    anchors.top: parent.top
                    anchors.bottom: parent.bottom
                    anchors.leftMargin: 7 * widget.u
                    anchors.rightMargin: 5 * widget.u
                    anchors.topMargin: 7 * widget.u
                    anchors.bottomMargin: 7 * widget.u
                    spacing: 3 * widget.u

                    Repeater {
                        model: widget.daily
                        Item {
                            required property var modelData
                            required property int index
                            width: (parent.width - Math.max(0, widget.daily.length - 1) * 3 * widget.u) / Math.max(1, widget.daily.length)
                            height: parent.height

                            Rectangle {
                                anchors.fill: parent
                                radius: hostWindow.look.corner(9) * widget.u
                                color: index === 0 ? "#1affffff" : "transparent"
                            }

                            Column {
                                anchors.centerIn: parent
                                width: parent.width - 4 * widget.u
                                spacing: 3 * widget.u

                                Text {
                                    width: parent.width
                                    horizontalAlignment: Text.AlignHCenter
                                    textFormat: Text.PlainText
                                    text: widget.shortDay(modelData.date, index)
                                    color: "#ffffff"
                                    font.pixelSize: 9.0 * widget.u
                                    font.bold: index === 0
                                    elide: Text.ElideRight
                                }
                                Text {
                                    width: parent.width
                                    horizontalAlignment: Text.AlignHCenter
                                    textFormat: Text.PlainText
                                    text: modelData.glyph || "☀"
                                    color: "#ffffff"
                                    font.pixelSize: 15.5 * widget.u
                                }
                                Text {
                                    width: parent.width
                                    horizontalAlignment: Text.AlignHCenter
                                    textFormat: Text.PlainText
                                    text: modelData.max + "°"
                                    color: "#ffffff"
                                    font.pixelSize: 10.2 * widget.u
                                    font.bold: true
                                }
                                Rectangle {
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    width: parent.width * 0.72
                                    height: 3.5 * widget.u
                                    radius: height / 2
                                    color: Qt.rgba(1, 1, 1, 0.18)
                                    clip: true
                                    Rectangle {
                                        readonly property real startFrac: Math.max(0, Math.min(1, (modelData.min - widget.weekBounds.lo) / widget.weekBounds.span))
                                        readonly property real endFrac: Math.max(startFrac + 0.15, Math.min(1, (modelData.max - widget.weekBounds.lo) / widget.weekBounds.span))
                                        x: parent.width * startFrac
                                        width: Math.max(4 * widget.u, parent.width * (endFrac - startFrac))
                                        height: parent.height
                                        radius: height / 2
                                        gradient: Gradient {
                                            orientation: Gradient.Horizontal
                                            GradientStop { position: 0.0; color: "#7dd3fc" }
                                            GradientStop { position: 1.0; color: "#fbbf24" }
                                        }
                                    }
                                }
                                Text {
                                    width: parent.width
                                    horizontalAlignment: Text.AlignHCenter
                                    textFormat: Text.PlainText
                                    text: modelData.min + "°"
                                    color: "#eef7ff"
                                    font.pixelSize: 9.0 * widget.u
                                }
                            }
                        }
                    }
                }

                // Hourly Forecast Columns
                Row {
                    visible: widget.hourlyMode && widget.hourly.length > 0
                    anchors.left: parent.left
                    anchors.right: modeToggleBtn.left
                    anchors.top: parent.top
                    anchors.bottom: parent.bottom
                    anchors.leftMargin: 7 * widget.u
                    anchors.rightMargin: 5 * widget.u
                    anchors.topMargin: 7 * widget.u
                    anchors.bottomMargin: 7 * widget.u
                    spacing: 3 * widget.u

                    Repeater {
                        model: widget.hourly
                        Item {
                            required property var modelData
                            required property int index
                            width: (parent.width - Math.max(0, widget.hourly.length - 1) * 3 * widget.u) / Math.max(1, widget.hourly.length)
                            height: parent.height

                            Rectangle {
                                anchors.fill: parent
                                radius: hostWindow.look.corner(9) * widget.u
                                color: index === 0 ? "#1affffff" : "transparent"
                            }

                            Column {
                                anchors.centerIn: parent
                                width: parent.width - 4 * widget.u
                                spacing: 4 * widget.u

                                Text {
                                    width: parent.width
                                    horizontalAlignment: Text.AlignHCenter
                                    textFormat: Text.PlainText
                                    text: modelData.hour || ""
                                    color: "#ffffff"
                                    font.pixelSize: 8.8 * widget.u
                                    font.bold: index === 0
                                    elide: Text.ElideRight
                                }
                                Text {
                                    width: parent.width
                                    horizontalAlignment: Text.AlignHCenter
                                    textFormat: Text.PlainText
                                    text: modelData.glyph || "☀"
                                    color: "#ffffff"
                                    font.pixelSize: 16 * widget.u
                                }
                                Text {
                                    width: parent.width
                                    horizontalAlignment: Text.AlignHCenter
                                    textFormat: Text.PlainText
                                    text: modelData.temp + "°"
                                    color: "#ffffff"
                                    font.pixelSize: 10.5 * widget.u
                                    font.bold: true
                                }
                                Rectangle {
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    width: parent.width * 0.65
                                    height: 3.5 * widget.u
                                    radius: height / 2
                                    color: Qt.rgba(1, 1, 1, 0.18)
                                    clip: true
                                    Rectangle {
                                        readonly property real frac: Math.max(0.12, Math.min(1.0, (modelData.temp - widget.hourBounds.lo) / widget.hourBounds.span))
                                        width: parent.width * frac
                                        height: parent.height
                                        radius: height / 2
                                        color: modelData.isDay ? "#fbbf24" : "#7dd3fc"
                                    }
                                }
                            }
                        }
                    }
                }

                // Text-free Icon-Only Hourly <-> Daily Toggle Button inside Forecast Card
                Rectangle {
                    id: modeToggleBtn
                    objectName: "forecastModeToggle"
                    anchors.right: parent.right
                    anchors.rightMargin: 6 * widget.u
                    anchors.verticalCenter: parent.verticalCenter
                    width: 24 * widget.u
                    height: 36 * widget.u
                    radius: hostWindow.look.corner(10) * widget.u
                    visible: widget.hourly.length > 0 && widget.daily.length > 0
                    color: modeToggleMa.containsMouse ? Qt.rgba(1, 1, 1, 0.28) : Qt.rgba(1, 1, 1, 0.12)
                    border.width: 1
                    border.color: Qt.rgba(1, 1, 1, 0.22)
                    SysIcon {
                        hostWindow: widget.hostWindow
                        anchors.centerIn: parent
                        width: 13 * widget.u
                        height: width
                        kind: widget.hourlyMode ? "calendar" : "clock"
                        iconColor: "#ffffff"
                    }
                    PointerReveal { shell: widget.hostWindow }
                    MouseArea {
                        id: modeToggleMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: widget.hourlyMode = !widget.hourlyMode
                    }
                }
            }
        }

        // ==================== WEATHER SETTINGS MENU (GEAR) ====================
        Column {
            visible: widget.showSettings
            width: parent.width
            spacing: 7 * widget.u

            Timer {
                id: liveSearchTimer
                interval: 180
                repeat: false
                onTriggered: {
                    const q = location.text.trim()
                    if (q.length >= 2 && !location.isCoords) {
                        Bridge.toolAction("search", q)
                    } else if (q.length < 2) {
                        Bridge.toolAction("search", "")
                    }
                }
            }

            // Add City Live Search Bar
            Row {
                width: parent.width
                spacing: 6 * widget.u
                ToolSearch {
                    id: location
                    objectName: "coordinates"
                    hostWindow: widget.hostWindow
                    width: parent.width - searchBtn.width - 6 * widget.u
                    hint: Bridge.tr.desk_search + " (İstanbul, Ankara…)"
                    color: widget.glass
                    hintColor: "#edf5ff"
                    input.color: "#ffffff"
                    readonly property var pair: text.split(",")
                    readonly property bool isCoords: /^\s*[+-]?\d+(\.\d+)?\s*,\s*[+-]?\d+(\.\d+)?\s*$/.test(text)
                        && Math.abs(Number(pair[0])) <= 90 && Math.abs(Number(pair[1])) <= 180
                    readonly property bool valid: isCoords || text.trim().length >= 2
                    onEdited: function(value) {
                        const q = value.trim()
                        if (q.length < 2 || isCoords) {
                            liveSearchTimer.stop()
                            Bridge.toolAction("search", "")
                        } else {
                            liveSearchTimer.restart()
                        }
                    }
                    function runAction() {
                        if (!valid) return
                        liveSearchTimer.stop()
                        if (isCoords) {
                            Bridge.toolAction("enable", text)
                            location.text = ""
                            widget.settingsOpen = false
                        } else if (widget.cityList.length > 0) {
                            const first = widget.cityList[0]
                            Bridge.toolAction("enable", first.point + "|" + first.label)
                            Bridge.toolAction("search", "")
                            location.text = ""
                            widget.settingsOpen = false
                        } else {
                            Bridge.toolAction("search", text.trim())
                        }
                    }
                    onSubmitted: runAction()
                }
                LiveButton {
                    id: searchBtn
                    objectName: "weatherEnable"
                    hostWindow: widget.hostWindow
                    width: 64 * widget.u
                    height: location.height
                    label: widget.w.searching ? "…" : (widget.hasLocation ? "+" : Bridge.tr.desk_search)
                    enabled: location.valid && !widget.w.busy
                    highlighted: enabled
                    opacity: 1
                    ink: enabled ? "#12385b" : "#e1eaf7"
                    color: enabled ? "#ffffff" : widget.glass
                    onClicked: location.runAction()
                }
            }

            // Live city autocomplete suggestions
            ListView {
                visible: count > 0
                width: parent.width
                model: widget.cityList
                height: Math.min(count, 4) * 31 * widget.u
                spacing: 4 * widget.u
                clip: true
                delegate: Rectangle {
                    required property var modelData
                    width: parent ? parent.width : widget.width
                    height: 27 * widget.u
                    radius: hostWindow.look.corner(8) * widget.u
                    color: cityMa.containsMouse ? widget.hovered : widget.glass
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.margins: 10 * widget.u
                        textFormat: Text.PlainText
                        text: modelData.label
                        color: "#ffffff"
                        font.pixelSize: 10.5 * widget.u
                        font.bold: true
                        elide: Text.ElideRight
                    }
                    PointerReveal { shell: widget.hostWindow }
                    MouseArea {
                        id: cityMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            liveSearchTimer.stop()
                            Bridge.toolAction("enable", modelData.point + "|" + modelData.label)
                            Bridge.toolAction("search", "")
                            location.text = ""
                            widget.settingsOpen = false
                        }
                    }
                }
            }

            // Saved Locations Manager
            Column {
                visible: widget.locations.length > 0 && widget.cityList.length === 0
                width: parent.width
                spacing: 4 * widget.u
                Repeater {
                    model: widget.locations
                    Rectangle {
                        id: savedRow
                        required property var modelData
                        required property int index
                        readonly property bool active: index === widget.activeIndex
                        width: parent.width
                        height: 28 * widget.u
                        radius: hostWindow.look.corner(9) * widget.u
                        color: active ? "#d6183b66" : widget.glass
                        border.width: active ? widget.u : 0
                        border.color: "#80ffffff"
                        Text {
                            anchors.left: parent.left
                            anchors.right: delBtn.left
                            anchors.leftMargin: 10 * widget.u
                            anchors.rightMargin: 6 * widget.u
                            anchors.verticalCenter: parent.verticalCenter
                            textFormat: Text.PlainText
                            text: (savedRow.modelData.glyph || "☀") + "  " + (savedRow.modelData.city || savedRow.modelData.point)
                                + (savedRow.modelData.temp != null ? "  ·  " + savedRow.modelData.temp + "°" : "")
                            color: "#ffffff"
                            font.pixelSize: 10.2 * widget.u
                            font.bold: savedRow.active
                            elide: Text.ElideRight
                        }
                        MouseArea {
                            anchors.left: parent.left
                            anchors.top: parent.top
                            anchors.bottom: parent.bottom
                            anchors.right: delBtn.left
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                Bridge.toolAction("select", String(savedRow.index))
                                widget.settingsOpen = false
                            }
                        }
                        Rectangle {
                            id: delBtn
                            anchors.right: parent.right
                            anchors.rightMargin: 4 * widget.u
                            anchors.verticalCenter: parent.verticalCenter
                            width: 20 * widget.u
                            height: 20 * widget.u
                            radius: hostWindow.look.corner(10) * widget.u
                            color: delMa.containsMouse ? "#ef4444" : Qt.rgba(1, 1, 1, 0.12)
                            Text {
                                anchors.centerIn: parent
                                text: "✕"
                                color: "#ffffff"
                                font.pixelSize: 9 * widget.u
                                font.bold: true
                            }
                            MouseArea {
                                id: delMa
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: Bridge.toolAction("remove", String(savedRow.index))
                            }
                        }
                    }
                }
            }

            // Weather Service Provider Picker
            Row {
                visible: widget.cityList.length === 0
                width: parent.width
                spacing: 5 * widget.u
                Repeater {
                    model: [
                        { id: "open-meteo", label: "Open-Meteo" },
                        { id: "metno", label: "Yr.no" },
                        { id: "wttr", label: "wttr.in" }
                    ]
                    Rectangle {
                        id: provPill
                        required property var modelData
                        readonly property bool sel: (widget.w.provider || "open-meteo") === modelData.id
                        width: (parent.width - 10 * widget.u) / 3
                        height: 26 * widget.u
                        radius: hostWindow.look.corner(9) * widget.u
                        color: sel ? "#ffffff" : (provMa.containsMouse ? widget.hovered : widget.glass)
                        objectName: "provider_" + modelData.id
                        Text {
                            anchors.centerIn: parent
                            textFormat: Text.PlainText
                            text: provPill.modelData.label
                            color: provPill.sel ? "#125ec2" : "#ffffff"
                            font.pixelSize: 9.5 * widget.u
                            font.bold: true
                        }
                        PointerReveal { shell: widget.hostWindow }
                        MouseArea {
                            id: provMa
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Bridge.toolAction("provider", provPill.modelData.id)
                        }
                    }
                }
            }

            // Show in Dynamic Island toggle
            Rectangle {
                visible: widget.cityList.length === 0
                width: parent.width
                height: Math.max(32 * widget.u, weatherCaption.implicitHeight + 12 * widget.u)
                radius: widget.hostWindow.look.corner(11) * widget.u
                color: widget.glass
                Text {
                    id: weatherCaption
                    anchors.left: parent.left
                    anchors.right: weatherSwitch.left
                    anchors.margins: 11 * widget.u
                    anchors.verticalCenter: parent.verticalCenter
                    text: Bridge.tr.weather_in_island
                    color: "white"
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 10.8 * widget.u
                    font.weight: Font.Medium
                }
                MiniSwitch {
                    id: weatherSwitch
                    objectName: "weatherInIsland"
                    hostWindow: widget.hostWindow
                    anchors.right: parent.right
                    anchors.rightMargin: 10 * widget.u
                    anchors.verticalCenter: parent.verticalCenter
                    Accessible.name: weatherCaption.text
                    checked: widget.w.showInIsland !== false
                    color: checked ? "#b1ddff" : "#4d647d"
                    onToggled: Bridge.toolAction("showInIsland", "")
                }
            }

            // Pin Weather to Control Center bottom bar toggle
            Rectangle {
                visible: widget.cityList.length === 0
                width: parent.width
                height: 32 * widget.u
                radius: widget.hostWindow.look.corner(11) * widget.u
                color: widget.glass
                Text {
                    anchors.left: parent.left
                    anchors.right: pinSwitch.left
                    anchors.margins: 11 * widget.u
                    anchors.verticalCenter: parent.verticalCenter
                    text: widget.trLang ? "Alt menü çubuğuna sabitle" : "Pin to bottom bar"
                    color: "white"
                    textFormat: Text.PlainText
                    font.pixelSize: 10.8 * widget.u
                    font.weight: Font.Medium
                    elide: Text.ElideRight
                }
                MiniSwitch {
                    id: pinSwitch
                    objectName: "pinWeather"
                    hostWindow: widget.hostWindow
                    anchors.right: parent.right
                    anchors.rightMargin: 10 * widget.u
                    anchors.verticalCenter: parent.verticalCenter
                    checked: widget.isPinned
                    color: checked ? "#b1ddff" : "#4d647d"
                    onToggled: Bridge.toolAction("pin", "weather")
                }
            }
        }

        Text {
            visible: !!widget.w.failed || !!widget.w.searchFailed || !!widget.info.weatherFailed
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            textFormat: Text.PlainText
            text: Bridge.tr.live_error
            color: "#fecaca"
            font.pixelSize: 10 * widget.u
        }

        // Control Center Bottom Nav Bar when Weather is pinned
        CcPinnedNav {
            visible: widget.isPinned
            width: parent.width
            hostWindow: widget.hostWindow
            overMedia: true
        }
    }
}
