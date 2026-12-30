// SPDX-License-Identifier: GPL-3.0-or-later
// The light box behind a sign of the tray: the one under the mouse (KDE's tray has none for it) and the open one. KDE puts its box for a
// hidden sign that is open around the whole tray, so ours takes its place, and then stands behind the arrow only. The boxes belong to no
// sign, so they are made here, by one that is always there. When KDE builds its tray another way, everything stays as KDE does it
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
    property Item arrow: null       // the hidden ones are behind it
    property var made: []
    readonly property string picture: Plasmoid.location === PlasmaCore.Types.LeftEdge ? "west-active-tab" : Plasmoid.location === PlasmaCore.Types.RightEdge ? "east-active-tab" : "south-active-tab"
    // the sign is put into the tray a moment after it was made
    property Connections later: Connections {
        target: hover.sign
        function onParentChanged() { Qt.callLater(hover.find) }
        function onVisibleChanged() { Qt.callLater(hover.find) }
    }
    Component.onCompleted: Qt.callLater(find)
    Component.onDestruction: made.forEach(b => b?.destroy?.())

    function find() {
        if (made.length) return
        let at = sign.parent
        while (at && !(at instanceof GridView)) at = at.parent
        const under = at?.parent?.parent
        // the tray itself, not its list of hidden signs
        if (!under || typeof at.itemSize !== "number") return
        grid = at
        while (at && !at.systemTrayState) at = at.parent
        state = at?.systemTrayState ?? null
        const parts = i => Array.from(i?.children ?? [])
        arrow = parts(grid.parent).find(c => c !== grid && typeof c.iconSize === "number" && c.wasExpanded !== undefined) ?? null
        const open = parts(under).concat(parts(at)).find(c => c.imagePath === "widgets/tabbar" && c.changeHighlightedItem)
        made = [box.createObject(under)]
        if (state && open && arrow) {
            open.visible = false
            made.push(box.createObject(under, { opened: true }))
        }
    }

    property Component box: Component {
        KSvg.FrameSvgItem {
            id: light
            property bool opened: false     // not the one under the mouse, the one that is open
            readonly property var active: hover.state?.expanded ? hover.state.activeApplet?.parent ?? null : null
            readonly property Item over: {
                if (opened) return !hover.state.expanded ? null : active?.inVisibleLayout ? active.container : hover.arrow
                if (!mouse.hovered) return null
                const p = hover.grid.mapFromItem(parent, mouse.point.position.x, mouse.point.position.y)
                return hover.grid.itemAt(p.x + hover.grid.contentX, p.y + hover.grid.contentY)
            }
            property Item last: null
            onOverChanged: if (over) last = over
            // the sizes are only named so that it moves along with them
            readonly property point at: last ? (parent.width, parent.height, last.x, last.y, parent.mapFromItem(last, 0, 0)) : Qt.point(0, 0)
            // the same size as Plasma's own box, which goes to the edges when the signs stand in one row
            readonly property var edges: {
                let i = parent
                while (i && !i.isAppletContainer) i = i.parent
                return i && hover.state && (hover.grid.rowsOrColumns === 1 || last === hover.arrow) ? ["left", "top", "right", "bottom"].map(e => i.getMargins(e, true)) : [0, 0, 0, 0]
            }
            z: -1
            x: at.x - edges[0]; y: at.y - edges[1]
            width: (last?.width ?? 0) + edges[0] + edges[2]; height: (last?.height ?? 0) + edges[1] + edges[3]
            imagePath: "widgets/tabbar"
            prefix: hover.picture
            // the open one has its box already
            opacity: !over ? 0 : opened ? 1 : active && active.inVisibleLayout && active.container === over.item ? 0 : 0.6
            visible: opacity > 0
            Behavior on opacity { NumberAnimation { duration: Kirigami.Units.shortDuration } }
            // from one open sign to the next it glides
            Behavior on x { enabled: light.opened && light.opacity === 1; NumberAnimation { duration: Kirigami.Units.longDuration; easing.type: Easing.InOutCubic } }
            Behavior on y { enabled: light.opened && light.opacity === 1; NumberAnimation { duration: Kirigami.Units.longDuration; easing.type: Easing.InOutCubic } }
            HoverHandler { id: mouse; enabled: !light.opened; parent: light.parent }
        }
    }
}
