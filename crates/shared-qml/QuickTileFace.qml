import QtQuick

// A single visual delegate for the real grid and the scaled settings view.
// Actions and edit affordances are owned by DynamicQuickTile.
Item {
    id: face
    required property var look
    required property real unit
    required property string density
    required property string title
    required property string icon
    required property color accent
    required property color ink
    required property bool checked
    required property bool labels
    required property bool hero
    property int columns: 4
    property bool split: false
    property bool hovered: false
    property bool reduceMotion: true
    property bool focused: false
    property bool rtl: false
    property string detail: ""
    property string badge: ""
    property var motion: null
    readonly property real s: unit
    readonly property alias buttonSurface: surface
    readonly property bool circle: look.mobile && !hero
    readonly property real faceH: look.faceHeight(density, hero) * unit
    readonly property real splitWidth: split && look.win11 ? Math.min(width * 0.38, 34 * unit) : 0
    readonly property color keyInk: checked ? look.inkOn(accent) : ink
    readonly property color glyph: checked && look.mobile && look.luminance(accent) < 0.30 ? "#ffffff" : keyInk
    implicitHeight: look.cellHeight(density, hero, labels) * unit

    Rectangle {
        id: surface
        objectName: "tileSurface"
        anchors.top: parent.top
        anchors.horizontalCenter: parent.horizontalCenter
        width: face.circle && face.columns === 4 ? height : face.width
        height: face.faceH
        radius: face.circle ? height/2 : face.hero ? (face.look.one ? height/2 : 21*face.unit) : face.look.corner(5)*face.unit
        color: face.checked ? face.look.glassTint(face.accent) : face.hero && face.look.one ? face.look.card : face.look.tile
        Behavior on color { enabled: !face.reduceMotion && face.visible; ColorAnimation { duration: 155; easing.type: Easing.OutCubic } }
        border.width: face.focused ? 2*face.unit : face.look.glass || face.look.win10 || face.look.win11 || face.look.hyper ? face.unit : 0
        border.color: face.focused ? face.keyInk : face.hovered ? Qt.rgba(1,1,1,face.look.glass ? 0.62 : 0.45) :
                      face.look.glass ? face.look.glassRim : face.look.win10 ? "#3a3a3a" : face.look.hairline
        Rectangle {
            anchors.fill: parent
            visible: face.look.glass
            radius: parent.radius
            gradient: Gradient {
                GradientStop { position: 0.0; color: face.look.glassTopSheen }
                GradientStop { position: 0.38; color: face.look.glassMidSheen }
                GradientStop { position: 0.64; color: "transparent" }
                GradientStop { position: 1.0; color: face.look.glassBottomSheen }
            }
        }
        Rectangle {
            visible: face.hero && face.look.one
            width: 32*face.unit; height: width; radius: width/2
            anchors.verticalCenter: parent.verticalCenter
            anchors.left: parent.left
            anchors.leftMargin: 8*face.unit
            color: face.checked ? Qt.rgba(0,0,0,0.13) : face.look.tile
        }
        Item {
            anchors.left: parent.left
            anchors.top: parent.top
            width: face.hero ? 48*face.unit : parent.width - face.splitWidth
            height: face.look.win10 && face.labels ? 34*face.unit : parent.height
            SysIcon {
                hostWindow: face
                width: (face.hero ? 21 : face.look.win10 ? 17 : face.look.win11 ? 18 : 19)*face.unit
                height: width
                anchors.left: face.look.win10 && face.labels ? parent.left : undefined
                anchors.leftMargin: face.look.win10 && face.labels ? 8*face.unit : 0
                anchors.horizontalCenter: face.look.win10 && face.labels ? undefined : parent.horizontalCenter
                anchors.verticalCenter: parent.verticalCenter
                kind: face.icon
                iconColor: face.glyph
                rotation: face.motion ? face.motion.iconRot : 0
                scale: face.motion ? face.motion.iconScale : 1
                transform: Translate { y: face.motion ? face.motion.iconOffsetY : 0 }
            }
        }
        Item {
            visible: face.splitWidth > 0
            width: face.splitWidth
            height: parent.height
            anchors.right: parent.right
            Rectangle {
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                height: parent.height*0.55
                width: face.unit
                color: face.checked ? Qt.rgba(0,0,0,0.24) : Qt.rgba(1,1,1,0.12)
            }
            Text {
                textFormat: Text.PlainText
                anchors.centerIn: parent
                text: face.rtl ? "‹" : "›"
                color: face.keyInk
                font.pixelSize: 19*face.unit
            }
        }
        Column {
            visible: face.hero
            anchors.left: parent.left
            anchors.leftMargin: 48*face.unit
            anchors.right: parent.right
            anchors.rightMargin: 10*face.unit
            anchors.verticalCenter: parent.verticalCenter
            spacing: 2*face.unit
            Text {
                width: parent.width
                text: face.title
                textFormat: Text.PlainText
                font.pixelSize: 12*face.unit
                font.bold: true
                color: face.keyInk
                elide: Text.ElideRight
                horizontalAlignment: Text.AlignLeft
            }
            Text {
                width: parent.width
                text: face.detail
                textFormat: Text.PlainText
                font.pixelSize: 10*face.unit
                color: face.keyInk
                elide: Text.ElideRight
                horizontalAlignment: Text.AlignLeft
            }
        }
        Text {
            visible: face.look.win10 && face.labels
            anchors.left: parent.left
            anchors.leftMargin: 7*face.unit
            anchors.right: parent.right
            anchors.rightMargin: 4*face.unit
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 6*face.unit
            text: face.title
            textFormat: Text.PlainText
            color: face.keyInk
            font.pixelSize: 10.5*face.unit
            fontSizeMode: Text.HorizontalFit
            minimumPixelSize: Math.max(1, 9*face.unit)
            elide: Text.ElideRight
            horizontalAlignment: Text.AlignLeft
        }
    }
    Text {
        visible: !face.hero && !face.look.win10 && face.labels
        width: parent.width
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        color: face.ink
        text: face.title
        textFormat: Text.PlainText
        font.pixelSize: (face.look.win11 ? 11 : 10)*face.unit
        font.weight: Font.Normal
        elide: Text.ElideRight
        horizontalAlignment: Text.AlignHCenter
    }
    Rectangle {
        visible: !face.hero && face.badge.length > 0
        anchors.top: parent.top
        anchors.right: parent.right
        radius: face.look.win10 ? 0 : 5*face.unit
        color: "#17191e"
        height: 12*face.unit
        width: badgeText.implicitWidth + 5*face.unit
        Text {
            textFormat: Text.PlainText
            id: badgeText
            anchors.centerIn: parent
            font.pixelSize: 8*face.unit
            color: "#ffffff"
            text: face.badge
        }
    }
}
