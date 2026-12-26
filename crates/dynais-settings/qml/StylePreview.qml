import QtQuick

// Render the same tile surfaces and tracks at their logical size, then
// scale the whole scene once so small icons and separators stay aligned.
Item {
    id: example
    required property bool hasWidgets
    required property string styleKey
    required property var colors
    required property var profile
    readonly property IslandLook look: IslandLook {
        key: example.styleKey
        bgColor: example.colors[0]
        accentColor: example.colors[1]
        light: Settings.cfg.auto_theme ? Settings.systemLight : luminance(bgColor) > .42
        bgOpacity: example.profile.opacity ?? 1
        glass: !!Settings.cfg.liquid_glass
    }
    readonly property color ink: colors[2]
    readonly property color accent: colors[1]
    readonly property bool fullGauge: look.classic && Settings.cfg.osd_style === "fill"
    readonly property real s: 1
    readonly property bool rtl: Settings.cfg.rtl
    readonly property var labels: Settings.tr
    readonly property bool showBattery: !!Settings.cfg.hardware?.has_battery && Settings.cfg.show_battery
    readonly property bool stats: showBattery || Settings.cfg.show_cpu || Settings.cfg.show_ram
    readonly property var groups: look.sections(profile.sections.map(id => ({id:id,visible:true})), false)
    function icon(id) {
        return ({powerprofile:"power-balanced",timer:"clock",kdeconnect:"bt-phone"})[id] || id
    }
    function title(id) {
        return labels[({powerprofile:"power_balanced",timer:"live_timer",kdeconnect:"desk_kdeconnect",
            vpn:"desk_vpn",clipboard:"desk_clip",airplane:"airplane"})[id] || id] || ""
    }
    Column {
        id: preview
        anchors.centerIn: parent
        width: Math.max(example.look.panelWidth, Settings.cfg.search_width + 24) * example.s
        spacing: 10 * example.s
        scale: Math.min(example.width / width, example.height / Math.max(1, implicitHeight))
        Rectangle {
            width: Settings.cfg.idle_width * example.s
            height: Settings.cfg.idle_height * example.s
            anchors.horizontalCenter: parent.horizontalCenter
            color: example.look.surface
            radius: Math.min(height / 2, example.look.pillRadius * example.s)
            Text {
                textFormat: Text.PlainText
                anchors.centerIn: parent
                text: Qt.locale(Settings.cfg.language).toString(new Date(2000,0,1,10,8), Settings.cfg.clock_24h ? "hh:mm" : "h:mm AP")
                font.pixelSize: Settings.cfg.font_size * example.s
                font.bold: !example.look.win10
                color: example.ink
            }
        }
        Rectangle {
            objectName: "preview-" + example.styleKey
            width: preview.width
            height: body.implicitHeight + 24*example.s
            radius: example.look.panelRadius*example.s
            border.width: example.s
            border.color: example.look.hairline
            color: example.look.surface
            Column {
                id: body
                anchors.centerIn: parent
                width: parent.width - 24*example.s
                spacing: 8*example.s
                Row {
                    width: parent.width
                    spacing: 6*example.s
                    Rectangle {
                        width: parent.width - (2 + headerActions.count * 30)*example.s
                        height: 28*example.s
                        radius: example.look.corner(10)*example.s
                        color: Qt.rgba(1,1,1,0.08)
                        Row {
                            anchors.left: parent.left
                            anchors.leftMargin: 9*example.s
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 8*example.s
                            SysIcon { hostWindow: example; kind: "search"; iconColor: example.accent }
                            Text {
                                textFormat: Text.PlainText
                                font.pixelSize: 11*example.s
                                width: Math.max(1, parent.parent.width - 40*example.s)
                                text: example.labels.search_placeholder || ""
                                elide: Text.ElideRight
                                color: example.ink
                            }
                        }
                    }
                    Repeater {
                        id: headerActions
                        model: (Settings.cfg.hardware?.has_backlight ? [] : ["bt-computer"])
                            .concat(example.look.win11 ? ["widgets","power"] : ["widgets","power","edit","settings"])
                        Item {
                            width: 24*example.s; height: 28*example.s
                            SysIcon { hostWindow: example; anchors.centerIn: parent; kind: modelData; iconColor: example.ink }
                        }
                    }
                }
                Column {
                    width: parent.width
                    spacing: example.look.sectionGap * example.s
                    Repeater {
                        model: example.groups
                        Loader {
                            id: section
                            required property var modelData
                            width: parent.width
                            active: modelData.id !== "media" && (modelData.id !== "tiles" || example.profile.tiles.length > 0)
                            visible: active
                            sourceComponent: modelData.sliders ? levels : tiles
                            Component {
                                id: tiles
                                QuickGrid {
                                    look: example.look
                                    unit: example.s
                                    tiles: example.profile.tiles
                                    density: example.profile.size
                                    cell: Loader {
                                        id: miniature
                                        readonly property var slot: parent
                                        readonly property bool enabledTile: slot.slotIndex === 0 || slot.slotIndex === 3
                                        readonly property string kind: slot.entry || ""
                                        sourceComponent: example.look.classic ? signature : styled
                                        Component {
                                            id: signature
                                            Rectangle {
                                                implicitHeight: example.look.cellHeight(example.profile.size, false, example.profile.labels)*example.s
                                                color: miniature.enabledTile ? example.accent : example.look.card
                                                radius: 11*example.s
                                                Column {
                                                    anchors.centerIn: parent
                                                    spacing: 2*example.s
                                                    SysIcon {
                                                        anchors.horizontalCenter: parent.horizontalCenter
                                                        hostWindow: example
                                                        kind: example.icon(miniature.kind)
                                                        iconColor: miniature.enabledTile ? example.look.inkOn(example.accent) : example.ink
                                                    }
                                                    Text {
                                                        textFormat: Text.PlainText
                                                        visible: example.profile.labels
                                                        width: miniature.width - 6*example.s
                                                        font.pixelSize: 9*example.s
                                                        horizontalAlignment: Text.AlignHCenter
                                                        elide: Text.ElideRight
                                                        color: miniature.enabledTile ? example.look.inkOn(example.accent) : example.ink
                                                        text: example.title(miniature.kind)
                                                    }
                                                }
                                            }
                                        }
                                        Component {
                                            id: styled
                                            QuickTileFace {
                                                look: example.look
                                                unit: example.s
                                                density: example.profile.size
                                                icon: example.icon(miniature.kind)
                                                title: example.title(miniature.kind)
                                                detail: (checked ? example.labels.on : example.labels.off) || ""
                                                hero: miniature.slot.hero
                                                columns: miniature.slot.cols
                                                checked: miniature.enabledTile
                                                ink: example.ink
                                                accent: example.look.activeColor(example.accent, miniature.kind, "power-saver")
                                                labels: example.profile.labels
                                                split: example.look.win11
                                                rtl: example.rtl
                                            }
                                        }
                                    }
                                }
                            }
                            Component {
                                id: levels
                                Rectangle {
                                    readonly property real pad: example.look.one ? 12*example.s : 0
                                    color: example.look.one ? example.look.card : "transparent"
                                    radius: example.look.cardRadius * example.s
                                    height: lines.implicitHeight + 2*pad
                                    Column {
                                        id: lines
                                        anchors.centerIn: parent
                                        width: parent.width - 2*parent.pad
                                        spacing: 10*example.s
                                        Repeater {
                                            model: section.modelData.items
                                            Item {
                                                required property var modelData
                                                readonly property bool volume: modelData.id === "volume"
                                                readonly property real pct: volume ? 0.72 : 0.42
                                                width: lines.width
                                                height: example.look.sliderHeight * example.s
                                                ControlTrack {
                                                    anchors.centerIn: parent
                                                    width: parent.width - (look.hyper || look.classic ? 0 : 68*unit)
                                                    visible: !look.classic
                                                    unit: example.s
                                                    look: example.look
                                                    fraction: parent.pct
                                                    accent: example.accent
                                                }
                                                Rectangle {
                                                    visible: example.look.classic
                                                    anchors.fill: parent
                                                    radius: 10*example.s
                                                    color: Qt.rgba(1,1,1,0.07)
                                                    FillGaugeCanvas {
                                                        visible: example.fullGauge
                                                        hostWindow: example
                                                        anchors.fill: parent
                                                        frac: parent.parent.pct
                                                        fillColor: parent.parent.volume ? example.accent : (example.look.light ? "#885400" : "#fbbf24")
                                                        cornerRadius: parent.radius
                                                    }
                                                    Rectangle {
                                                        visible: !example.fullGauge
                                                        anchors.verticalCenter: parent.verticalCenter
                                                        anchors.left: parent.left
                                                        anchors.leftMargin: example.look.classicTrackStart*example.s
                                                        anchors.right: parent.right
                                                        anchors.rightMargin: example.look.classicTrackEnd*example.s
                                                        height: 5*example.s
                                                        color: Qt.rgba(1,1,1,0.15)
                                                        radius: height/2
                                                        Rectangle {
                                                            anchors.left: parent.left
                                                            height: parent.height
                                                            width: parent.width*parent.parent.parent.pct
                                                            color: parent.parent.parent.volume ? example.accent : (example.look.light ? "#885400" : "#fbbf24")
                                                            radius: parent.radius
                                                        }
                                                    }
                                                }
                                                SysIcon {
                                                    hostWindow: example
                                                    anchors.left: parent.left
                                                    width: (example.look.classic ? 14 : 17)*example.s
                                                    height: width
                                                    anchors.leftMargin: ((example.look.hyper || example.look.classic ? 19 : 14)*example.s - width/2)
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    kind: parent.volume ? "volume" : "brightness"
                                                    readonly property color tint: parent.volume ? example.accent : (example.look.light ? "#885400" : "#fbbf24")
                                                    iconColor: example.look.hyper ? "#14171f" : example.fullGauge ?
                                                        example.look.inkOn(tint) : example.look.classic ? tint : example.ink
                                                }
                                                Text {
                                                    textFormat: Text.PlainText
                                                    visible: example.look.classic
                                                    text: example.look.percent(Math.round(parent.pct*100), Settings.cfg.language)
                                                    anchors.right: parent.right
                                                    anchors.rightMargin: 34*example.s
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    color: example.ink
                                                    font.bold: true
                                                    font.pixelSize: 10.5*example.s
                                                }
                                                Text {
                                                    textFormat: Text.PlainText
                                                    text: example.rtl ? "‹" : "›"
                                                    font.pixelSize: (example.look.classic ? 13 : 20)*example.s
                                                    color: example.ink
                                                    anchors.right: parent.right
                                                    anchors.rightMargin: 10*example.s
                                                    anchors.verticalCenter: parent.verticalCenter
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                Item {
                    width: parent.width
                    height: example.look.footerHeight(example.profile.nav, example.stats) * example.s
                    Rectangle {
                        visible: example.look.win11
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: -11*example.s
                        height: 48*example.s
                        width: parent.width + 22*example.s
                        radius: example.look.panelRadius*example.s
                        color: example.look.footer
                        Rectangle {
                            width: parent.width
                            height: parent.radius
                            color: parent.color
                            Rectangle { width: parent.width; height: example.s; color: Qt.rgba(1,1,1,0.12) }
                        }
                    }
                    Row {
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: example.look.win11 ? 38*example.s : 0
                        anchors.horizontalCenter: parent.horizontalCenter
                        spacing: 4*example.s
                        Repeater {
                            model: example.profile.nav ? (example.hasWidgets ? example.profile.tabs.concat(["widgets"]) : example.profile.tabs) : []
                            Rectangle {
                                width: 48*example.s; height: 34*example.s
                                required property string modelData
                                color: modelData === "controls" ? Qt.rgba(example.accent.r,example.accent.g,example.accent.b,0.22) : Qt.rgba(1,1,1,0.045)
                                radius: example.look.corner(12)*example.s
                                SysIcon {
                                    hostWindow: example
                                    anchors.centerIn: parent
                                    width: 19*example.s; height: width
                                    kind: parent.modelData === "notifications" ? "bell" : parent.modelData
                                    iconColor: parent.modelData === "controls" ? example.accent : example.ink
                                }
                                Rectangle {
                                    visible: example.look.win11 && parent.modelData === "controls"
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    anchors.bottom: parent.bottom
                                    width: 16*example.s; height: 3*example.s; radius: height/2
                                    color: example.accent
                                }
                            }
                        }
                    }
                    Row {
                        visible: example.showBattery
                        readonly property bool centered: example.profile.nav && !example.look.win11
                        anchors.left: centered ? undefined : parent.left
                        anchors.horizontalCenter: centered ? parent.horizontalCenter : undefined
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.verticalCenterOffset: (example.look.win11 ? (example.profile.nav ? 22 : 6) : centered ? -18 : 0)*example.s
                        spacing: 4*example.s
                        SysIcon {
                            hostWindow: example; kind: "battery"; iconColor: example.ink
                            width: (example.look.win11 ? 16 : 11)*example.s; height: width
                        }
                        Text {
                            textFormat: Text.PlainText
                            anchors.verticalCenter: parent.verticalCenter
                            text: example.look.percent(82, Settings.cfg.language)
                            color: example.ink
                            font.pixelSize: (example.look.win11 ? 10 : 8.5)*example.s
                        }
                    }
                    Row {
                        anchors.right: parent.right
                        anchors.rightMargin: 7*example.s
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.verticalCenterOffset: (example.profile.nav ? 22 : 6)*example.s
                        spacing: 20*example.s
                        Repeater {
                            model: example.look.win11 ? ["edit", "settings"] : []
                            SysIcon {
                                required property string modelData
                                hostWindow: example; kind: modelData; iconColor: example.ink
                                width: 16*example.s; height: width
                            }
                        }
                    }
                    Row {
                        anchors.right: example.stats ? parent.right : undefined
                        anchors.rightMargin: example.look.pagerMargin * example.s
                        anchors.horizontalCenter: example.stats ? undefined : parent.horizontalCenter
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.verticalCenterOffset: example.look.win11 ? 6*example.s : 0
                        spacing: 7*example.s
                        PageDots {
                            visible: !example.profile.nav
                            tabs: example.profile.nav ? [] : example.profile.tabs
                            current: example.profile.tabs.indexOf("controls")
                            rtl: example.rtl
                            look: example.look
                            unit: example.s
                            ink: example.ink
                            accent: example.accent
                        }
                        Rectangle {
                            visible: !example.profile.nav && example.hasWidgets
                            width: 24*example.s
                            height: 20*example.s
                            radius: Math.min(height/2, example.look.corner(12)*example.s)
                            color: Qt.rgba(1,1,1,0.045)
                            SysIcon {
                                hostWindow: example
                                anchors.centerIn: parent
                                width: 15*example.s; height: width
                                kind: "widgets"
                                iconColor: example.ink
                            }
                        }
                    }
                }
            }
        }
    }
}
