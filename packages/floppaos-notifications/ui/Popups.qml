// SPDX-License-Identifier: GPL-3.0-or-later
// What is on the screen right now, above each other. The one that matters most is next to the edge
import QtQuick

Item {
    id: popups
    required property var core
    required property var menus
    required property Look look
    property bool upper: false           // at the upper edge of the screen
    property real room: 1000            // no higher than this; what does not fit waits, and its time has not begun
    property var windowOf: e => false
    readonly property real gap: look.u * 0.5
    // Wayland ends the whole taskbar when a window without any height is shown: there is always at least a line, and nothing to show until it is known how high
    readonly property bool some: here.list.count > 0 && stack.implicitHeight >= look.u
    readonly property bool over: (core.popups ?? []).some(n => n.over)      // also over a fullscreen window
    property bool typing: false
    property double now: Date.now()
    signal showWindow(var note)
    signal wantsKeys()
    implicitWidth: look.u * 20
    implicitHeight: Math.max(look.u, stack.implicitHeight)

    Rows { id: here }
    function take() {
        here.take((core.popups ?? []).map(n => Object.assign({ key: n.k }, n)))
        if (!(core.popups ?? []).length) typing = false
        fit.restart()
    }
    Component.onCompleted: take()
    Connections { target: popups.core; function onPopupsChanged() { popups.take() } }
    Timer { interval: 60000; repeat: true; running: popups.some; onTriggered: popups.now = Date.now() }

    // tells the core which can be seen, so that the time of those begins
    property string said
    function tell() {
        const l = []
        for (let i = 0; i < cards.count; i++) { const c = cards.itemAt(i); if (c && c.fits) l.push(c.key) }
        const t = JSON.stringify(l)
        if (t !== said) { said = t; core.tell(["shown", l]) }
    }
    Timer { id: fit; interval: 0; onTriggered: popups.tell() }
    onRoomChanged: fit.restart()
    Connections { target: popups.core; ignoreUnknownSignals: true; function onStateChanged() { if (!popups.core.ready) popups.said = "" } }

    Item {
        id: stack
        width: popups.width
        implicitHeight: { cards.turn; let h = 0; for (let i = 0; i < cards.count; i++) { const c = cards.itemAt(i); if (c && c.fits) h = Math.max(h, c.end) } return h }
        height: implicitHeight
        Repeater {
            id: cards
            model: here.list
            property int turn: 0        // the others are only counted once they are there
            onItemAdded: { turn++; fit.restart() }
            onItemRemoved: { turn++; fit.restart() }
            Card {
                id: card
                required property int index
                required property string key
                // how far from the edge
                readonly property real start: { cards.turn; let y = 0; for (let i = 0; i < index; i++) { const c = cards.itemAt(i); if (c) y += c.implicitHeight + popups.gap } return y }
                readonly property real end: start + implicitHeight
                readonly property bool fits: index === 0 || end <= popups.room
                onFitsChanged: fit.restart()
                visible: fits
                width: stack.width
                height: implicitHeight
                y: popups.upper ? start : stack.height - end
                core: popups.core; menus: popups.menus; look: popups.look
                one: here.by[key] ?? ({})
                window: popups.windowOf(one.entry ?? "")
                line: popups.core.state?.line !== false
                calm: popups.over && !!popups.core.state?.dnd?.fullscreen
                now: popups.now
                onShowWindow: { popups.showWindow(one); if (!one.resident) core.tell(["dismiss", key]) }
                onWantsKeys: { popups.typing = true; popups.wantsKeys() }
                onAnswersChanged: if (!answers) popups.typing = false
            }
        }
    }
}
