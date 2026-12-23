import QtQuick
import QtQuick.Window

Item {
    required property var hostWindow
    id: mq
    property string text: ""
    property color color: Bridge.textColor
    property real fontPixelSize: 10 * hostWindow.s
    property bool fontBold: false
    property bool fontStrikeout: false
    property string fontFamily: hostWindow.defaultFontFamily
    property int horizontalAlignment: Text.AlignLeft

    implicitWidth: mqTxt.implicitWidth
    implicitHeight: mqTxt.implicitHeight
    height: mqTxt.implicitHeight
    clip: mq.overflows

    readonly property real travelPx: Math.max(0, mqTxt.implicitWidth - mq.width + 4 * hostWindow.s)
    readonly property bool overflows: mq.visible && mq.width > 6 && (mqTxt.implicitWidth > mq.width + 1.5)
    readonly property bool shouldAnimate: mq.overflows
        && !Bridge.reduceMotion
        && hostWindow.mode !== "hidden"
        && !hostWindow.fsMasked

    Text {
        id: mqTxt
        x: 0
        y: Math.round((mq.height - implicitHeight) * 0.5)
        width: mq.overflows ? implicitWidth : mq.width
        text: mq.text
        color: mq.color
        font.family: mq.fontFamily
        font.pixelSize: mq.fontPixelSize
        font.bold: mq.fontBold
        font.strikeout: mq.fontStrikeout
        horizontalAlignment: mq.overflows ? Text.AlignLeft : mq.horizontalAlignment
        elide: mq.shouldAnimate ? Text.ElideNone : (mq.overflows ? Text.ElideRight : Text.ElideNone)
        maximumLineCount: 1
    }

    SequentialAnimation {
        id: mqAnim
        running: mq.shouldAnimate
        loops: Animation.Infinite

        PauseAnimation { duration: 1100 }
        NumberAnimation {
            target: mqTxt
            property: "x"
            from: 0
            to: -mq.travelPx
            duration: Math.max(900, Math.round((mq.travelPx / Math.max(12, 28 * hostWindow.s)) * 1000))
            easing.type: Easing.InOutSine
        }
        PauseAnimation { duration: 950 }
        NumberAnimation {
            target: mqTxt
            property: "x"
            from: -mq.travelPx
            to: 0
            duration: Math.max(800, Math.round((mq.travelPx / Math.max(12, 34 * hostWindow.s)) * 1000))
            easing.type: Easing.InOutSine
        }
    }

    onTextChanged: {
        mqTxt.x = 0;
        if (mq.shouldAnimate) {
            mqAnim.restart();
        }
    }
    onShouldAnimateChanged: {
        if (!mq.shouldAnimate) {
            mqTxt.x = 0;
        }
    }
    onWidthChanged: {
        if (!mq.overflows) {
            mqTxt.x = 0;
        }
    }
}
