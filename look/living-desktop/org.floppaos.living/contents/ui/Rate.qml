// How fast a counter of bytes grows, from the counter itself and the real time between readings. KDE's own speed sensor takes
// it for granted that exactly one second passed, so it jumps between nothing and twice the truth. SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick

QtObject {
    id: rate
    property var sensor                 // its value: all bytes since the start
    property bool running: true
    property bool ready: false
    property real value: 0              // bytes a second, over the last few seconds
    property int span: 5000
    property var seen: []
    function add(at, total) {
        const last = seen[seen.length - 1]
        if (!(total > 0)) return
        // a cable pulled, a new network, or back from a pause: start again
        if (last && (total < last[1] || at - last[0] > 3 * span)) { seen = []; ready = false }
        const list = seen.concat([[at, total]])
        while (list.length > 2 && at - list[1][0] >= span) list.shift()
        seen = list
        const time = at - list[0][0]
        if (time < 1500) return
        value = (total - list[0][1]) * 1000 / time
        ready = true
    }
    onRunningChanged: { seen = []; ready = false }
    readonly property var change: Connections {
        target: rate.sensor ?? null
        function onValueChanged() { if (rate.running) rate.add(Date.now(), Number(rate.sensor.value)) }
    }
    // no change means no signal, and that is a speed of nothing
    readonly property var quiet: Timer {
        interval: 2500; repeat: true; running: rate.running && !!rate.sensor
        onTriggered: {
            const last = rate.seen[rate.seen.length - 1], now = Date.now()
            if (last && now - last[0] > 2400) rate.add(now, Number(rate.sensor.value))
        }
    }
}
