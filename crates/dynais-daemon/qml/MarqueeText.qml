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
    readonly property real origin: Bridge.rtl && shouldAnimate ? width - metrics.advanceWidth : 0
    readonly property real end: Bridge.rtl ? 0 : -travelPx

    // Measure independently. Changing elide or width from implicitWidthChanged
    // can re-enter Qt's line layout while it is still shaping the text.
    TextMetrics {
        id: metrics
        font: mqTxt.font
        text: mqTxt.text
    }
    implicitWidth: metrics.advanceWidth
    implicitHeight: mqTxt.implicitHeight
    height: mqTxt.implicitHeight
    clip: mq.overflows

    readonly property real travelPx: Math.max(0, metrics.advanceWidth - mq.width + 4 * hostWindow.s)
    readonly property bool overflows: mq.visible && mq.width > 6 && (metrics.advanceWidth > mq.width + 1.5)
    readonly property bool shouldAnimate: mq.overflows
        && !Bridge.reduceMotion
        && hostWindow.effectsVisible && Live.exposed && hostWindow.mode !== "hidden"
        && !hostWindow.fsMasked

    Text {
        textFormat: Text.PlainText
        id: mqTxt
        x: mq.origin
        y: Math.round((mq.height - implicitHeight) * 0.5)
        width: mq.shouldAnimate ? Math.ceil(metrics.advanceWidth) : Math.max(0, mq.width)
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
        running: false
        loops: Animation.Infinite

        PauseAnimation { duration: 1100 }
        NumberAnimation {
            target: mqTxt
            property: "x"
            from: mq.origin
            to: mq.end
            duration: Math.max(900, Math.round((mq.travelPx / Math.max(12, 28 * hostWindow.s)) * 1000))
            easing.type: Easing.InOutSine
        }
        PauseAnimation { duration: 950 }
        NumberAnimation {
            target: mqTxt
            property: "x"
            from: mq.end
            to: mq.origin
            duration: Math.max(800, Math.round((mq.travelPx / Math.max(12, 34 * hostWindow.s)) * 1000))
            easing.type: Easing.InOutSine
        }
    }

    function restartScroll() {
        mqAnim.stop()
        mqTxt.x = mq.origin
        if (mq.shouldAnimate) mqAnim.start()
    }
    onTextChanged: Qt.callLater(restartScroll)
    onShouldAnimateChanged: Qt.callLater(restartScroll)
    onOriginChanged: Qt.callLater(restartScroll)
    onWidthChanged: Qt.callLater(restartScroll)
}
