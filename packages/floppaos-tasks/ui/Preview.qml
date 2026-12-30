// SPDX-License-Identifier: GPL-3.0-or-later
// What opens over an app: its windows, what it plays, how loud it is. Everything in here exists only while it is open
import QtQuick
import QtQuick.Controls as QQC2

FocusScope {
    id: all
    required property Look look
    required property Tasks tasks
    property Tile tile: null
    property bool upright: false        // the taskbar is at the side: windows below each other
    property bool films: true
    property bool controls: true        // music and volume
    property bool lights: false         // the window under the mouse is shown alone on the screen
    property real widest: 1600          // room on the screen
    property real tallest: 900
    signal done()
    signal menuWanted(string window)

    readonly property var windows: tile?.windows ?? []
    readonly property int count: windows.length
    readonly property real u: look.u
    // more windows than fit with pictures: only their names
    readonly property real side: u * 12
    readonly property bool pictures: films && (upright ? count * side * 0.75 <= tallest : count * (side + u * 0.3) + u <= widest)
    readonly property bool below: upright || !pictures
    readonly property var loud: windows.filter(w => w.sound || w.muted || w.volume !== undefined)
    readonly property bool knows: loud.some(w => w.volume !== undefined)    // how loud it is

    implicitWidth: Math.ceil(box.width + u * 0.6)
    implicitHeight: Math.ceil(box.height + u * 0.6)

    Player { id: player; app: all.controls ? all.tile?.app ?? "" : ""; pids: all.controls ? all.windows.map(w => w.pid ?? 0) : [] }

    Column {
        id: box
        x: all.u * 0.3; y: all.u * 0.3
        width: Math.max(flick.width, extra.visible ? all.u * 11 : 0, name.visible ? name.implicitWidth : 0)
        spacing: all.u * 0.2

        // no window: only what it is
        Item {
            id: name
            visible: all.count === 0
            implicitWidth: Math.min(all.u * 18, words.implicitWidth + all.u * 1.2)
            width: parent.width
            height: visible ? all.u * 1.6 : 0
            QQC2.Label { id: words; anchors { left: parent.left; right: parent.right; margins: all.u * 0.5; verticalCenter: parent.verticalCenter } horizontalAlignment: Text.AlignHCenter; text: all.tile?.name ?? ""; textFormat: Text.PlainText; elide: Text.ElideRight; color: all.look.ink; font.pixelSize: all.u * 0.78 }
        }

        Flickable {
            id: flick
            visible: all.count > 0
            width: visible ? grid.width : 0
            height: visible ? Math.min(grid.height, all.tallest - (extra.visible ? extra.height : 0) - all.u) : 0
            contentHeight: grid.height
            clip: contentHeight > height
            interactive: contentHeight > height
            boundsBehavior: Flickable.StopAtBounds
            Grid {
                id: grid
                columns: all.below ? 1 : Math.max(1, all.count)
                spacing: all.u * 0.2
                Repeater {
                    model: all.count
                    Card {
                        required property int index
                        look: all.look
                        one: all.windows[index] ?? {}
                        icon: all.tile?.icon ?? ""
                        films: all.pictures
                        side: all.pictures ? all.side : all.u * 15
                        onChosen: { all.tasks.tell(["activate", one.id]); all.done() }
                        onUnwanted: { all.tasks.tell(["close", one.id]); if (all.count === 1) all.done() }
                        onMenuWanted: all.menuWanted(one.id)
                        onOver: on => { if (all.lights) all.tasks.highlight(on ? [one.id] : []) }
                    }
                }
            }
        }

        Column {
            id: extra
            visible: all.controls && (player.there || all.loud.length > 0)
            width: parent.width
            Item {
                visible: player.there
                width: parent.width; height: all.u * 2.3
                Column {
                    anchors { left: parent.left; leftMargin: all.u * 0.5; right: keys.left; rightMargin: all.u * 0.3; verticalCenter: parent.verticalCenter }
                    QQC2.Label { width: parent.width; text: player.title || "Nothing plays"; textFormat: Text.PlainText; elide: Text.ElideRight; color: all.look.ink; font.pixelSize: all.u * 0.72 }
                    QQC2.Label { width: parent.width; visible: text !== ""; text: player.artist; textFormat: Text.PlainText; elide: Text.ElideRight; color: all.look.dim; font.pixelSize: all.u * 0.66 }
                }
                Row {
                    id: keys
                    anchors { right: parent.right; rightMargin: all.u * 0.2; verticalCenter: parent.verticalCenter }
                    Button { look: all.look; sign: "media-skip-backward-symbolic"; text: "Previous track"; enabled: player.canBack; onClicked: player.press("Previous") }
                    Button { look: all.look; sign: player.playing ? "media-playback-pause-symbolic" : "media-playback-start-symbolic"; text: player.playing ? "Pause" : "Play"; onClicked: player.press("PlayPause") }
                    Button { look: all.look; sign: "media-skip-forward-symbolic"; text: "Next track"; enabled: player.canNext; onClicked: player.press("Next") }
                }
            }
            Item {
                visible: all.loud.length > 0
                width: parent.width; height: all.u * 1.8
                readonly property bool off: all.loud.length > 0 && all.loud.every(w => w.muted)
                Button {
                    id: quiet
                    look: all.look; x: all.u * 0.2; anchors.verticalCenter: parent.verticalCenter
                    sign: parent.off ? "audio-volume-muted-symbolic" : "audio-volume-high-symbolic"; text: parent.off ? "Turn the sound on" : "Turn the sound off"
                    onClicked: { const on = !parent.off; for (const w of all.loud) all.tasks.tell(["mute", w.id, on]) }
                }
                Slide {
                    visible: all.knows
                    look: all.look
                    anchors { left: quiet.right; right: percent.left; verticalCenter: parent.verticalCenter }
                    opacity: parent.off ? 0.5 : 1
                    // while it is held it does not follow the answers of the core
                    readonly property real now: Math.max(0, ...all.loud.map(w => w.volume ?? 0))
                    onNowChanged: if (!pressed) value = now
                    Component.onCompleted: value = now
                    onMoved: { const by = Math.round(value) - last; last += by; if (by) for (const w of all.loud) all.tasks.tell(["volume", w.id, by]) }
                    property int last: 0        // the core is told by how much
                    onPressedChanged: { last = Math.round(now); if (!pressed) value = now }
                    id: slide
                }
                QQC2.Label { visible: !all.knows; anchors { left: quiet.right; leftMargin: all.u * 0.3; verticalCenter: parent.verticalCenter } text: parent.off ? "The sound is off" : "It can be heard"; color: all.look.dim; font.pixelSize: all.u * 0.7 }
                QQC2.Label { id: percent; visible: all.knows; width: all.u * 2; anchors { right: parent.right; rightMargin: all.u * 0.4; verticalCenter: parent.verticalCenter } horizontalAlignment: Text.AlignRight; text: Math.round(slide.value) + "%"; color: all.look.dim; font.pixelSize: all.u * 0.68 }
            }
        }
    }
    onTileChanged: if (lights) tasks.highlight([])
    Component.onDestruction: if (lights) tasks.highlight([])
}
