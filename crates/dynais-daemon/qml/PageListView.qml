import QtQuick
import QtQuick.Window

ListView {
    required property var hostWindow
    id: viewRoot
    required property string scrollKey
    Component.onCompleted: {
        forceLayout();
        const offset = hostWindow.pageScrollOffsets[scrollKey] || 0;
        contentY = originY + Math.min(offset, Math.max(0, contentHeight - height));
    }
    Component.onDestruction: hostWindow.pageScrollOffsets[scrollKey] = Math.max(0, contentY - originY)
}
