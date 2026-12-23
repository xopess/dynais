import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

GridLayout {
    Layout.fillWidth: true
    columns: width >= 380 ? 2 : 1
    rowSpacing: 8
    columnSpacing: 8
}
