import QtQuick
import QtQuick.Templates as T
import QtQuick.Layouts
import QtQuick.Window

Window {
    id: win
    LayoutMirroring.enabled: Settings.cfg.rtl === true
    LayoutMirroring.childrenInherit: true
    width: 980
    height: 740
    minimumWidth: 520
    minimumHeight: 560
    visible: true
    color: design.base
    title: t("win_title", "DynaIS — Ayarlar")

    readonly property real s: 1
    readonly property bool motionAllowed: visible && !Settings.cfg.reduce_motion
    readonly property IslandLook look: IslandLook {
        key: Settings.cfg.island_style || "classic"
        bgColor: Settings.cfg.bg_color || "#0d0e13"
        accentColor: Settings.cfg.auto_theme ? (Settings.systemLight ? "#1155a9" : "#88bfff") : (Settings.cfg.accent_color || "#89b4fa")
        light: Settings.cfg.auto_theme ? Settings.systemLight : luminance(bgColor) > .42
        glass: !!Settings.cfg.liquid_glass
    }
    readonly property SettingsStyle design: SettingsStyle { look: win.look; u: win.s }
    readonly property color accentCol: design.accent
    property int activeTab: 0
    property int selectedScRow: -1
    property string scNameDraft: ""
    property string scIconDraft: "application-x-executable"
    property string scCmdDraft: ""
    property string navFilter: ""

    function t(k, fallback) {
        return (Settings.tr && Settings.tr[k]) ? Settings.tr[k] : fallback;
    }

    readonly property bool compact: width < 720
    readonly property color sidebarColor: design.sidebar
    readonly property color surfaceColor: design.card
    readonly property color fieldColor: design.field
    readonly property color lineColor: design.edge
    readonly property color hoverColor: design.hover
    readonly property color accentColor: design.focus
    readonly property color selectionColor: design.selection
    readonly property color textColor: design.text
    readonly property color mutedColor: design.muted
    readonly property var categories: [
        { icon: "island", title: t("settings_island", "Dinamik Ada"), keywords: "ada island boyut size konum position saat clock font animasyon animation görünürlük visibility ölçek scale tam ekran fullscreen", page: "IslandPage.qml" },
        { icon: "theme", title: t("settings_theme", "Tema ve Renkler"), keywords: "tema theme cam glass liquid sıvı stil style one ui hyperos windows renk color opaklık opacity arka plan background vurgu accent ilerleme progress", page: "ThemesPage.qml" },
        { icon: "controls", title: t("tab_opt_controls", "Kontrol Merkezi"), keywords: "kontrol control panel bluetooth wifi düğme button animasyon animation cpu ram" + (Settings.cfg.hardware?.has_battery ? " pil battery" : ""), page: "ControlsPage.qml" },
        { icon: "shortcuts", title: t("settings_app_shortcuts", "Uygulama Kısayolları"), keywords: "kısayol shortcut uygulama app başlatıcı launcher komut command ikon icon", page: "ShortcutsPage.qml" },
        { icon: "media", title: t("media", "Medya"), keywords: "medya media müzik music şarkı track oynatıcı player spektrum spectrum görselleştirici visualizer efekt effect albüm album", page: "MediaPage.qml" },
        { icon: "notifications", title: t("tab_opt_notifications", "Bildirimler"), keywords: "bildirim notification ışık light glow efekt effect rahatsız dnd", page: "NotificationsPage.qml" },
        { icon: "search", title: t("settings_search", "Arama ve Klavye"), keywords: "arama search klavye keyboard kısayol hotkey tuş masaüstü desktop özel komut custom slash command /", page: "SearchPage.qml" },
        { icon: "power", title: t("settings_power", "Güç ve Göstergeler"), keywords: "güç power kapat shutdown uyku sleep kilit lock ses volume bar klasik classic tam dolgu fill" + (Settings.cfg.hardware?.has_backlight ? " parlaklık brightness" : "") + (Settings.cfg.hardware?.has_battery ? " şarj charge" : ""), page: "PowerPage.qml" },
        { icon: "general", title: t("settings_general", "Genel"), keywords: "genel general dil language yedek backup geri yükle restore güncelleme update servis service sürüm version", page: "GeneralPage.qml" },
        { icon: "widgets", title: t("widgets", "Araçlar"), keywords: "widget widgets github araçlar araç repo", page: "WidgetSettings.qml" }
    ]

    function categoryMatches(cat) {
        var q = win.navFilter.trim().toLowerCase();
        if (q === "") return true;
        return cat.title.toLowerCase().indexOf(q) >= 0 || cat.keywords.indexOf(q) >= 0;
    }

    readonly property real pageBottom: pageFlick.contentY + pageFlick.height - pageContent.y - pageLoader.y

    onActiveFocusItemChanged: {
        const field = activeFocusItem
        // A page loader can inherit focus when its previous content is removed.
        // Only scroll individual controls into view, never the entire page.
        if (!field || field === pageLoader || field.height > pageFlick.height) return
        let ancestor = field
        while (ancestor && ancestor !== pageLoader) ancestor = ancestor.parent
        if (!ancestor) return
        const top = field.mapToItem(pageFlick.contentItem, 0, 0).y
        const bottom = top + field.height
        if (top < pageFlick.contentY)
            pageFlick.contentY = Math.max(0, top - 8)
        else if (bottom > pageFlick.contentY + pageFlick.height)
            pageFlick.contentY = Math.min(Math.max(0, pageFlick.contentHeight - pageFlick.height),
                                          bottom - pageFlick.height + 8)
    }

    onActiveTabChanged: {
        pageFlick.cancelFlick();
        pageFlick.contentY = 0;
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // Compact mobile/narrow top bar only
        Loader {
            active: win.compact
            visible: active
            Layout.fillWidth: true
            Layout.preferredHeight: 56
            sourceComponent: Rectangle {
                color: win.sidebarColor

                Rectangle {
                    anchors.bottom: parent.bottom
                    width: parent.width
                    height: 1
                    color: win.lineColor
                }

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 16
                    anchors.rightMargin: 16
                    spacing: 10

                    Rectangle {
                        implicitWidth: 30
                        implicitHeight: 30
                        radius: Math.min(height / 2, win.design.controlRadius)
                        color: win.selectionColor

                        Rectangle {
                            width: 18
                            height: 7
                            radius: Math.min(height / 2, win.design.controlRadius)
                            anchors.centerIn: parent
                            color: win.accentColor
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        text: win.t("win_title", "DynaIS — Ayarlar")
                        color: win.textColor
                        font.pixelSize: 16
                        font.weight: Font.DemiBold
                        elide: Text.ElideRight
                    }

                    M3Btn {
                        hostWindow: win
                        text: win.t("btn_toggle_island", "Adayı Aç / Gizle")
                        kind: "outline"
                        onClicked: Settings.sendPreviewCmd("toggle", "", "")
                    }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            // Sidebar with Brand, Quick Search, Vector Icons, and Footer
            Rectangle {
                visible: !win.compact
                Layout.preferredWidth: (win.look.one ? 254 : win.look.hyper ? 250 : 242) * win.s
                Layout.fillHeight: true
                color: win.sidebarColor
                Rectangle {
                    visible: win.look.hyper
                    anchors.fill: parent
                    gradient: Gradient {
                        GradientStop { position: 0; color: Qt.rgba(win.accentCol.r, win.accentCol.g, win.accentCol.b, .13) }
                        GradientStop { position: .56; color: "transparent" }
                    }
                }

                Rectangle {
                    anchors.right: parent.right
                    width: 1
                    height: parent.height
                    color: win.lineColor
                }

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 14
                    spacing: 12

                    // Brand Header
                    RowLayout {
                        Layout.fillWidth: true
                        Layout.leftMargin: 4
                        Layout.rightMargin: 4
                        Layout.topMargin: 2
                        spacing: 10

                        Rectangle {
                            implicitWidth: 32
                            implicitHeight: 32
                            radius: Math.min(height / 2, win.design.controlRadius)
                            color: win.selectionColor
                            border.width: 1
                            border.color: Qt.rgba(win.accentColor.r, win.accentColor.g, win.accentColor.b, 0.35)

                            Rectangle {
                                width: 18
                                height: 7
                                radius: Math.min(height / 2, win.design.controlRadius)
                                anchors.centerIn: parent
                                color: win.accentColor
                            }
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 1
                            Text {
                                text: "DynaIS"
                                color: win.textColor
                                font.pixelSize: 15
                                font.weight: Font.DemiBold
                            }
                            Text {
                                textFormat: Text.PlainText
                                text: Settings.appVersion
                                color: win.mutedColor
                                font.pixelSize: 11
                            }
                        }
                    }

                    // Instant Category Filter Search
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: win.design.controlHeight
                        radius: Math.min(height / 2, win.design.controlRadius)
                        color: win.fieldColor
                        border.width: 1
                        border.color: navSearchInput.activeFocus ? win.accentColor : win.lineColor

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 8
                            spacing: 7

                            CatIcon {
                                hostWindow: win
                                kind: "search"
                                iconColor: navSearchInput.activeFocus ? win.accentColor : win.mutedColor
                                width: 14
                                height: 14
                            }

                            TextInput {
                                id: navSearchInput
                                Layout.fillWidth: true
                                text: win.navFilter
                                color: win.textColor
                                font.pixelSize: 12
                                selectByMouse: true
                                clip: true
                                onTextChanged: {
                                    win.navFilter = text;
                                    if (text.trim() !== "") {
                                        for (var i = 0; i < win.categories.length; i++) {
                                            if (win.categoryMatches(win.categories[i])) {
                                                win.activeTab = i;
                                                break;
                                            }
                                        }
                                    }
                                }

                                Text {
                                    textFormat: Text.PlainText
                                    anchors.fill: parent
                                    verticalAlignment: Text.AlignVCenter
                                    text: win.t("hk_search", "Ara...")
                                    color: win.mutedColor
                                    font.pixelSize: 12
                                    visible: navSearchInput.text === ""
                                }
                            }

                            Text {
                                visible: navSearchInput.text !== ""
                                text: "×"
                                color: win.mutedColor
                                font.pixelSize: 14
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: { navSearchInput.text = ""; win.navFilter = ""; }
                                }
                            }
                        }
                    }

                    // Category Navigation List
                    ColumnLayout {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        spacing: 3

                        Repeater {
                            id: categoryRepeater
                            model: win.categories

                            delegate: T.Button {
                                id: categoryButton
                                objectName: "category-" + index
                                required property int index
                                required property var modelData
                                readonly property bool selected: win.activeTab === index
                                readonly property bool matched: win.categoryMatches(modelData)

                                visible: matched
                                Layout.fillWidth: true
                                implicitHeight: Math.min(win.design.rowHeight, Math.max(30 * win.s, (win.height - 198 * win.s) / win.categories.length))
                                text: modelData.title
                                Accessible.selected: selected
                                hoverEnabled: true
                                focusPolicy: Qt.StrongFocus
                                onClicked: win.activeTab = index
                                Keys.onReturnPressed: win.activeTab = index
                                Keys.onUpPressed: if (index > 0) categoryRepeater.itemAt(index - 1).forceActiveFocus()
                                Keys.onDownPressed: if (index + 1 < win.categories.length) categoryRepeater.itemAt(index + 1).forceActiveFocus()

                                HoverHandler { cursorShape: Qt.PointingHandCursor }

                                contentItem: RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 12
                                    anchors.rightMargin: 10
                                    spacing: 10

                                    CatIcon {
                                        hostWindow: win
                                        kind: categoryButton.modelData.icon
                                        iconColor: categoryButton.selected ? win.accentColor : win.mutedColor
                                        width: 16
                                        height: 16
                                    }

                                    Text {
                                        textFormat: Text.PlainText
                                        Layout.fillWidth: true
                                        text: categoryButton.text
                                        color: categoryButton.selected ? win.textColor : win.mutedColor
                                        font.pixelSize: 13
                                        font.weight: categoryButton.selected ? Font.DemiBold : Font.Normal
                                        verticalAlignment: Text.AlignVCenter
                                        elide: Text.ElideRight
                                    }
                                }
                                background: Rectangle {
                                    radius: win.design.controlRadius
                                    PointerReveal { shell: win }
                                    color: categoryButton.selected ? win.selectionColor
                                          : categoryButton.hovered ? win.hoverColor : "transparent"
                                    Behavior on color { enabled: !Settings.cfg.reduce_motion; ColorAnimation { duration: 110 } }
                                    border.width: categoryButton.visualFocus ? 2 * win.s : 0
                                    border.color: win.accentColor

                                    Rectangle {
                                        visible: categoryButton.selected && win.design.fluent
                                        width: 3 * win.s
                                        height: (win.look.win10 ? parent.height : 18 * win.s)
                                        radius: win.look.win10 ? 0 : width / 2
                                        anchors.left: parent.left
                                        anchors.verticalCenter: parent.verticalCenter
                                        color: win.accentColor
                                    }
                                }
                            }
                        }

                        Item { Layout.fillHeight: true }
                    }

                    // Bottom Quick Action
                    M3Btn {
                        hostWindow: win
                        Layout.fillWidth: true
                        text: win.t("btn_toggle_island", "Adayı Aç / Gizle")
                        kind: "outline"
                        onClicked: Settings.sendPreviewCmd("toggle", "", "")
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                spacing: 0

                ComboLoader {
                    objectName: "compactCategory"
                    active: win.compact
                    Layout.fillWidth: true
                    Layout.margins: 16 * win.s
                    Layout.bottomMargin: 4 * win.s
                    hostWindow: win
                    options: win.categories
                    selection: win.activeTab
                    role: "title"
                    label: win.t("settings_categories", "Ayar Kategorileri")
                    onPicked: function(index) { win.activeTab = index }
                }

                Item {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true

                    Flickable {
                        id: pageFlick
                        anchors.fill: parent
                        contentWidth: width
                        contentHeight: pageContent.y + pageContent.height + 32
                        boundsBehavior: Flickable.StopAtBounds
                        flickableDirection: Flickable.VerticalFlick

                        T.ScrollBar.vertical: pageScrollbar

                        ColumnLayout {
                            id: pageContent
                            readonly property int gutter: (win.compact ? 16 : win.look.mobile ? 28 : 32) * win.s
                            width: Math.min(760, pageFlick.width - gutter * 2 - 8)
                            x: Math.round((pageFlick.width - width) / 2)
                            y: win.compact ? 14 : 28
                            spacing: 16

                            RowLayout {
                                Layout.fillWidth: true
                                Layout.bottomMargin: 4
                                spacing: 12

                                Rectangle {
                                    implicitWidth: 36
                                    implicitHeight: 36
                                    radius: Math.min(height / 2, win.design.controlRadius)
                                    color: win.selectionColor
                                    border.width: 1
                                    border.color: Qt.rgba(win.accentColor.r, win.accentColor.g, win.accentColor.b, 0.3)

                                    CatIcon {
                                        hostWindow: win
                                        anchors.centerIn: parent
                                        kind: win.categories[win.activeTab].icon
                                        iconColor: win.accentColor
                                        width: 18
                                        height: 18
                                    }
                                }

                                Text {
                                    Layout.fillWidth: true
                                    text: win.categories[win.activeTab].title
                                    color: win.textColor
                                    font.pixelSize: win.design.title
                                    font.weight: Font.DemiBold
                                    wrapMode: Text.WordWrap
                                    Accessible.role: Accessible.Heading
                                }
                            }

                            Loader {
                                id: pageLoader
                                Layout.fillWidth: true
                                readonly property Item currentPage: item as Item
                                Layout.preferredHeight: currentPage ? currentPage.implicitHeight : 0
                                // Resolve only the selected resource. Other pages, including the
                                // five live style previews, need no QML types at startup.
                                readonly property url pageUrl: win.categories[win.activeTab].page
                                property bool ready: false
                                Component.onCompleted: {
                                    ready = true
                                    setSource(pageUrl, { hostWindow: win })
                                }
                                onPageUrlChanged: if (ready) setSource(pageUrl, { hostWindow: win })
                                onLoaded: {
                                    if (!Settings.cfg.reduce_motion) {
                                        pageFadeIn.restart();
                                    }
                                }
                                NumberAnimation {
                                    id: pageFadeIn
                                    target: pageLoader
                                    property: "opacity"
                                    from: 0.35
                                    to: 1.0
                                    duration: 130
                                    easing.type: Easing.OutCubic
                                }
                            }
                        }
                    }

                    T.ScrollBar {
                        id: pageScrollbar
                        anchors.top: parent.top
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        anchors.topMargin: 6
                        anchors.bottomMargin: 6
                        anchors.rightMargin: 3
                        padding: 0
                        width: 6
                        hoverEnabled: true
                        minimumSize: 0.08
                        visible: policy !== T.ScrollBar.AlwaysOff
                        policy: pageFlick.contentHeight > pageFlick.height + 2 ? T.ScrollBar.AlwaysOn : T.ScrollBar.AlwaysOff

                        background: Item {}

                        contentItem: Rectangle {
                            implicitWidth: 6 * win.s
                            implicitHeight: 6 * win.s
                            radius: Math.min(height / 2, win.design.controlRadius)
                            color: pageScrollbar.pressed
                                ? win.accentColor
                                : (pageScrollbar.hovered || pageScrollbar.active ? win.mutedColor : win.design.outline)
                            opacity: pageScrollbar.pressed ? 1.0 : (pageScrollbar.hovered || pageScrollbar.active ? 0.9 : 0.65)
                            Behavior on color { enabled: !Settings.cfg.reduce_motion; ColorAnimation { duration: 120 } }
                            Behavior on opacity { enabled: !Settings.cfg.reduce_motion; NumberAnimation { duration: 120 } }
                        }
                    }
                }
            }
        }
    }
}
