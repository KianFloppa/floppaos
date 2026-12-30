// SPDX-License-Identifier: GPL-3.0-or-later
// What opens over the taskbar. Only Qt's own parts, so it can be looked at without KDE (test-panel.py)
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

Item {
    id: panel
    required property var player        // player.h
    required property Look look
    property bool open: true
    readonly property real u: look.u
    readonly property var s: player.state ?? ({})
    readonly property var now: s.now ?? ({})
    readonly property var can: now.can ?? ({})
    readonly property var players: s.players ?? []
    readonly property bool there: now.there === true
    readonly property bool playing: now.status === "playing"
    readonly property real length: now.length ?? 0
    readonly property bool stacked: height > u * 19.5
    readonly property bool narrow: width < u * 17
    property bool speeds: false
    implicitWidth: u * 20
    implicitHeight: u * 17

    focus: true
    onOpenChanged: { speeds = false; if (open) { forceActiveFocus(); tick() } }
    Component.onCompleted: { tick(); forceActiveFocus() }

    // ---- where it is: counted, one step for every second that is shown
    property real at: 0
    function tick() { at = player.position(now.length ?? 0, playing ? now.rate ?? 1 : 0) }
    Connections { target: panel.player; function onStateChanged() { panel.tick() } }
    Timer {
        running: panel.open && panel.playing && panel.length > 0 && panel.at < panel.length
        interval: Math.max(100, (1000 - panel.at % 1000) / (panel.now.rate || 1) + 10)
        repeat: true
        onTriggered: panel.tick()
    }
    function time(ms) {
        const s = Math.max(0, Math.floor(ms / 1000)), two = n => String(n).padStart(2, "0")
        return length >= 3600000 ? `${Math.floor(s / 3600)}:${two(Math.floor(s / 60) % 60)}:${two(s % 60)}` : `${Math.floor(s / 60)}:${two(s % 60)}`
    }
    function seek(ms) { if (can.seek) bar.to(ms) }
    function pick(n) { if (players.length > 1 && n >= 0 && n <= players.length) player.tell(["pick", n ? players[n - 1].key : ""]) }
    readonly property int chosen: s.picked ? players.findIndex(p => p.key === s.key) + 1 : 0

    // ---- keys, the same ones as in KDE's own
    Keys.onPressed: e => {
        const k = e.key, m = e.modifiers & ~Qt.KeypadModifier, number = k >= Qt.Key_0 && k <= Qt.Key_9 ? k - Qt.Key_0 : -1
        e.accepted = true
        if (m & Qt.ControlModifier && (k === Qt.Key_Tab || k === Qt.Key_Backtab)) {
            const all = players.length + 1
            pick((chosen + (k === Qt.Key_Backtab || m & Qt.ShiftModifier ? all - 1 : 1)) % all)
        } else if (m === Qt.AltModifier && number >= 0) pick(number === 0 ? 9 : number - 1)
        else if (m) e.accepted = false
        else if (k === Qt.Key_Space || k === Qt.Key_K) { if (!e.isAutoRepeat) player.tell(["toggle"]) }
        else if (k === Qt.Key_P) player.tell(["previous"])
        else if (k === Qt.Key_N) player.tell(["next"])
        else if (k === Qt.Key_S) player.tell(["stop"])
        else if (k === Qt.Key_J || k === Qt.Key_Left) seek(bar.shown - 5000)
        else if (k === Qt.Key_L || k === Qt.Key_Right) seek(bar.shown + 5000)
        else if (k === Qt.Key_Home) seek(0)
        else if (k === Qt.Key_End) seek(length)
        else if (number >= 0) seek(length * number / 10)
        else e.accepted = false
    }

    component Words: QQC2.Label { Layout.fillWidth: true; textFormat: Text.PlainText; elide: Text.ElideRight; color: panel.look.dim; font.pixelSize: panel.u * 0.8; horizontalAlignment: panel.stacked ? Text.AlignHCenter : Text.AlignLeft }
    component Small: QQC2.Label { textFormat: Text.PlainText; color: panel.look.dim; font.pixelSize: panel.u * 0.66; font.features: ({ "tnum": 1 }) }

    // ---- which player
    Flickable {
        id: choice
        visible: panel.players.length > 1
        anchors { left: parent.left; right: parent.right; top: parent.top; leftMargin: panel.u * 1.1; rightMargin: panel.u * 1.1; topMargin: panel.u * 0.8 }
        height: visible ? panel.u * 1.6 : 0
        contentWidth: row.width
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        function show(i) { contentX = Math.max(0, Math.min(Math.max(contentX, i.x + i.width - width), i.x)) }
        Row {
            id: row
            spacing: panel.u * 0.35
            Push { look: panel.look; side: panel.u * 1.6; text: "Automatic"; on: panel.chosen === 0; Accessible.description: "The player that plays"; onClicked: panel.pick(0); onOnChanged: if (on) choice.show(this) }
            Repeater {
                model: panel.players.length
                Push {
                    required property int index
                    readonly property var p: panel.players[index] ?? ({})
                    look: panel.look
                    side: panel.u * 1.6
                    // two windows of the same player: by what they play
                    text: p.title && panel.players.some((o, i) => i !== index && o.name === p.name) ? p.title : p.name ?? ""
                    icon_: p.icon || "folder-music-symbolic"
                    on: panel.chosen === index + 1
                    onClicked: panel.pick(index + 1)
                    onOnChanged: if (on) choice.show(this)
                }
            }
        }
    }

    // ---- nothing plays
    ColumnLayout {
        visible: !panel.there
        anchors { left: parent.left; right: parent.right; margins: panel.u * 1.4; verticalCenter: parent.verticalCenter; verticalCenterOffset: choice.height / 2 }
        spacing: panel.u * 0.35
        Loader { Layout.alignment: Qt.AlignHCenter; Layout.preferredWidth: Math.round(panel.u * 1.8); Layout.preferredHeight: Layout.preferredWidth; Layout.bottomMargin: panel.u * 0.3; opacity: 0.6; sourceComponent: panel.look.picture; onLoaded: item.source = "folder-music-symbolic" }
        Words { horizontalAlignment: Text.AlignHCenter; text: "Nothing is playing"; color: panel.look.ink; font.pixelSize: panel.u * 0.95; font.weight: Font.DemiBold }
        Words { visible: panel.height > panel.u * 11; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap; elide: Text.ElideNone; text: "Music and videos show up here by themselves, also those in the browser." }
        Push { visible: panel.can.raise === true; Layout.alignment: Qt.AlignHCenter; Layout.topMargin: panel.u * 0.4; look: panel.look; text: `Open ${panel.now.name ?? ""}`; onClicked: panel.player.tell(["raise"]) }
    }

    // ---- what plays
    Item {
        id: middle
        visible: panel.there
        anchors { left: parent.left; right: parent.right; top: choice.bottom; bottom: foot.top; leftMargin: panel.u * 1.1; rightMargin: panel.u * 1.1; topMargin: panel.u * (choice.visible ? 0.5 : 0.3); bottomMargin: panel.u * 0.5 }
        clip: true
        GridLayout {
            width: parent.width
            anchors.verticalCenter: parent.verticalCenter
            columns: panel.stacked ? 1 : 2
            columnSpacing: panel.u * 0.9; rowSpacing: panel.u * 0.6
            Cover {
                look: panel.look
                Layout.alignment: Qt.AlignCenter
                picture_: panel.now.cover ?? null
                icon_: panel.now.icon ?? ""
                room: panel.stacked ? Math.max(panel.u * 3, Math.min(panel.u * 13, middle.height - text.implicitHeight - panel.u * 0.7)) : Math.max(panel.u * 2, Math.min(panel.u * 6.4, middle.height))
                wide: panel.stacked ? middle.width : middle.width * 0.42
                least: Math.min(middle.height, panel.u * 3)
            }
            ColumnLayout {
                id: text
                Layout.fillWidth: true
                spacing: panel.u * 0.15
                Words { text: panel.now.title || "No title"; color: panel.look.ink; font.pixelSize: panel.u * 1.05; font.weight: Font.DemiBold; wrapMode: Text.Wrap; maximumLineCount: panel.narrow || panel.height < panel.u * 13 ? 1 : 2 }
                Words { visible: text !== "" && middle.height > panel.u * 2.4; text: panel.now.artist ?? ""; color: Qt.alpha(panel.look.ink, 0.85) }
                Words { visible: text !== "" && panel.height > panel.u * 12; text: panel.now.album ?? "" }
            }
        }
    }

    // ---- what can be done
    ColumnLayout {
        id: foot
        visible: panel.there
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: panel.u * 1.1; rightMargin: panel.u * 1.1; bottomMargin: panel.u * 0.8 }
        spacing: panel.u * 0.4
        RowLayout {
            visible: panel.length > 0
            Layout.fillWidth: true
            spacing: panel.u * 0.6
            // as wide as they can get: the line does not move with every second
            TextMetrics { id: widest; font: past.font; text: "-" + panel.time(panel.length).replace(/\d/g, "0") }
            Small { id: past; Layout.preferredWidth: widest.width; horizontalAlignment: Text.AlignRight; text: panel.time(bar.shown) }
            Track {
                id: bar
                Layout.fillWidth: true
                look: panel.look
                name: "Position"
                value: panel.at
                most: Math.max(1, panel.length)
                step: 5000
                late: true
                can: panel.can.seek === true
                says: v => panel.time(v)
                onMoved: to => ask.restart()
                // many presses of a key are one jump
                Timer { id: ask; interval: 80; onTriggered: panel.player.tell(["seek", Math.round(bar.shown)]) }
            }
            Small { Layout.preferredWidth: widest.width; text: "-" + panel.time(panel.length - bar.shown) }
        }
        RowLayout {
            Layout.alignment: Qt.AlignHCenter
            spacing: panel.u * (panel.narrow ? 0.3 : 0.7)
            component Act: Push { look: panel.look; bare: true; side: Math.round(panel.u * 1.9) }
            Act { enabled: typeof panel.now.shuffle === "boolean"; opacity: enabled ? 1 : 0; on: panel.now.shuffle === true; icon_: "media-playlist-shuffle-symbolic"; text: on ? "Shuffle is on" : "Shuffle"; onClicked: panel.player.tell(["shuffle", !on]) }
            Act { enabled: panel.can.previous === true; icon_: "media-skip-backward-symbolic"; text: "Previous"; onClicked: panel.player.tell(["previous"]) }
            Act { enabled: panel.playing ? panel.can.pause === true || panel.can.stop === true : panel.can.play === true; strong: panel.playing ? "pause" : "play"; side: Math.round(panel.u * 2.5); text: panel.playing ? "Pause" : "Play"; onClicked: panel.player.tell(["toggle"]) }
            Act { enabled: panel.can.next === true; icon_: "media-skip-forward-symbolic"; text: "Next"; onClicked: panel.player.tell(["next"]) }
            Act {
                readonly property string is: panel.now.loop ?? ""
                enabled: is !== ""; opacity: enabled ? 1 : 0
                on: is === "track" || is === "playlist"
                icon_: is === "track" ? "media-playlist-repeat-song-symbolic" : "media-playlist-repeat-symbolic"
                text: is === "track" ? "Repeats this one" : is === "playlist" ? "Repeats everything" : "Repeat"
                onClicked: panel.player.tell(["loop", is === "playlist" ? "track" : is === "track" ? "none" : "playlist"])
            }
        }
        Flow {
            visible: panel.speeds && fast.visible
            Layout.fillWidth: true
            spacing: panel.u * 0.3
            Repeater {
                model: [0.25, 0.5, 0.75, 1, 1.25, 1.5, 1.75, 2]
                Push {
                    required property real modelData
                    visible: modelData >= (panel.now.slowest ?? 1) && modelData <= (panel.now.fastest ?? 1)
                    look: panel.look; side: panel.u * 1.5
                    text: modelData === 1 ? "Normal" : modelData + "x"
                    on: Math.abs((panel.now.rate ?? 1) - modelData) < 0.01
                    onClicked: { panel.player.tell(["rate", modelData]); panel.speeds = false; panel.forceActiveFocus() }
                }
            }
        }
        RowLayout {
            visible: panel.height > panel.u * 11
            Layout.fillWidth: true
            spacing: panel.u * 0.45
            readonly property bool loud: typeof panel.now.volume === "number"
            Loader { visible: parent.loud; Layout.preferredWidth: Math.round(panel.u * 0.95); Layout.preferredHeight: Layout.preferredWidth; opacity: 0.8; sourceComponent: panel.look.picture; onLoaded: item.source = Qt.binding(() => volume.shown <= 0 ? "audio-volume-muted-symbolic" : volume.shown < 50 ? "audio-volume-low-symbolic" : "audio-volume-high-symbolic") }
            Track { id: volume; visible: parent.loud; Layout.fillWidth: true; Layout.maximumWidth: panel.u * 7; look: panel.look; name: `How loud ${panel.now.name ?? ""} is`; value: panel.now.volume ?? 0; most: Math.max(100, panel.now.volume ?? 0); step: 5; says: v => Math.round(v) + " %"; onMoved: to => panel.player.tell(["volume", Math.round(to)]) }
            Item { Layout.fillWidth: true }
            Push { id: fast; visible: (panel.now.slowest ?? 1) <= 0.75 || (panel.now.fastest ?? 1) >= 1.25; look: panel.look; side: panel.u * 1.5; on: panel.speeds; text: (Math.round((panel.now.rate ?? 1) * 100) / 100) + "x"; Accessible.name: `Speed ${text}`; onClicked: panel.speeds = !panel.speeds }
            Push { visible: panel.can.raise === true; look: panel.look; side: panel.u * 1.5; text: panel.narrow ? "Open" : `Open ${panel.now.name ?? ""}`; onClicked: panel.player.tell(["raise"]) }
            Small { visible: panel.can.raise !== true; Layout.maximumWidth: panel.u * 8; elide: Text.ElideRight; text: panel.now.name ?? "" }
        }
    }
}
