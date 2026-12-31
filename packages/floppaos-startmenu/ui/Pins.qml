// SPDX-License-Identifier: GPL-3.0-or-later
// The pinned apps. They can be dragged to another place; the others make room meanwhile
import QtQuick
import QtQuick.Controls as QQC2

Flickable {
    id: pins
    required property Look look
    property var list: []
    property int columns: 6
    property int current: -1
    readonly property real cellWidth: Math.floor(width / columns)
    readonly property real cellHeight: Math.round(look.u * 4.6)
    property int from: -1       // the one that is dragged, and where it would go
    property int to: -1
    signal opened(var what)
    signal menuWanted(Item item, var what)
    signal moved(string id, int place)
    signal over(point at)
    contentHeight: Math.ceil(list.length / columns) * cellHeight
    clip: contentHeight > height
    boundsBehavior: Flickable.StopAtBounds
    interactive: contentHeight > height
    QQC2.ScrollBar.vertical: QQC2.ScrollBar { policy: pins.interactive ? QQC2.ScrollBar.AsNeeded : QQC2.ScrollBar.AlwaysOff }
    onCurrentChanged: if (current >= 0) { const y = Math.floor(current / columns) * cellHeight; if (y < contentY) contentY = y; else if (y + cellHeight > contentY + height) contentY = y + cellHeight - height }

    Repeater {
        model: pins.list
        App {
            id: app
            required property int index
            required property var modelData
            // the place in the row while another one is dragged past it
            readonly property int place: pins.from < 0 || index === pins.from ? index : index > pins.from && index <= pins.to ? index - 1 : index < pins.from && index >= pins.to ? index + 1 : index
            look: pins.look
            what: modelData
            tile: true
            moves: pins.list.length > 1
            lifted: pins.from === index
            current: pins.current === index
            width: pins.cellWidth; height: pins.cellHeight
            x: (place % pins.columns) * pins.cellWidth
            y: Math.floor(place / pins.columns) * pins.cellHeight
            Behavior on x { enabled: pins.from >= 0 && !app.lifted; NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
            Behavior on y { enabled: pins.from >= 0 && !app.lifted; NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
            onOpened: pins.opened(what)
            onMenu: pins.menuWanted(app, what)
            onOver: at => pins.over(at)
            onDragged: (px, py) => {
                pins.from = index
                x = px; y = py
                const c = Math.max(0, Math.min(pins.columns - 1, Math.round(px / pins.cellWidth))), r = Math.max(0, Math.round(py / pins.cellHeight))
                pins.to = Math.min(pins.list.length - 1, r * pins.columns + c)
            }
            onDropped: { const t = pins.to; x = Qt.binding(() => (place % pins.columns) * pins.cellWidth); y = Qt.binding(() => Math.floor(place / pins.columns) * pins.cellHeight); pins.from = pins.to = -1; if (t !== index && t >= 0) pins.moved(what.id, t) }
        }
    }
}
