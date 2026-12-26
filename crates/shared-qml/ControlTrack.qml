import QtQuick

// The track itself is passive. Mouse and keyboard handling live in the panel.
Item {
    id: track
    required property var look
    required property real unit
    required property real fraction
    required property color accent
    property bool hovered: false
    property bool motion: false
    readonly property real frac: Math.max(0, Math.min(fraction, 1))
    readonly property real thumb: (look.win11 ? 20 : look.win10 ? 6 : look.one ? 18 : 0) * unit
    readonly property real offset: (width - thumb) * frac
    height: look.sliderHeight * unit
    Rectangle {
        anchors.centerIn: parent
        width: parent.width
        height: track.look.trackHeight * track.unit
        radius: track.look.win10 ? 0 : height/2
        color: track.look.glass ? track.look.glassTrack : track.look.hyper ? Qt.rgba(1,1,1,0.15) : track.look.one ? "#393d47" : "#8d8d8d"
        border.width: track.look.glass ? track.unit : 0
        border.color: track.look.glassRim
        // Clip a full-width pill to avoid square ends or an overflowing fill near zero.
        Item {
            anchors.left: parent.left
            height: parent.height
            width: track.look.hyper ? parent.width * track.frac : track.offset + track.thumb/2
            clip: true
            Rectangle {
                anchors.left: parent.left
                width: track.look.hyper || track.look.one ? track.width : parent.width
                height: parent.height
                radius: track.look.win10 ? 0 : height/2
                color: track.look.glassTint(track.accent, 0.90)
                Rectangle {
                    anchors.fill: parent
                    visible: track.look.glass
                    radius: parent.radius
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, 0.36) }
                        GradientStop { position: 0.45; color: "transparent" }
                        GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, 0.14) }
                    }
                }
            }
        }
        Rectangle {
            anchors.fill: parent
            visible: track.look.glass
            radius: parent.radius
            border.width: track.unit
            border.color: track.look.glassRim
            gradient: Gradient {
                GradientStop { position: 0.0; color: track.look.glassTopSheen }
                GradientStop { position: 0.42; color: "transparent" }
                GradientStop { position: 1.0; color: track.look.glassBottomSheen }
            }
        }
    }
    Rectangle {
        visible: track.thumb > 0
        anchors.left: parent.left
        anchors.leftMargin: track.offset
        anchors.verticalCenter: parent.verticalCenter
        width: track.thumb
        height: track.look.win10 ? 16 * track.unit : width
        radius: track.look.win10 ? 0 : width/2
        color: track.look.glass ? (track.look.light ? Qt.rgba(1,1,1,0.88) : Qt.rgba(0.92,0.96,1,0.34))
            : track.look.win11 ? "#454545" : track.look.one || track.hovered ? "#ffffff" : track.accent
        border.width: track.look.glass || track.look.win11 ? track.unit : 0
        border.color: track.look.glass ? track.look.glassRim : Qt.rgba(1,1,1,0.14)
        Rectangle {
            anchors.centerIn: parent
            visible: track.look.win11
            width: (track.hovered ? 14 : 10) * track.unit
            height: width
            radius: width/2
            color: track.accent
            Behavior on width { enabled: track.motion; NumberAnimation { duration: 100 } }
        }
    }
}
