// SPDX-License-Identifier: GPL-3.0-or-later
// All icons of one screen: the grid, the frame that selects, the keys
import QtQuick
import org.kde.kirigami as Kirigami

FocusScope {
    id: icons
    property var settings: ({})         // Plasma's settings of this desktop, with the names of KDE's
    property alias place: list.place
    property int screen: 0
    property string activity
    property string size                // "1920x1080": the places are kept for each
    property bool ready: true
    readonly property alias desk: list
    readonly property int iconSize: [22, 32, 48, 64, 96, 128, 256][settings.iconSize ?? 3] ?? 64
    readonly property int lines: Math.max(1, settings.textLines ?? 2)
    // KDE's numbers for: own order, name, size, type, date (its settings file says something else, its code does this)
    readonly property var orders: [-1, 0, 1, 6, 2]
    readonly property color textColor: settings.textColor || "white"
    readonly property bool mirrored: settings.alignment === 1
    readonly property bool tips: settings.toolTips === true
    readonly property bool inlineRename: settings.renameInline !== false
    readonly property int into: zone.over ? zone.into : -1
    // as many cells as KDE's desktop has with these settings, so the places of before fit
    readonly property int u: Kirigami.Units.gridUnit
    readonly property int cols: width < 50 ? 0 : Math.max(1, Math.floor(width / Math.max(iconSize + 2 * u + 2 * Kirigami.Units.smallSpacing, 16 * ((settings.labelWidth ?? 1) * 2 + 4))))
    readonly property int rows: height < 50 ? 0 : Math.max(1, Math.floor(height / (iconSize + u * lines + 3 * Kirigami.Units.smallSpacing)))
    readonly property real cellWidth: cols ? Math.floor(width / cols) : 1
    readonly property real cellHeight: rows ? Math.floor(height / rows) : 1
    property int current: -1            // for the keys
    property int anchor: -1             // where Shift begins
    property bool keys: false           // the keyboard is used: only then the current one has a frame
    readonly property real most: Math.max(0, desk.rows * cellHeight - height)
    readonly property real mostX: Math.max(0, desk.cols * cellWidth - width)
    onMostChanged: flow.y = -Math.min(-flow.y, most)
    clip: most > 0 || mostX > 0

    Desk {
        id: list
        want: !icons.ready || !icons.cols || !icons.rows ? ({}) : ({
            url: icons.settings.url ?? "desktop:/", screen: icons.screen, activity: icons.activity, size: icons.size, cols: icons.cols, rows: icons.rows, columns: icons.settings.arrangement === 1,
            sort: Math.max(0, icons.orders.indexOf(icons.settings.sortMode ?? 0)), desc: icons.settings.sortDesc === true, dirsFirst: icons.settings.sortDirsFirst !== false, hidden: icons.settings.showHiddenFiles === true,
            filter: icons.settings.filterMode ?? 0, pattern: icons.settings.filterPattern ?? "*",
            iconSize: icons.iconSize, sizeStep: icons.settings.iconSize ?? 3, previews: icons.settings.previews !== false, previewPlugins: icons.settings.previewPlugins ?? [], locked: icons.settings.locked === true, scale: Screen.devicePixelRatio })
        onSetting: (key, value) => icons.settings[key] = key === "sortMode" ? icons.orders[value] : value
        onRenameWanted: n => { const i = all.itemAt(n); if (i) i.renames = true }
        onWrongChanged: if (wrong) gone.restart()
        onCountChanged: if (icons.current >= count) icons.current = -1
    }

    function cellAt(x, y) { return Qt.point(Math.max(0, Math.floor((mirrored ? width - x : x) / cellWidth)), Math.max(0, Math.floor((y - flow.y) / cellHeight))) }
    function touch(n) { forceActiveFocus(); current = n; anchor = n; keys = false }
    function rect(a, b) { return Qt.rect(Math.min(a.x, b.x), Math.min(a.y, b.y), Math.abs(a.x - b.x), Math.abs(a.y - b.y)) }
    // everything between two icons, as a block of cells
    function reach(n) {
        const a = all.itemAt(anchor < 0 ? n : anchor), b = all.itemAt(n), l = []
        if (!a || !b) return
        for (let i = 0; i < all.count; i++) {
            const c = all.itemAt(i)
            if (c.col >= Math.min(a.col, b.col) && c.col <= Math.max(a.col, b.col) && c.row >= Math.min(a.row, b.row) && c.row <= Math.max(a.row, b.row)) l.push(i)
        }
        desk.select(l)
    }
    function go(dx, dy, shift) {
        keys = true
        const from = all.itemAt(current)
        let best = -1, near = 1e9
        if (mirrored) dx = -dx
        for (let i = 0; i < all.count; i++) {
            const c = all.itemAt(i), x = from ? c.col - from.col : c.col, y = from ? c.row - from.row : c.row
            const ahead = from ? x * dx + y * dy : 1, aside = from ? Math.abs(x * dy) + Math.abs(y * dx) : x + y
            if (ahead <= 0 || (from && i === current)) continue
            const d = from ? ahead + aside * 3 : aside
            if (d < near) { near = d; best = i }
        }
        if (best < 0) return
        current = best
        if (shift) reach(best); else { anchor = best; desk.select([best]) }
        const c = all.itemAt(best)
        if (c.y + flow.y < 0) flow.y = -c.y
        else if (c.y + c.height + flow.y > height) flow.y = height - c.y - c.height
    }
    property string typed
    Timer { id: forget; interval: 1200; onTriggered: icons.typed = "" }
    Keys.onPressed: e => {
        const ctrl = (e.modifiers & Qt.ControlModifier) !== 0, shift = (e.modifiers & Qt.ShiftModifier) !== 0, alt = (e.modifiers & (Qt.AltModifier | Qt.MetaModifier)) !== 0
        const at = current >= 0 && all.itemAt(current) ? Qt.point(all.itemAt(current).col, all.itemAt(current).row) : Qt.point(0, 0)
        e.accepted = true
        if (alt && e.key !== Qt.Key_Return && e.key !== Qt.Key_Enter) e.accepted = false
        else if (e.key === Qt.Key_Left) go(-1, 0, shift)
        else if (e.key === Qt.Key_Right) go(1, 0, shift)
        else if (e.key === Qt.Key_Up) go(0, -1, shift)
        else if (e.key === Qt.Key_Down) go(0, 1, shift)
        else if (e.key === Qt.Key_Home) { current = -1; go(1, 0, false) }
        else if ((e.key === Qt.Key_Return || e.key === Qt.Key_Enter) && desk.chosen) { if (alt) desk.properties(); else desk.open() }
        else if (e.key === Qt.Key_Space && ctrl && current >= 0) { keys = true; desk.toggle(current) }
        else if (e.key === Qt.Key_F2 && desk.chosen === 1) { for (let i = 0; i < all.count; i++) if (all.itemAt(i).selected) all.itemAt(i).renames = true }
        else if (e.key === Qt.Key_Delete && desk.chosen) { if (shift) desk.erase(); else desk.trash() }
        else if (e.key === Qt.Key_Escape) { desk.selectNone(); keys = false }
        else if (e.key === Qt.Key_F5) desk.again()
        else if (e.matches(StandardKey.SelectAll)) desk.selectAll()
        else if (e.matches(StandardKey.Copy)) desk.copy(false)
        else if (e.matches(StandardKey.Cut)) desk.copy(true)
        else if (e.matches(StandardKey.Paste)) desk.paste(at.x, at.y)
        else if (e.matches(StandardKey.Undo)) desk.undo()
        else if (settings.useTypeAhead && !ctrl && e.text.trim() !== "") {
            typed += e.text; forget.restart()
            const n = desk.find(typed, typed.length > 1 ? current : current + 1)
            if (n >= 0) { keys = true; current = n; anchor = n; desk.select([n]) }
        } else e.accepted = false      // Plasma opens the search with it
    }
    onActiveFocusChanged: if (!activeFocus) keys = false

    // the empty desktop: only the left button. The menu, the wheel and everything else belongs to Plasma
    MouseArea {
        id: ground
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton
        property point from
        property var before: []
        onPressed: m => {
            icons.touch(-1)
            from = Qt.point(m.x, m.y - flow.y)
            before = []
            if (m.modifiers & (Qt.ControlModifier | Qt.ShiftModifier)) { for (let i = 0; i < all.count; i++) if (all.itemAt(i).selected) before.push(i) }
            else desk.selectNone()
        }
        onPositionChanged: m => {
            const r = icons.rect(from, Qt.point(m.x, m.y - flow.y))
            if (!frame.visible && r.width + r.height < Application.styleHints.startDragDistance) return
            frame.x = r.x; frame.y = r.y; frame.width = r.width; frame.height = r.height; frame.visible = true
            const l = before.slice()
            for (let i = 0; i < all.count; i++) {
                const b = all.itemAt(i).body
                if (b.x < r.x + r.width && b.x + b.width > r.x && b.y < r.y + r.height && b.y + b.height > r.y) l.push(i)
            }
            desk.select(l)
        }
        onReleased: frame.visible = false
        onCanceled: frame.visible = false
    }
    // which cell the menu was opened on: a new folder goes there
    MouseArea { anchors.fill: parent; acceptedButtons: Qt.RightButton; onPressed: m => { icons.touch(-1); const c = icons.cellAt(m.x, m.y); desk.beforeMenu(c.x, c.y); m.accepted = false } }
    WheelHandler { enabled: icons.most > 0; onWheel: e => flow.y = -Math.max(0, Math.min(icons.most, -flow.y - e.angleDelta.y)) }

    Item {
        id: flow
        width: parent.width; height: parent.height
        Repeater { id: all; model: list; Spot { home: icons } }
        Rectangle { id: frame; visible: false; z: 3; color: Qt.alpha(Kirigami.Theme.highlightColor, 0.2); border.width: 1; border.color: Kirigami.Theme.highlightColor }
        // where it would land
        Rectangle { visible: zone.over && zone.into < 0; x: icons.mirrored ? icons.width - (zone.cell.x + 1) * width : zone.cell.x * width; y: zone.cell.y * height; width: icons.cellWidth; height: icons.cellHeight; radius: 6; color: Qt.rgba(1, 1, 1, 0.08); border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.35) }
    }
    DropZone { id: zone; anchors.fill: parent; desk: list; cellWidth: icons.cellWidth; cellHeight: icons.cellHeight; scrolled: -flow.y; mirrored: icons.mirrored; locked: icons.settings.locked === true }

    // what went wrong
    Rectangle {
        visible: desk.wrong !== ""
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: icons.u }
        width: Math.min(parent.width - 2 * icons.u, said.implicitWidth + 2 * icons.u); height: said.implicitHeight + icons.u
        radius: 8; color: "#101010"; border.width: 1; border.color: "#3a3a3a"
        Text { id: said; anchors.centerIn: parent; width: Math.min(implicitWidth, icons.width - 4 * icons.u); text: desk.wrong; textFormat: Text.PlainText; wrapMode: Text.Wrap; color: "#f2f2f2"; font: Kirigami.Theme.defaultFont }
        MouseArea { anchors.fill: parent; onClicked: desk.wrong = "" }
        Timer { id: gone; interval: 8000; onTriggered: desk.wrong = "" }
    }
}
