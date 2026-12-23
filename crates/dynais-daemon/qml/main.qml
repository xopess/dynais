import QtQuick
import QtQuick.Window
import org.kde.layershell 1.0 as LayerShell

IslandWindow {
    id: root
    LayerShell.Window.anchors: LayerShell.Window.AnchorTop
    LayerShell.Window.layer: LayerShell.Window.LayerOverlay
    LayerShell.Window.exclusionZone: -1
    LayerShell.Window.keyboardInteractivity: (Bridge.fullscreenActive || root.gamePointerGrabbed)
        ? LayerShell.Window.KeyboardInteractivityNone
        : ((Bridge.searchFocusAllowed || root.mode === "sudo_prompt")
            ? LayerShell.Window.KeyboardInteractivityExclusive
            : ((root.mode === "control_center" || root.isSearching) ? LayerShell.Window.KeyboardInteractivityOnDemand : LayerShell.Window.KeyboardInteractivityNone))
    LayerShell.Window.scope: "dock"
}
