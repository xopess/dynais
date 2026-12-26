import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

GridLayout {
    required property var hostWindow
    Layout.fillWidth: true
    columns: width >= (hostWindow.look.mobile ? 420 : 380) * hostWindow.s ? 2 : 1
    rowSpacing: hostWindow.design.gap
    columnSpacing: rowSpacing
}
