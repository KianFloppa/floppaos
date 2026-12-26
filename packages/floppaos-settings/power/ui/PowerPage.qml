// SPDX-License-Identifier: GPL-2.0-or-later
// What is on the Power page. Only Qt's own parts, so it can be looked at without KDE (test.py).
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

ColumnLayout {
    id: page
    required property var service       // power.cpp
    property color accent
    property color ink
    property color dim
    property color good
    property real unit: 18

    property string power: "AC"
    property int round: 0               // goes up when something was written: everything is read again
    readonly property int never: -1
    // Plasma's own values when nothing is written, in seconds: screen darker, screen off, sleep
    readonly property var usual: ({ "AC": [300, 600, 900], "Battery": [120, 300, 600], "LowBattery": [60, 120, 300] })
    readonly property var now: { round; return [time("Display", "DimDisplayWhenIdle", "DimDisplayIdleTimeoutSec", 0),
        time("Display", "TurnOffDisplayWhenIdle", "TurnOffDisplayIdleTimeoutSec", 1), time("SuspendAndShutdown", "AutoSuspendAction", "AutoSuspendIdleTimeoutSec", 2)] }

    // what the PC starts by itself, and how long the boot menu waits; [""] without Windows on this PC
    readonly property var starts: service.starts.split(" ")

    function time(group, on, key, i) {
        const o = service.read(power, group, on)
        return o === "false" || o === "0" ? never : parseInt(service.read(power, group, key)) || usual[power][i]
    }
    function value(group, key, usual) { round; const v = service.read(power, group, key); return v === "" ? usual : v }
    function write(values) { saved.show(service.write(power, values)); round++ }
    function screen(key, sec) {
        return sec === never ? { ["Display/" + key + "WhenIdle"]: "false" } : { ["Display/" + key + "WhenIdle"]: "true", ["Display/" + key + "IdleTimeoutSec"]: sec }
    }
    function sleep(sec) {
        return sec === never ? { "SuspendAndShutdown/AutoSuspendAction": 0 } : { "SuspendAndShutdown/AutoSuspendAction": 1, "SuspendAndShutdown/AutoSuspendIdleTimeoutSec": sec }
    }
    function spoken(s) {
        if (s === never) return "Never"
        if (s < 60) return s + " seconds"
        if (s % 3600 === 0) return s === 3600 ? "1 hour" : s / 3600 + " hours"
        return s === 60 ? "1 minute" : Math.round(s / 60) + " minutes"
    }
    function times(now) {
        const l = [60, 120, 300, 600, 900, 1200, 1800, 2700, 3600, 7200, 10800]
        if (now !== never && !l.includes(now)) l.push(now)
        return l.sort((a, b) => a - b).concat(never).map(s => [s, spoken(s)])
    }

    spacing: unit

    component Tile: Rectangle {
        radius: 10
        color: Qt.alpha(page.ink, 0.045)
        border.color: Qt.alpha(page.ink, 0.12)
    }
    component Pick: QQC2.AbstractButton {
        id: pick
        property string more
        implicitHeight: words.implicitHeight + page.unit * 1.3
        implicitWidth: words.implicitWidth + page.unit * 1.8
        Accessible.name: text + ". " + more
        background: Tile {
            color: pick.checked ? Qt.alpha(page.accent, 0.16) : Qt.alpha(page.ink, pick.hovered ? 0.09 : 0.045)
            border.color: pick.checked || pick.visualFocus ? page.accent : Qt.alpha(page.ink, 0.12)
            border.width: pick.checked ? 2 : 1
        }
        contentItem: Item {
            ColumnLayout {
                id: words
                anchors.centerIn: parent
                width: Math.min(implicitWidth, parent.width - page.unit)
                spacing: 2
                QQC2.Label { Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter; text: pick.text; color: page.ink; font.weight: Font.DemiBold }
                QQC2.Label { Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter; text: pick.more; visible: text !== ""; color: page.dim; wrapMode: Text.Wrap }
            }
        }
    }
    component Card: Tile {
        id: card
        property string title
        property string what
        default property alias rows: inside.data
        Layout.fillWidth: true
        Layout.fillHeight: true
        Layout.preferredWidth: 1
        implicitHeight: all.implicitHeight + page.unit * 1.8
        ColumnLayout {
            id: all
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: page.unit * 0.9 }
            spacing: page.unit * 0.55
            QQC2.Label { text: card.title; color: page.ink; font.pixelSize: page.unit * 0.95; font.weight: Font.DemiBold }
            QQC2.Label { Layout.fillWidth: true; text: card.what; color: page.dim; wrapMode: Text.Wrap }
            ColumnLayout { id: inside; Layout.fillWidth: true; Layout.topMargin: page.unit * 0.3; spacing: page.unit * 0.6 }
        }
    }
    component Row: RowLayout {
        id: row
        property string name
        property string what
        property var list: []           // [[value, text]]
        property var now
        signal chosen(var value)
        Layout.fillWidth: true
        spacing: page.unit * 0.7
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 0
            QQC2.Label { Layout.fillWidth: true; text: row.name; color: page.ink; elide: Text.ElideRight }
            QQC2.Label { Layout.fillWidth: true; text: row.what; visible: text !== ""; color: page.dim; wrapMode: Text.Wrap }
        }
        QQC2.ComboBox {
            id: box
            // set somewhere else to something this page doesn't offer: shown, not changed
            readonly property var all: row.list.some(x => String(x[0]) === String(row.now)) ? row.list : row.list.concat([[row.now, "Set elsewhere"]])
            Layout.preferredWidth: page.unit * 10
            Accessible.name: row.name
            wheelEnabled: false         // scrolling over the page must not change a setting
            model: all.map(x => x[1])
            currentIndex: all.findIndex(x => String(x[0]) === String(row.now))
            onActivated: index => row.chosen(all[index][0])
        }
    }

    // ---- which kind of power (only on laptops)
    RowLayout {
        Layout.fillWidth: true
        visible: page.service.battery
        spacing: page.unit * 0.6
        Repeater {
            model: [["AC", "Plugged in"], ["Battery", "On battery"], ["LowBattery", "Battery almost empty"]]
            Pick {
                required property var modelData
                text: modelData[1]
                checked: page.power === modelData[0]
                onClicked: page.power = modelData[0]
            }
        }
        Item { Layout.fillWidth: true }
        QQC2.Label { text: page.service.percent + " %, " + (page.service.plugged ? "plugged in" : "on battery"); color: page.service.plugged ? page.good : page.ink; font.weight: Font.DemiBold }
    }

    // ---- one click for all of it
    GridLayout {
        Layout.fillWidth: true
        visible: page.power === "AC"
        columns: page.width > page.unit * 34 ? 3 : 1
        columnSpacing: page.unit * 0.7
        rowSpacing: columnSpacing
        uniformCellWidths: true
        Repeater {
            model: [["Always ready", "The screen goes off, the PC never sleeps. For downloads and servers.", [600, 900, page.never]],
                ["Normal", "Sleeps after 15 minutes without you.", page.usual.AC], ["Save power", "Screen off after 5 minutes, sleep after 10.", [120, 300, 600]]]
            Pick {
                required property var modelData
                Layout.fillWidth: true
                Layout.fillHeight: true
                text: modelData[0]
                more: modelData[1]
                checked: String(page.now) === String(modelData[2])
                onClicked: page.write(Object.assign({}, page.screen("DimDisplay", modelData[2][0]), page.screen("TurnOffDisplay", modelData[2][1]), page.sleep(modelData[2][2])))
            }
        }
    }

    GridLayout {
        Layout.fillWidth: true
        columns: page.width > page.unit * 72 && page.starts[0] !== "" ? 4 : page.width > page.unit * 52 && page.starts[0] === "" ? 3 : page.width > page.unit * 34 ? 2 : 1
        columnSpacing: page.unit * 0.7
        rowSpacing: columnSpacing
        uniformCellWidths: true
        Card {
            title: "Screen"
            what: "When nobody touches the mouse or keyboard. Videos and games keep the screen on."
            Row { name: "Darker after"; list: page.times(page.now[0]); now: page.now[0]; onChosen: v => page.write(page.screen("DimDisplay", v)) }
            Row { name: "Off after"; list: page.times(page.now[1]); now: page.now[1]; onChosen: v => page.write(page.screen("TurnOffDisplay", v)) }
            Row {
                name: "Off when locked"
                now: parseInt(page.value("Display", "TurnOffDisplayIdleTimeoutWhenLockedSec", "60"))
                list: page.times(now)
                onChosen: v => page.write({ "Display/TurnOffDisplayIdleTimeoutWhenLockedSec": v })
            }
        }
        Card {
            title: "Sleep"
            what: "The PC uses almost no power and is back in seconds, with everything still open. Downloads stop."
            Row { name: "Sleep after"; list: page.times(page.now[2]); now: page.now[2]; onChosen: v => page.write(page.sleep(v)) }
            Row {
                name: "Power button"
                list: [[16, "Ask what to do"], [8, "Shut down"], [1, "Sleep"], [32, "Lock the screen"], [64, "Turn off the screen"], [0, "Do nothing"]]
                now: page.value("SuspendAndShutdown", "PowerButtonAction", 16)
                onChosen: v => page.write({ "SuspendAndShutdown/PowerButtonAction": v })
            }
            Row {
                visible: page.service.lid
                name: "Closing the lid"
                list: [[1, "Sleep"], [64, "Turn off the screen"], [32, "Lock the screen"], [8, "Shut down"], [0, "Do nothing"]]
                now: page.value("SuspendAndShutdown", "LidAction", 1)
                onChosen: v => page.write({ "SuspendAndShutdown/LidAction": v })
            }
        }
        Card {
            title: "Speed"
            what: "Games always get full speed: Game Mode switches it by itself and puts your choice back after."
            Row {
                name: "Outside of games"
                list: [["", "Keep as it is"], ["performance", "Performance"], ["balanced", "Balanced"], ["power-saver", "Save power"]]
                now: page.value("Performance", "PowerProfile", "")
                onChosen: v => page.write({ "Performance/PowerProfile": v })
            }
        }
        Card {
            visible: page.starts[0] !== ""
            title: "Switching the PC on"
            what: "FloppaOS and Windows are both on this PC. The menu lets you choose, and starts one of them by itself."
            Row {
                name: "Starts by itself"
                list: [["floppaos", "FloppaOS"], ["windows", "Windows"], ["ask", "Nothing, always ask"]]
                now: page.starts[0]
                onChosen: v => saved.show(page.service.setStarts(v, parseInt(page.starts[1]) || 5))
            }
            Row {
                visible: page.starts[0] !== "ask"
                name: "The menu waits"
                list: [[2, "2 seconds"], [5, "5 seconds"], [10, "10 seconds"], [30, "30 seconds"]].concat([2, 5, 10, 30].includes(parseInt(now)) ? [] : [[now, now + " seconds"]])
                now: page.starts[1] ?? 5
                onChosen: v => saved.show(page.service.setStarts(page.starts[0], v))
            }
        }
    }

    QQC2.Label {
        id: saved
        property bool ok: true
        function show(ok) { saved.ok = ok; opacity = 1; gone.restart() }
        opacity: 0
        text: ok ? "Saved" : "Could not be saved"
        color: ok ? page.good : page.accent
        Behavior on opacity { NumberAnimation { duration: 150 } }
        Timer { id: gone; interval: 2500; onTriggered: saved.opacity = 0 }
    }
}
