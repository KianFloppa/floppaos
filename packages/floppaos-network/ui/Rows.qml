// SPDX-License-Identifier: GPL-3.0-or-later
// A list that stays the same list: what is new comes in, what is gone goes out, everything else stays where it is and only changes its words.
// While "hold" is on (the mouse is over it) nothing moves: what is new waits at the end, what is gone stays and is called so.
import QtQuick

QtObject {
    id: rows
    property ListModel list: ListModel { }  // only "key"
    property var by: ({})                   // key: what the core says about it
    property var fresh: []
    property var elsewhere: []              // keys that are shown in another list now: they leave at once
    property bool hold: false
    onHoldChanged: if (!hold) merge()

    function take(l, other) {
        fresh = l ?? []
        elsewhere = other ?? []
        merge()
    }
    function find(key) {
        for (let i = 0; i < list.count; i++) if (list.get(i).key === key) return i
        return -1
    }
    function merge() {
        const next = {}, order = []
        for (const n of fresh) {
            if (!n.key || n.key in next || elsewhere.includes(n.key)) continue
            const old = by[n.key]
            next[n.key] = old && JSON.stringify(old) === JSON.stringify(n) ? old : n
            order.push(n.key)
        }
        for (let i = list.count - 1; i >= 0; i--) {
            const k = list.get(i).key
            if (k in next) continue
            if (hold && by[k] && !elsewhere.includes(k)) next[k] = Object.assign({}, by[k], { gone: true })
            else list.remove(i)
        }
        by = next
        order.forEach((k, i) => {
            const at = find(k)
            if (at < 0) { if (hold) list.append({ key: k }); else list.insert(Math.min(i, list.count), { key: k }) }
            else if (!hold && at !== i) list.move(at, i, 1)
        })
    }
}
