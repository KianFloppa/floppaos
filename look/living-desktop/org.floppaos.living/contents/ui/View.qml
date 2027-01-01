// The living desktop itself: used on the desktop with the real numbers and in the settings as a small preview.
// Made for OLED screens: black, few and soft pixels, and nothing stays in one place.
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick

Rectangle {
    id: view
    color: "black"
    clip: true

    property string look: "corner"      // clock, corner, wander, outline, console
    property int place: 0               // corner: 0 bottom left, 1 bottom right, 2 top left, 3 top right
    property color accent: "#f58220"
    property real size: 1
    property real brightness: 0.75
    property bool showTime: true
    property bool showDate: true
    property var numbers: []
    property bool move: true
    property bool center: true          // clock and outline: a last row that isn't full stands in the middle
    property bool running: true         // false: covered by a window
    property bool still: false          // a preview
    property bool quiet: gameOn         // everything just changes instead of rolling, gliding or fading: each second of that is 60 or more pictures the graphics card has to draw
    property rect free: Qt.rect(0, 0, width, height)   // without the taskbar
    property date now: new Date()
    property bool gameOn: false          // Game Mode is at work
    property string game
    property string played              // "1:24 h"
    property string overclock           // "OVERCLOCK LEVEL 5"
    property var song: null              // what plays, see Song.qml; null: nothing
    property real songAt: 0             // milliseconds
    property var signs: []              // [{text, tone}]: what the network does, see Esports.js
    readonly property var tones: { "good": "#3ddc84", "wait": "#f5c542", "bad": "#ff5c5c" }
    function light(c) { const k = Qt.color(c), b = 0.25 + brightness * 0.75; return Qt.rgba(k.r * b, k.g * b, k.b * b, 1) }

    readonly property real u: Math.min(free.width, free.height * 1.7) / 100 * size
    readonly property real s: still ? u * 2.5 : Math.max(12, u * 1.2)
    readonly property int apps: numbers.reduce((most, n) => Math.max(most, (n.who ?? []).length), 0)   // lines under a number
    readonly property int columns: Math.max(1, Math.ceil(numbers.length * s * (2.7 + (apps ? 0.3 + apps * 1.05 : 0)) / (free.height * 0.52)))
    readonly property color ink: Qt.rgba(brightness, brightness * 0.98, brightness * 0.95, 1)
    readonly property color dim: Qt.rgba(brightness * 0.58, brightness * 0.565, brightness * 0.545, 1)
    readonly property color line: Qt.rgba(accent.r * (0.25 + brightness * 0.75), accent.g * (0.25 + brightness * 0.75), accent.b * (0.25 + brightness * 0.75), 1)
    readonly property string family: "Adwaita Sans"
    readonly property string time: Qt.formatTime(now, "hh:mm")
    readonly property string day: Qt.locale("en_GB").toString(now, "dddd d MMMM")   // English, like everything else here

    // once a minute everything glides to a slightly different place
    property point off: Qt.point(0, 0)
    Timer {
        running: view.move && view.running && !view.still
        interval: 60000
        repeat: true
        onTriggered: view.off = Qt.point((Math.random() * 2 - 1) * view.free.width * 0.02, (Math.random() * 2 - 1) * view.free.height * 0.02)
    }

    component Time: Digits {
        text: view.time
        color: view.ink
        font.family: view.family
        font.features: ({ "tnum": 1 })
        still: view.still || view.quiet
    }
    component Day: Text {
        text: view.day
        visible: view.showDate
        color: view.dim
        font.family: view.family
        font.pixelSize: view.s
    }
    component List: Numbers {
        list: view.numbers
        unit: view.s
        accent: view.line
        ink: view.ink
        dim: view.dim
        still: view.still || view.quiet
        family: view.family
    }

    component Music: Song {
        now: view.song
        at: view.songAt
        unit: view.s
        accent: view.line
        ink: view.ink
        dim: view.dim
        family: view.family
        light: 0.35 + view.brightness * 0.65
        still: view.still
    }

    // "GAME MODE ON" and the game. On a second screen it stays in sight while you play; it fades in once and then stands still
    // Under it what else is on, each with its own light: green, yellow, red. wide: in the middle and next to each other
    component Playing: Column {
        id: playing
        property bool wide: false
        spacing: view.s * 0.35
        opacity: view.gameOn || view.signs.length > 0 ? 1 : 0
        visible: opacity > 0
        Behavior on opacity { enabled: !view.still; NumberAnimation { duration: 900; easing.type: Easing.OutCubic } }
        Row {
            visible: view.gameOn
            anchors.horizontalCenter: playing.wide ? parent.horizontalCenter : undefined
            spacing: view.s * 0.5
            Rectangle { width: view.s * 0.55; height: width; radius: width / 2; color: view.line; anchors.verticalCenter: parent.verticalCenter }
            Text { text: "GAME MODE ON"; color: view.line; font.family: view.family; font.pixelSize: view.s; font.weight: Font.DemiBold; font.letterSpacing: view.s * 0.12 }
            Text { visible: text !== ""; text: view.overclock; color: view.dim; font.family: view.family; font.pixelSize: view.s; font.weight: Font.DemiBold; font.letterSpacing: view.s * 0.12; leftPadding: view.s * 0.6 }
        }
        Grid {
            anchors.horizontalCenter: playing.wide ? parent.horizontalCenter : undefined
            columns: playing.wide ? 9 : 1
            columnSpacing: view.s * 1.6
            rowSpacing: view.s * 0.3
            visible: view.signs.length > 0
            Repeater {
                model: view.signs.length
                Row {
                    id: sign
                    required property int index
                    readonly property var it: view.signs[index] ?? ({ text: "", tone: "good" })
                    spacing: view.s * 0.5
                    Rectangle {
                        width: view.s * 0.4; height: width; radius: width / 2
                        x: view.s * 0.07
                        color: view.light(view.tones[sign.it.tone])
                        anchors.verticalCenter: parent.verticalCenter
                        Behavior on color { enabled: !view.still; ColorAnimation { duration: 600 } }
                    }
                    Text { text: sign.it.text; textFormat: Text.PlainText; color: sign.it.tone === "good" ? view.ink : view.light(view.tones[sign.it.tone]); font.family: view.family; font.pixelSize: view.s * 0.86; font.weight: Font.Medium; font.letterSpacing: view.s * 0.08; font.features: ({ "tnum": 1 }) }
                }
            }
        }
        Text { anchors.horizontalCenter: playing.wide ? parent.horizontalCenter : undefined; visible: text !== ""; text: [view.game, view.played].filter(x => x).join("  "); textFormat: Text.PlainText; color: view.dim; font.family: view.family; font.pixelSize: view.s }
    }

    Item {
        id: area
        x: Math.round(view.free.x + (view.move ? view.off.x : 0))
        y: Math.round(view.free.y + (view.move ? view.off.y : 0))
        width: view.free.width
        height: view.free.height
        Behavior on x { enabled: !view.quiet; NumberAnimation { duration: 4000; easing.type: Easing.InOutSine } }
        Behavior on y { enabled: !view.quiet; NumberAnimation { duration: 4000; easing.type: Easing.InOutSine } }

        Loader {
            active: view.look === "clock"
            anchors.centerIn: parent
            sourceComponent: Column {
                spacing: view.u * 1.2
                Time {
                    visible: view.showTime
                    anchors.horizontalCenter: parent.horizontalCenter
                    font.pixelSize: view.u * 16
                    font.weight: Font.ExtraLight
                }
                Day { anchors.horizontalCenter: parent.horizontalCenter }
                Playing { wide: true; anchors.horizontalCenter: parent.horizontalCenter }
                Music { anchors.horizontalCenter: parent.horizontalCenter }
                Item { width: 1; height: view.u * (view.song ? 0.8 : 3) }
                List {
                    center: view.center
                    anchors.horizontalCenter: parent.horizontalCenter
                    columnWidth: unit * 11
                    spacing: unit * 2.2
                    width: Math.min(area.width * 0.9, Math.min(list.length > 12 ? 6 : list.length > 8 ? 5 : 4, Math.max(1, list.length)) * (columnWidth + spacing) - spacing + 1)
                }
            }
        }

        Loader {
            id: corner
            active: view.look === "corner"
            readonly property real edge: view.u * 3.4
            readonly property bool atRight: view.place % 2 === 1
            readonly property bool atTop: view.place > 1
            x: Math.round(atRight ? area.width - width - edge : edge)
            y: Math.round(atTop ? edge : area.height - height - edge)
            sourceComponent: Column {
                spacing: Math.round(view.s * 1.3)
                Playing {}
                Music {}
                Row {
                    visible: view.showTime || view.showDate
                    spacing: view.s * 0.8
                    Time {
                        id: smallTime
                        visible: view.showTime
                        font.pixelSize: Math.round(view.s * 3.2)
                        font.weight: Font.Light
                    }
                    Day { y: view.showTime ? smallTime.height * 0.8 - height * 0.8 : 0 }
                }
                List {
                    // as many columns as it takes to stay on the screen
                    width: view.columns * (columnWidth + gap + spacing) + 1
                    gap: view.columns > 1 ? unit * 1.4 : 0
                    columnWidth: unit * (view.apps > 0 ? 13 : 10)
                    spacing: Math.round(unit * 0.7)
                }
            }
        }

        Loader {
            id: wander
            active: view.look === "wander"
            // where in the free room it is, from 0 to 1: it stays inside also when a game makes it longer
            property point spot: Qt.point(0.72, 0.4)
            x: Math.round(area.width * 0.04 + spot.x * Math.max(0, area.width * 0.92 - width))
            y: Math.round(area.height * 0.05 + spot.y * Math.max(0, area.height * 0.9 - height))
            sourceComponent: Column {
                spacing: Math.round(view.s * 0.9)
                Time {
                    visible: view.showTime
                    font.pixelSize: Math.round(view.s * 4.4)
                    font.weight: Font.Light
                }
                Day {}
                Playing {}
                Music {}
                List {
                    width: view.columns * (columnWidth + gap + spacing) + 1
                    gap: view.columns > 1 ? unit * 1.4 : 0
                    columnWidth: unit * (view.apps > 0 ? 13 : 10)
                    spacing: Math.round(unit * 0.7)
                }
            }
            Timer {
                running: wander.active && view.move && view.running && !view.still
                interval: 60000
                repeat: true
                onTriggered: if (view.quiet) wander.spot = Qt.point(Math.random(), Math.random()); else goElsewhere.start()
            }
            SequentialAnimation {
                id: goElsewhere
                NumberAnimation { target: wander; property: "opacity"; to: 0; duration: 1300; easing.type: Easing.InOutSine }
                ScriptAction { script: wander.spot = Qt.point(Math.random(), Math.random()) }
                NumberAnimation { target: wander; property: "opacity"; to: 1; duration: 1300; easing.type: Easing.InOutSine }
            }
        }

        Loader {
            active: view.look === "outline"
            anchors.centerIn: parent
            sourceComponent: Column {
                spacing: view.u * (view.song ? 0.9 : 1.5)
                Time {
                    visible: view.showTime
                    anchors.horizontalCenter: parent.horizontalCenter
                    font.pixelSize: view.u * 24
                    font.weight: Font.Medium
                    outline: Math.max(view.still ? 0.6 : 1, view.u * 0.1)
                }
                Day { anchors.horizontalCenter: parent.horizontalCenter }
                List {
                    center: view.center
                    anchors.horizontalCenter: parent.horizontalCenter
                    bars: false
                    spacing: unit * 2
                    width: Math.min(area.width * 0.9, rowWidth)
                }
                Music { anchors.horizontalCenter: parent.horizontalCenter }
                Playing { wide: true; anchors.horizontalCenter: parent.horizontalCenter }
            }
        }

        Loader {
            active: view.look === "console"
            readonly property real edge: view.u * 3.4
            x: Math.round(edge)
            y: Math.round(view.still ? edge : area.height - height - edge)
            sourceComponent: Console {
                list: view.numbers
                time: view.time
                day: view.day
                showTime: view.showTime
                showDate: view.showDate
                game: view.game
                gameOn: view.gameOn
                played: view.played
                overclock: view.overclock
                signs: view.signs
                song: view.song
                songAt: view.songAt
                tone: name => view.light(view.tones[name])
                unit: Math.round(view.s * (view.still ? 0.8 : 1.05))
                accent: view.line
                ink: view.ink
                dim: view.dim
                still: view.still
                running: view.running
            }
        }
    }
}
