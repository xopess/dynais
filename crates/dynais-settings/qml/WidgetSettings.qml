import QtQuick
import QtQuick.Layouts
import QtQuick.Controls

ColumnLayout {
    id: panel
    required property var hostWindow
    spacing: 16
    readonly property var state: Settings.widgetState
    readonly property var preview: state.preview || ({})
    readonly property bool pending: !!preview.ticket
    readonly property var installed: state.items || []
    property string confirming: ""
    function command(op, id) {
        if (state.busy) return
        confirming = ""
        Settings.widgetCommand(op, id || "", "", "")
    }
    Component.onCompleted: command("list")

    component Detail: Text {
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: panel.hostWindow.mutedColor
        font.pixelSize: 12
        lineHeight: 1.22
    }
    component WidgetTile: Rectangle {
        id: tile
        required property var entry
        property bool reviewing: false
        readonly property bool removing: panel.confirming === entry.id
        Layout.fillWidth: true
        implicitHeight: body.implicitHeight + 28
        color: panel.hostWindow.fieldColor
        radius: Math.min(height / 2, panel.hostWindow.design.controlRadius)
        border.width: 1
        border.color: reviewing ? panel.hostWindow.accentColor : panel.hostWindow.lineColor
        ColumnLayout {
            id: body
            anchors.fill: parent
            anchors.margins: 14
            spacing: 10
            RowLayout {
                spacing: 12
                Rectangle {
                    readonly property color tint: tile.entry.color || panel.hostWindow.accentColor
                    color: Qt.rgba(tint.r,tint.g,tint.b,0.18)
                    radius: Math.min(height / 2, panel.hostWindow.design.controlRadius)
                    implicitHeight: 50; implicitWidth: 50
                    CatIcon {
                        anchors.centerIn: parent
                        hostWindow: panel.hostWindow
                        kind: tile.entry.icon === "music" ? "media" : (tile.entry.icon || "widgets")
                        width: 26; height: width
                        iconColor: parent.tint
                    }
                }
                ColumnLayout {
                    spacing: 3
                    Detail {
                        color: panel.hostWindow.textColor
                        font.pixelSize: 16
                        font.weight: Font.DemiBold
                        text: tile.entry.name || ""
                    }
                    Detail { text: (tile.entry.repo || "") + "   ·   v" + (tile.entry.version || "") }
                }
            }
            Detail {
                visible: tile.reviewing
                text: tile.reviewing ? tile.entry.id + "   @   " + (tile.entry.commit || "").slice(0, 12) : ""
            }
            Detail {
                color: panel.hostWindow.textColor
                text: (tile.entry.interval ? "GET   " : "") + (tile.entry.target || "") +
                    (tile.entry.interval ? "   ·   " + tile.entry.interval + " " + Settings.tr.unit_sec : "")
            }
            Detail { visible: tile.reviewing; text: tile.entry.paths || "" }
            Detail {
                visible: !!tile.entry.bearer || !!tile.entry.needsSecret
                text: tile.entry.bearer ? Settings.tr.widget_bearer + "  " + tile.entry.domain :
                    Settings.tr.widget_secret + "   ·   dynais-ctl widget secret " + tile.entry.id + " < …"
            }
            GridLayout {
                Layout.fillWidth: true
                columns: width < 340 ? 1 : 2
                enabled: !panel.state.busy
                M3ToggleRow {
                    visible: !tile.reviewing && !tile.removing
                    hostWindow: panel.hostWindow
                    checked: !!tile.entry.enabled
                    label: checked ? Settings.tr.on : Settings.tr.off
                    onToggled: panel.command(checked ? "enable" : "disable", tile.entry.id)
                }
                M3Btn {
                    visible: tile.reviewing
                    objectName: tile.reviewing ? "widgetApprove" : ""
                    hostWindow: panel.hostWindow
                    kind: "filled"
                    Layout.fillWidth: true
                    text: Settings.tr.widget_approve + (tile.entry.update ? "  ·  " + Settings.tr.btn_update_now : "")
                    onClicked: panel.command("approve", tile.entry.ticket)
                }
                M3Btn {
                    visible: !tile.reviewing
                    hostWindow: panel.hostWindow
                    kind: "error"
                    text: Settings.tr.widget_remove + (tile.removing ? " ?" : "")
                    onClicked: {
                        if (tile.removing) panel.command("remove", tile.entry.id)
                        else panel.confirming = tile.entry.id
                    }
                }
                M3Btn {
                    visible: tile.reviewing || tile.removing
                    hostWindow: panel.hostWindow
                    text: Settings.tr.btn_cancel
                    onClicked: {
                        if (tile.reviewing) panel.command("cancel")
                        else panel.confirming = ""
                    }
                }
            }
        }
    }

    M3Card {
        hostWindow: panel.hostWindow
        cardTitle: "GitHub"
        cardSub: hostWindow.t("repo_hint", "Kök dizininde widget.json bulunan herkese açık bir depo gir.")
        GridLayout {
            Layout.fillWidth: true
            columns: width < 330 ? 1 : 2
            enabled: !panel.state.busy && !panel.pending
            TextField {
                id: repo
                objectName: "widgetRepo"
                Layout.fillWidth: true
                maximumLength: 160
                placeholderText: "https://github.com/owner/repo"
                Accessible.name: placeholderText
                color: panel.hostWindow.textColor
                placeholderTextColor: panel.hostWindow.mutedColor
                leftPadding: 12; rightPadding: 12
                implicitHeight: 40
                background: Rectangle {
                    radius: Math.min(height / 2, panel.hostWindow.design.controlRadius)
                    color: panel.hostWindow.fieldColor
                    border.color: repo.activeFocus ? panel.hostWindow.accentColor : panel.hostWindow.lineColor
                }
                onAccepted: if (text.trim()) panel.command("preview", text.trim())
            }
            M3Btn {
                hostWindow: panel.hostWindow
                objectName: "widgetPreview"
                kind: "filled"
                text: Settings.tr.widget_preview
                enabledBtn: !!repo.text.trim()
                onClicked: panel.command("preview", repo.text.trim())
            }
        }
        ProgressBar {
            Layout.fillWidth: true
            visible: !!panel.state.busy
            indeterminate: visible
        }
        Detail {
            visible: !!panel.state.error
            text: (panel.state.failedPreview ? panel.hostWindow.t("repo_error", "Araç yüklenemedi. Bağlantıyı, depoyu ve widget.json dosyasını kontrol et.") : Settings.tr.live_error)
                + (panel.state.limit ? " · ≤ " + Number(panel.state.limit).toLocaleString(Qt.locale(), "f", 0)
                   : panel.state.detail ? " · " + panel.state.detail : "")
        }
        Loader {
            Layout.fillWidth: true
            active: panel.pending
            sourceComponent: WidgetTile { entry: panel.preview; reviewing: true }
        }
    }
    M3Card {
        hostWindow: panel.hostWindow
        cardTitle: hostWindow.t("installed_widgets", "Kurulu araçlar") + "   ·   " + panel.installed.length
        visible: !panel.pending
        ColumnLayout {
            visible: !panel.installed.length && !panel.state.busy
            Layout.fillWidth: true
            spacing: 12
            CatIcon {
                Layout.alignment: Qt.AlignHCenter
                hostWindow: panel.hostWindow
                kind: "widgets"
                Layout.preferredWidth: 36; Layout.preferredHeight: 36
                iconColor: panel.hostWindow.accentColor
            }
            Detail {
                horizontalAlignment: Text.AlignHCenter
                text: panel.hostWindow.t("widgets_empty", "Henüz araç kurulmadı.")
            }
        }
        Repeater {
            model: panel.installed
            delegate: WidgetTile {
                required property var modelData
                entry: modelData
            }
        }
    }
}
