import QtQuick
import QtTest
import "../crates/shared-qml"

TestCase {
    id: test
    name: "QuickGrid"
    width: 640
    height: 720
    visible: true
    when: windowShown

    Component {
        id: layout
        QuickGrid {
            id: grid
            property bool mirrored: false
            LayoutMirroring.enabled: mirrored
            LayoutMirroring.childrenInherit: true
            width: (look.panelWidth - 24) * unit
            cell: Item {
                objectName: "cell-" + parent.slotIndex
                implicitHeight: 40 * grid.unit
            }
        }
    }
    IslandLook { id: style; key: "classic" }

    function test_rows_data() {
        const data = []
        for (const key of ["classic","one","hyper","win10","win11"])
            for (const size of ["compact","normal","large"])
                for (const scale of [.6,1,1.5])
                    for (const rtl of [false,true])
                        data.push({tag:[key,size,scale,rtl].join("-"),key,size,scale,rtl})
        return data
    }

    function test_rows(data) {
        style.key = data.key
        const grid = createTemporaryObject(layout, test, {
            look: style, density: data.size, unit: data.scale, mirrored: data.rtl, tiles: []
        })
        verify(grid)
        // Grow and shrink a single live layout, including transitions between
        // the mobile header pair and a single row of three.
        for (const count of [1,2,3,4,5,6,7,8,9,11,3,1,0]) {
            grid.tiles = Array.from({length:count}, (_, i) => String(i))
            verify(waitForRendering(grid, 1000))
            const heroes = style.mobile && count !== 3 ? Math.min(2,count) : 0
            const limit = style.win11 ? 3 : style.classic && data.size === "large" && count > 3 ? 2 : 4
            const gap = data.scale * style.tileGap
            let lastY = -1
            for (let i = 0; i < count;) {
                const n = i < heroes ? heroes : Math.min(count-i,limit)
                const pad = style.one && i >= heroes ? 10*data.scale : 0
                const width = (grid.width - 2*pad - (n-1)*gap)/n
                let y = -1
                for (let j=0; j<n; ++j) {
                    const cell = findChild(grid,"cell-"+(i+j))
                    verify(cell !== null)
                    const pos = cell.mapToItem(grid,0,0)
                    const column = data.rtl ? n-1-j : j
                    fuzzyCompare(cell.width,width,.01)
                    fuzzyCompare(pos.x,pad+column*(width+gap),.01)
                    if (!j) y = pos.y
                    fuzzyCompare(pos.y,y,.01)
                }
                verify(y > lastY)
                lastY = y
                i += n
            }
            if (!count) compare(grid.implicitHeight,0)
        }
    }
}
