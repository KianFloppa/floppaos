// SPDX-License-Identifier: GPL-3.0-or-later
// Hears what plays: from the core of the media player in the taskbar (package floppaos-player), the same one, no second program.
// In a file of its own: without that package there is just no song
import QtQuick
import org.floppaos.player

Item {
    id: listen
    property bool running: true         // false: covered. Then nothing is counted, no cover is loaded and nothing is drawn
    property bool game: false
    property real steps: 300            // how fine the line is: one step for each point on the screen is enough
    property var song: null
    property real at: 0
    readonly property var now: player.state.now ?? null
    Player { id: player; watch: listen.running }
    function take() {
        if (!running) return
        const n = now && now.there ? now : null
        const s = n ? { title: n.title, artist: n.artist, name: n.name, cover: n.cover ?? null, length: n.length, playing: n.status === "playing" } : null
        // the same again: nothing to draw
        if (JSON.stringify(s) !== JSON.stringify(song)) song = s
        tick()
    }
    function tick() { at = now ? player.position(now.length ?? 0, now.status === "playing" ? now.rate ?? 1 : 0) : 0 }
    onRunningChanged: take()
    Component.onCompleted: take()
    Connections { target: player; function onStateChanged() { listen.take() } }
    Timer {
        running: listen.running && listen.song !== null && listen.song.playing && listen.song.length > 0
        // during a game on the other screen the line only moves now and then
        interval: Math.max(listen.game ? 10000 : 1000, listen.song ? listen.song.length / listen.steps : 1000)
        repeat: true
        onTriggered: listen.tick()
    }
}
