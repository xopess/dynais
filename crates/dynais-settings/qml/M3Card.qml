import QtQuick
import QtQuick.Layouts
import QtQuick.Window

Rectangle {
    required property var hostWindow
    id: viewRoot
    property string cardTitle: ""
    property string cardSub: ""
    default property alias content: innerCol.data
    readonly property real contentTop: outerCol.y + innerCol.y
    readonly property alias contentSpacing: innerCol.spacing

    Layout.fillWidth: true
    implicitHeight: outerCol.implicitHeight + 2 * hostWindow.design.inset
    radius: hostWindow.design.cardRadius
    color: hostWindow.surfaceColor
    border.width: hostWindow.look.glass ? hostWindow.s : (hostWindow.look.one ? 0 : hostWindow.s)
    border.color: hostWindow.look.glass ? hostWindow.look.glassRim : hostWindow.lineColor

    Rectangle {
        anchors.fill: parent
        visible: viewRoot.hostWindow.look.glass
        radius: parent.radius
        gradient: Gradient {
            GradientStop { position: 0.0; color: viewRoot.hostWindow.look.glassTopSheen }
            GradientStop { position: 0.28; color: viewRoot.hostWindow.look.glassMidSheen }
            GradientStop { position: 0.65; color: "transparent" }
            GradientStop { position: 1.0; color: viewRoot.hostWindow.look.glassBottomSheen }
        }
    }

    Rectangle {
        visible: !viewRoot.hostWindow.look.glass && (viewRoot.hostWindow.look.win11 || viewRoot.hostWindow.look.hyper)
        height: viewRoot.hostWindow.s
        anchors.top: parent.top
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.max(0, parent.width - 2 * parent.radius)
        color: viewRoot.hostWindow.look.light ? "#e0ffffff" : "#38ffffff"
    }

    ColumnLayout {
        id: outerCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: hostWindow.design.inset
        spacing: (hostWindow.look.one ? 18 : hostWindow.look.hyper ? 16 : 14) * hostWindow.s

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 3 * hostWindow.s
            Text {
                Layout.fillWidth: true
                text: cardTitle
                color: hostWindow.textColor
                font.pixelSize: hostWindow.design.heading
                font.weight: hostWindow.design.weight
                wrapMode: Text.WordWrap
                Accessible.role: Accessible.Heading
            }
            Text {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                text: cardSub
                color: hostWindow.mutedColor
                font.pixelSize: 12 * hostWindow.s
                wrapMode: Text.WordWrap
                visible: cardSub !== ""
            }
        }

        ColumnLayout {
            id: innerCol
            Layout.fillWidth: true
            spacing: hostWindow.design.gap
        }
    }
}
