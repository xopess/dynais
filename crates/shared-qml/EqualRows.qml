import QtQuick

// Each Row owns its width calculation. Grid would use column maxima from
// other rows, and Flow can wrap a fractional pixel early at noninteger scales.
Column {
    id: rows
    required property var entries
    required property int columns
    required property Component cell
    property int first: 0
    property int count: entries.length
    property bool hero: false

    Repeater {
        model: Math.ceil(rows.count / rows.columns)
        Row {
            id: line
            required property int index
            readonly property int offset: index * rows.columns
            readonly property int length: Math.min(rows.columns, rows.count - offset)
            width: rows.width
            spacing: rows.spacing
            Repeater {
                model: line.length
                Loader {
                    required property int index
                    readonly property int slotIndex: rows.first + line.offset + index
                    readonly property var entry: rows.entries[slotIndex]
                    readonly property int cols: line.length
                    readonly property bool hero: rows.hero
                    width: Math.max(0, (line.width - (cols - 1) * line.spacing) / Math.max(1, cols))
                    sourceComponent: rows.cell
                }
            }
        }
    }
}
