// SPDX-License-Identifier: GPL-3.0-or-later
// The apps next to each other (or below each other at the side of the screen). Knows where everything stands and what a click means
import QtQuick

Item {
    id: bar
    required property Tasks tasks
    required property Look look
    property string edge: "bottom"      // where the taskbar is: bottom, top, left, right
    readonly property bool upright: edge === "left" || edge === "right"
    // the settings
    property bool names: false
    property int room: 1                // space between the icons, 0 to 3
    property int widest: 1              // of a tile with a name: 0 narrow, 1, 2 wide
    property int lines: 0
    property int rows: 1
    property bool alwaysRows: false
    property bool backwards: false      // from the other end
    property bool showSound: true
    property bool earWorks: true
    property bool hoverLight: true
    property int wheelDoes: 0           // 1 all windows, 2 those of the app, 3 how loud
    property bool wheelSkips: true
    property int middleDoes: 2          // 1 close, 2 new window, 3 minimize, 4 grouped or not, 5 to this desktop
    property int groupDoes: 1           // several windows: 0 the next one, 1 previews, 2 all side by side, 3 a list
    property bool againMinimizes: true
    readonly property bool still: tasks.still

    property Tile previewed: null       // set by whoever shows the preview
    property bool dragging: false
    property bool byKey: false          // the keyboard is used: show where it is
    signal menuWanted(Tile tile, string window)
    signal previewWanted(Tile tile, bool now)
    signal previewUnwanted(Tile tile)
    signal previewOver()                // at once
    signal splitWanted(Tile tile)

    // sizes
    readonly property real deep: upright ? width : height        // across the taskbar
    readonly property int strips: alwaysRows ? Math.max(1, rows) : wanted
    property int wanted: 1
    readonly property real strip: Math.floor(deep / Math.max(1, strips))
    readonly property real inset: upright && names ? 3 : strip > 34 ? Math.max(2, Math.round(strip * 0.075)) : 1
    readonly property int iconSize: { const n = Math.min(Math.round(strip * 0.56), upright && names ? look.u * 2 : 256); return Math.max(14, n - n % 2) }
    readonly property bool wide: names && (!upright || width > look.u * 7)
    readonly property real cell: Math.round(strip * (1 + 0.3 * room))       // one icon, as it should be: as wide as in KDE's with FloppaOS's look
    readonly property real most: look.u * [8, 12, 18][Math.max(0, Math.min(2, widest))]
    property real length: 0             // how long all of them are, as they should be
    readonly property int fitting: Math.floor((upright ? height / cell : width / (look.u * 7)) * Math.max(1, strips))    // so many windows fit with their names
    property var places: []
    property var longs: []              // how long each one is along the taskbar
    property int filled: 0

    function again() { Qt.callLater(arrange) }
    onDeepChanged: again()
    onWidthChanged: again()
    onHeightChanged: again()
    onCellChanged: again()
    onMostChanged: again()
    onWideChanged: again()
    onRowsChanged: again()
    onAlwaysRowsChanged: again()
    onBackwardsChanged: again()
    Connections {
        target: bar.tasks
        function onRowsInserted() { bar.again() }
        function onRowsRemoved() { bar.again() }
        function onRowsMoved() { bar.again() }
        function onDataChanged() { if (bar.wide && bar.nameds() !== bar.filled) bar.again() }
        function onHandMoved(at) { const t = bar.loose; if (t) { const p = t.mapFromItem(null, at.x, at.y); bar.drag(t, p.x, p.y) } }
        function onHandOpened() { if (bar.loose) bar.dropped(bar.loose) }
        function onHandShaken() { if (bar.loose) bar.giveBack(bar.loose) }
        function onPressed(row) { const t = list.itemAt(row); if (t) bar.press(t, Qt.LeftButton, 0) }
    }
    function nameds() { let n = 0; for (let i = 0; i < list.count; ++i) if (list.itemAt(i)?.named) ++n; return n }

    function arrange() {
        const n = list.count, along = upright ? height : width
        if (n === 0 || deep <= 0) { length = 0; return }
        filled = wide ? nameds() : 0
        const tall = upright ? Math.min(strip, cell + (names ? 0 : 4)) : 0
        const size = t => upright ? (wide ? Math.max(iconSize + 2 * inset + 4, look.u * 1.9) : cell) : wide && t.named ? most : cell
        let sum = 0
        for (let i = 0; i < n; ++i) sum += size(list.itemAt(i))
        // a second row only when one is full
        if (!alwaysRows) {
            let s = 1
            while (s < rows && sum / s > along && Math.floor(deep / (s + 1)) >= 22) ++s
            if (s !== wanted) { wanted = s; again(); return }
        }
        length = Math.ceil(sum / strips)
        // too many: first the names get shorter, then everything gets closer
        const fixed = wide && !upright ? (n - filled) * cell : 0
        const room = Math.max(1, along * strips - (strips > 1 ? cell : 0))
        const named = wide && !upright ? Math.min(most, Math.max(cell, (room - fixed) / Math.max(1, filled))) : 0
        const all = wide && !upright ? fixed + filled * named : sum
        const squeeze = Math.min(1, room / all)
        const out = [], ls = []
        let a = 0, s = 0
        for (let i = 0; i < n; ++i) {
            const t = list.itemAt(i)
            const l = Math.max(8, (wide && !upright && t.named ? named : size(t)) * squeeze)
            ls.push(l)
            if (a > 0 && a + l > along + 1 && s < strips - 1) { a = 0; ++s }
            const from = Math.round(a), to = Math.round(a + l), at = backwards ? along - to : from
            out.push(upright ? { x: s * strip, y: at, w: strip, h: to - from } : { x: at, y: s * strip, w: to - from, h: strip })
            a += l
        }
        for (let i = 0; i < n; ++i) {
            const t = list.itemAt(i), p = out[i]
            // the one in the hand gets another place, but stays where it is seen
            if (t.dragged) t.off = Qt.point(t.off.x + t.x - p.x, t.off.y + t.y - p.y)
            t.width = p.w; t.height = p.h; t.x = p.x; t.y = p.y
            if (!t.placed) Qt.callLater(() => { if (t) t.placed = true })
        }
        places = out; longs = ls
        told.restart()
    }
    // when everything stands still, KWin learns where a window goes when it is minimized
    Timer { id: told; interval: 350; onTriggered: { for (let i = 0; i < list.count; ++i) { const t = list.itemAt(i); if (t?.open) bar.tasks.place(i, t) } } }
    function placeAgain() { told.restart() }

    Repeater {
        id: list
        model: bar.tasks
        readonly property Bar owner: bar
        delegate: Tile { bar: list.owner; onOpenChanged: if (open) bar.placeAgain() }
    }
    function tileAt(row) { return list.itemAt(row) }

    // ---- what happens

    function entered(t) { byKey = false; if (!dragging && !calm.running) previewWanted(t, false) }
    // one was just let go: the tiles glide along under the mouse, nobody asked for a preview
    Timer { id: calm; interval: 400 }
    function exited(t) { previewUnwanted(t) }
    function touched(t) { byKey = false; previewOver() }

    function press(t, button, keys) {
        const row = t.index
        if (button === Qt.MiddleButton) { middle(t); return }
        if (button === Qt.BackButton || button === Qt.ForwardButton) { tasks.step(row, button === Qt.BackButton ? -1 : 1, false); return }
        if (button !== Qt.LeftButton) return
        previewOver()
        if (keys & Qt.ShiftModifier || t.open === 0) { if (t.open || !t.starting) tasks.launch(row); return }
        if (t.open === 1) { tasks.tell([againMinimizes ? "toggle" : "activate", t.windows[0].id]); return }
        // several windows. With Ctrl always the next one
        if (groupDoes === 0 || keys & Qt.ControlModifier) tasks.tell(["activate", tasks.window(row, true)])
        else if (groupDoes !== 2 || !tasks.showWindows(row)) previewWanted(t, true)
    }
    function middle(t) {
        const row = t.index
        if (middleDoes === 1) tasks.tellAll(row, "close")
        else if (middleDoes === 2) tasks.launch(row)
        else if (middleDoes === 3 && t.open) tasks.tellAll(row, t.minimized ? "activate" : "minimize")
        else if (middleDoes === 4) splitWanted(t)
        else if (middleDoes === 5 && t.open) tasks.tellAll(row, "desktop", [tasks.desktop])
    }

    property int turned: 0
    function wheel(t, by) {
        if (wheelDoes === 0) return false
        if (dragging) return true
        turned += by
        const steps = Math.trunc(turned / 120)
        if (steps === 0) return true
        turned -= steps * 120
        if (wheelDoes === 3) louder(t, steps * 5)
        else tasks.step(wheelDoes === 2 ? t.index : -1, -steps, wheelSkips)
        return true
    }
    function louder(t, by) { for (const w of t.windows) if (heard(w)) tasks.tell(["volume", w.id, by]) }
    function heard(w) { return !!w.sound || !!w.muted || w.volume !== undefined }
    function mute(t) { const on = t.sound !== 2; for (const w of t.windows) if (heard(w)) tasks.tell(["mute", w.id, on]) }

    // Moving one with the mouse: hold, drag again and again, then dropped or given back (Esc, the right button, carried away)
    property string carried: ""         // this app is on its way out of the taskbar, as a file
    property bool stays: false          // it has no file that could be carried
    function drag(t, x, y) {
        const p = t.mapToItem(bar, x, y)
        if (!t.dragged) {
            dragging = true; stays = false; previewOver(); tasks.hold(); t.forceActiveFocus(); byKey = false
            t.dragged = true
            const q = places[t.index]
            if (q) { t.x = q.x; t.y = q.y }     // it can still be on its way from the last time
        }
        // Far away from the taskbar: the app itself is carried (to the desktop, into a folder). In a hurry the mouse easily leaves the taskbar by its height
        if (!stays && (upright ? Math.max(-p.x, p.x - width) : Math.max(-p.y, p.y - height)) > Math.max(strip * 2.5, 120)) {
            const url = tasks.file(t.index).toString()
            if (url !== "") { giveBack(t); carry(t, url); return }
            stays = true
        }
        if (!tasks.movable || t.index >= longs.length) return
        // where it is seen: at the mouse, but not further than the taskbar goes
        const dots = Screen.devicePixelRatio, sharp = v => Math.round(v * dots) / dots
        const room = (upright ? height : width) - longs[t.index]
        const at = Math.max(0, Math.min(room, upright ? p.y - t.hold.y : p.x - t.hold.x)), across = strips > 1 ? (upright ? p.x - t.hold.x : p.y - t.hold.y) : 0
        // it belongs to the place that is the nearest to that. Nothing else counts, neither how fast the mouse is nor where it came from
        const far = k => { const s = spot(t.index, k); return Math.abs(s.along - at) + Math.abs(s.strip * strip - across) }
        let to = t.index, least = far(to) - 0.5
        for (let k = 0; k < longs.length; ++k) { const f = far(k); if (f < least) { least = f; to = k } }
        if (to !== t.index) { tasks.move(t.index, to); arrange() }
        t.off = Qt.point(sharp(upright ? across : at) - t.x, sharp(upright ? at : across) - t.y)
    }
    // where the tile "from" stands when it is number "k"
    function spot(from, k) {
        const along = upright ? height : width, own = longs[from]
        let a = 0, s = 0
        for (let i = 0; i <= k; ++i) {
            const l = i === k ? own : longs[i < from ? i : i + 1]
            if (a > 0 && a + l > along + 1 && s < strips - 1) { a = 0; ++s }
            if (i < k) a += l
        }
        return { along: backwards ? along - a - own : a, strip: s }
    }
    property Tile loose: null           // dragged, but without the mouse (Tasks::holdOn)
    function canceled(t) {
        if (!t.dragged) return
        if (tasks.holdOn()) { loose = t; stays = true } else dropped(t)
    }
    function dropped(t) { put(t); tasks.moved(); arrange() }
    function giveBack(t) { put(t); t.spent = true; tasks.unmoved(); arrange() }
    // out of the hand: it glides from where it is seen
    function put(t) {
        const x = t.x + t.off.x, y = t.y + t.off.y
        t.off = Qt.point(0, 0); t.x = x; t.y = y
        t.dragged = false
        loose = null
        dragging = false
        calm.restart()
    }
    function carry(t, url) {
        t.grabToImage(r => {
            if (!t || !t.held) return   // let go meanwhile
            carried = t.key
            t.Drag.imageSource = r.url
            t.Drag.mimeData = { "text/uri-list": url + "\r\n", "text/x-orgkdeplasmataskmanager_taskurl": url }
            t.Drag.active = true       // with Drag.Automatic this is what starts it, and it ends by itself
        })
    }
    // it came back to the taskbar: it only gets another place
    function cameBack(t) {
        for (let i = 0; i < list.count; ++i) if (list.itemAt(i).key === carried) { tasks.move(i, t.index); tasks.moved(); break }
        carried = ""
    }
    function dropFiles(t, urls) {
        if (tasks.pinUrls(urls, t.index)) return true
        tasks.launch(t.index, urls)
        return true
    }
    function dragHeld(t) { if (t.open === 1) tasks.tell(["activate", t.windows[0].id]); else if (t.open > 1) previewWanted(t, true) }

    function keyOn(t, e) {
        if (dragging) { if (e.key === Qt.Key_Escape && t.dragged) giveBack(t); e.accepted = true; return }
        const next = upright ? Qt.Key_Down : Qt.Key_Right, back = upright ? Qt.Key_Up : Qt.Key_Left
        byKey = true
        if (e.key === next || e.key === back) {
            const o = list.itemAt(t.index + ((e.key === next) !== backwards ? 1 : -1))
            if (o && e.modifiers & Qt.ControlModifier && e.modifiers & Qt.ShiftModifier) { tasks.move(t.index, o.index); tasks.moved() }
            else if (o) o.forceActiveFocus()
        }
        else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) press(t, Qt.LeftButton, e.modifiers)
        else if (e.key === Qt.Key_Menu || e.key === Qt.Key_F10 && e.modifiers & Qt.ShiftModifier) menuWanted(t, "")
        else return
        e.accepted = true
    }
}
