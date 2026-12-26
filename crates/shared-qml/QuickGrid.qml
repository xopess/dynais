import QtQuick

// Preserve the mobile header pair except when three tiles fit on one row.
Column {
    id: grid
    required property var look
    required property real unit
    required property var tiles
    required property string density
    required property Component cell
    readonly property int heroes: look.mobile && tiles.length !== 3 ? Math.min(2, tiles.length) : 0
    spacing: look.sectionGap * unit
    Repeater {
        model: 2
        Rectangle {
            id: region
            required property int index
            readonly property bool hero: index === 0
            readonly property bool group: grid.look.one && !hero
            readonly property real inset: group ? 10 * grid.unit : 0
            readonly property int first: hero ? 0 : grid.heroes
            readonly property int count: hero ? grid.heroes : grid.tiles.length - grid.heroes
            width: grid.width
            height: cells.implicitHeight + inset * 2
            visible: count > 0
            radius: group ? grid.look.cardRadius * grid.unit : 0
            color: group ? grid.look.card : "transparent"
            EqualRows {
                id: cells
                anchors.centerIn: parent
                width: region.width - 2 * region.inset
                columns: region.hero ? 2 : grid.look.columns(grid.density, region.count)
                spacing: grid.look.tileGap * grid.unit
                first: region.first
                count: region.count
                hero: region.hero
                entries: grid.tiles
                cell: grid.cell
            }
        }
    }
}
