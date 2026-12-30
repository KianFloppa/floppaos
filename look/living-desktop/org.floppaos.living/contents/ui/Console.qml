// The look "Console": everything as lines of a terminal. SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick

Column {
    id: console_
    property var list: []
    property string time
    property string day
    property bool showTime: true
    property bool showDate: true
    property string game                // empty: no game runs
    property bool gameOn: false
    property string played
    property string overclock
    property var signs: []
    property var song: null             // {title, artist, name, length}
    property real songAt: 0
    property var tone: name => accent
    property real unit: 14
    property color accent
    property color ink
    property color dim
    property bool still: false
    property bool running: true
    spacing: Math.round(unit * 0.45)

    component Letters: Text { font.family: "Noto Sans Mono"; font.pixelSize: console_.unit; color: console_.ink; textFormat: Text.PlainText }
    component Name: Letters { required property string of; width: console_.unit * 7.2; text: of.toLowerCase(); color: console_.dim }
    component Gauge: Row {
        id: gauge
        property int full: 0            // of 20
        property color tint: console_.accent
        Letters { text: "["; color: console_.dim }
        // fixed widths: the lines stay under each other with every font
        Item {
            width: whole.width
            height: whole.height
            Letters { id: whole; text: "#".repeat(20); visible: false }
            Letters { id: solid; text: "#".repeat(gauge.full); color: gauge.tint }
            Letters { x: solid.width; width: whole.width - x; clip: true; text: ".".repeat(60); color: Qt.alpha(console_.dim, 0.45) }
        }
        Letters { text: "]"; color: console_.dim }
    }

    Row {
        Letters { text: "floppaos"; color: console_.accent }
        Letters { text: " ~ $ "; color: console_.dim }
        Letters { text: "status" }
    }
    Row {
        visible: console_.showTime || console_.showDate
        Name { of: "time" }
        Letters { visible: console_.showTime; text: console_.time + "  " }
        Letters { visible: console_.showDate; text: console_.day; color: console_.dim }
    }
    Repeater {
        model: console_.list.length
        Row {
            id: row
            required property int index
            readonly property var it: console_.list[index] ?? ({ label: "", text: "", part: 0 })
            readonly property int full: Math.round(Math.max(0, Math.min(1, it.part || 0)) * 20)
            Name { of: row.it.label }
            Gauge { full: row.full; tint: row.it.color ?? console_.accent }
            Letters { width: console_.unit * 6; horizontalAlignment: Text.AlignRight; text: row.it.text }
            Letters { leftPadding: console_.unit * 1.2; color: console_.dim; text: (row.it.who ?? []).filter(w => w[0]).map(w => w[0].slice(0, 24) + " " + w[1]).join("   ") }
        }
    }
    Row {
        id: music
        visible: console_.song !== null
        readonly property var it: console_.song ?? ({})
        readonly property int full: Math.round(Math.max(0, Math.min(1, console_.songAt / (it.length || 1))) * 20)
        Name { of: "music" }
        Gauge { visible: (music.it.length ?? 0) > 0; full: music.full }
        Letters { width: Math.min(implicitWidth, console_.unit * 34); elide: Text.ElideRight; leftPadding: console_.unit * 0.6; text: [music.it.title || music.it.name, music.it.artist].filter(x => x).join("  ") }
    }
    Row {
        visible: console_.gameOn
        Name { of: "game" }
        Letters { text: "GAME MODE ON"; color: console_.accent }
        Letters { text: "  " + [console_.game, console_.played].filter(x => x).join("  ") }
        Letters { text: "  " + console_.overclock; color: console_.dim }
    }
    Repeater {
        model: console_.signs.length
        Row {
            id: sign
            required property int index
            readonly property var it: console_.signs[index] ?? ({ text: "", tone: "good" })
            Name { of: sign.index ? "" : "network" }
            Letters { text: sign.it.text; color: console_.tone(sign.it.tone) }
        }
    }
    Row {
        Letters { text: "floppaos"; color: console_.accent }
        Letters { text: " ~ $ "; color: console_.dim }
        Rectangle {
            id: cursor
            width: console_.unit * 0.55
            height: console_.unit * 1.15
            color: console_.ink
            // stands still during a game
            Timer { running: console_.running && !console_.still && !console_.gameOn; interval: 800; repeat: true; onTriggered: cursor.visible = !cursor.visible; onRunningChanged: cursor.visible = true }
        }
    }
}
