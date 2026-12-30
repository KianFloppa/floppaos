// SPDX-License-Identifier: GPL-3.0-or-later
// A light box behind the sign of the tray under the mouse, as on the rest of the taskbar: KDE's tray has none. It belongs to no sign, so it
// is made here, by one that is always there. When KDE builds its tray another way, there is just no box
import QtQuick
import org.kde.kirigami as Kirigami
import org.kde.ksvg as KSvg
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

QtObject {
    id: hover
    required property Item sign
    property Item grid: null        // the signs
    property var state: null        // which one is open
    property var made: null
    readonly property string picture: Plasmoid.location === PlasmaCore.Types.LeftEdge ? "west-active-tab" : Plasmoid.location === PlasmaCore.Types.RightEdge ? "east-active-tab" : "south-active-tab"
    // the sign is put into the tray a moment after it was made
    property Connections later: Connections {
        target: hover.sign
        function onParentChanged() { Qt.callLater(hover.find) }
        function onVisibleChanged() { Qt.callLater(hover.find) }
    }
    Component.onCompleted: Qt.callLater(find)
    Component.onDestruction: made?.destroy()

    function find() {
        if (made) return
        let at = sign.parent
        while (at && !(at instanceof GridView)) at = at.parent
        const under = at?.parent?.parent
        // the tray itself, not its list of hidden signs
        if (!under || typeof at.itemSize !== "number") return
        grid = at
        while (at && !at.systemTrayState) at = at.parent
        state = at?.systemTrayState ?? null
        // on a taskbar at the top KDE takes the picture of a tab for an open sign: here it is the same box on every edge
        const open = Array.from(under.children).concat(Array.from(at?.children ?? [])).find(c => c.imagePath === "widgets/tabbar" && c.changeHighlightedItem)
        if (open) open.prefix = Qt.binding(() => hover.picture)
        made = box.createObject(under)
    }

    property Component box: Component {
        KSvg.FrameSvgItem {
            id: light
            readonly property Item over: {
                if (!mouse.hovered) return null
                const p = hover.grid.mapFromItem(parent, mouse.point.position.x, mouse.point.position.y)
                return hover.grid.itemAt(p.x + hover.grid.contentX, p.y + hover.grid.contentY)
            }
            property Item last: null
            onOverChanged: if (over) last = over
            readonly property point at: last ? parent.mapFromItem(last, 0, 0) : Qt.point(0, 0)
            // the same size as Plasma's box for an open one, which goes to the edges when the signs stand in one row
            readonly property var edges: {
                let i = parent
                while (i && !i.isAppletContainer) i = i.parent
                return i && hover.state && hover.grid.rowsOrColumns === 1 ? ["left", "top", "right", "bottom"].map(e => i.getMargins(e, true)) : [0, 0, 0, 0]
            }
            z: -1
            x: at.x - edges[0]; y: at.y - edges[1]
            width: (last?.width ?? 0) + edges[0] + edges[2]; height: (last?.height ?? 0) + edges[1] + edges[3]
            imagePath: "widgets/tabbar"
            prefix: hover.picture
            // the open one has its box already
            opacity: over && !(hover.state?.expanded && hover.state.activeApplet?.parent?.container === over.item) ? 0.6 : 0
            visible: opacity > 0
            Behavior on opacity { NumberAnimation { duration: Kirigami.Units.shortDuration } }
            HoverHandler { id: mouse; parent: light.parent }
        }
    }
}
