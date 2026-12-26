// SPDX-License-Identifier: GPL-2.0-or-later
// What is on the Game Mode page. Only Qt's own parts, so it can be looked at without KDE (test.py).
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

ColumnLayout {
    id: page
    required property var service       // gamemode.cpp
    property color ink
    property color dim
    property color good
    property color wait
    property color bad
    property real unit: 18
    readonly property var f: service.facts
    readonly property bool known: f.on !== undefined
    readonly property bool on: f.on === true
    readonly property var s: f.status || ({})
    readonly property var t: s.tuning || ({ mode: "off" })
    readonly property var c: f.card || null
    readonly property bool playing: !!s.game
    readonly property bool tuned: t.mode !== "off" && !t.lact && t.step !== undefined

    // every line: [name, what it is, state, color]
    readonly property var during: {
        if (!on || !f.status) return []
        const st = key => s[key] ? ["On", good] : playing ? ["Could not be switched on", bad] : ["Ready", good]
        const gb = Math.round((s.vram_bytes || 0) / 1073741824)
        const l = [["Performance mode", "Asks Power for Performance while you play. After the game your own choice is back.", ...st("power")],
            s.cpu_notices_split_locks ? ["No kernel brake", "Linux slows some Windows games down on purpose, a protection meant for servers.", ...st("split_lock")]
                                      : ["No kernel brake", "Some newer processors slow certain games down on purpose. Yours does not.", "Not needed", good],
            gb ? ["Video memory for the game", `When the ${gb} GB are full, other programs make room, not the game.`, ...st("vram")]
               : ["Video memory for the game", "This graphics card or Linux version can't protect it.", "Not available", dim]]
        if (s.first) l.push(["Processor time first", "When every core is busy, the game gets three times as much as any other program.", "On", good])
        if (s.x3d) l.push(["X3D cache first", "The game runs on the half of the processor with the big cache.", "On", good])
        return l
    }
    readonly property var last: {
        const l = [], g = s.last
        if (g) {
            const seen = `Graphics card ${g.gpu} % busy. `
            if (g.gpu >= 93) l.push(["What limits your FPS", seen + "It does all it can. That is how it should be.", "Graphics card", good])
            else if (g.gpu >= 80) l.push(["What limits your FPS", seen + "Both are well used.", "Balanced", good])
            else l.push(["What limits your FPS", seen + "It waits: for the processor, or because of an FPS limit you set." + (g.cpu_heat >= 85 ? "" : " For the processor, faster RAM settings help most."), "Processor or FPS limit", wait])
            if (g.mhz) l.push(["Clock and power", "Of the graphics card, on average.", `${g.mhz} MHz, ${g.watts} W`, good])
            const spot = g.spot_hot || 0
            // AMD's own limit for the hottest spot is about 110 °C, there the card slows down
            const gh = g.gpu_hot >= 95 || spot >= 108 ? 2 : g.gpu_hot >= 90 || spot >= 101 ? 1 : 0
            l.push(["Graphics card heat", ["Cool enough to keep its speed.", "Warm. More air for the case helps it to stay fast.", "Too hot: it slows itself down. Clean the cooler and give the case more air."][gh],
                `${g.gpu_hot} °C` + (spot ? `, spot ${spot} °C` : ""), [good, wait, bad][gh]])
            if (g.cpu_hot) {
                const ch = g.cpu_heat >= 94 ? 2 : g.cpu_heat >= 85 ? 1 : 0
                l.push(["Processor heat", ["Cool enough to keep its speed.", "Close to its limit, usually 95 °C. A better or cleaner cooler can give FPS.", "At its limit: it slows itself down. Check that the cooler sits tight and its fan runs."][ch],
                    `${g.cpu_heat} °C, up to ${g.cpu_hot} °C`, [good, wait, bad][ch]])
            }
        }
        const k = f.crash
        if (k && Date.now() / 1000 - k.time < 7 * 86400) {
            const what = `${k.game === "Discovery" ? "THE FINALS" : k.game}, ${Qt.formatDateTime(new Date(k.time * 1000), "dd.MM. hh:mm")}. `
            l.push(k.card ? ["Last crash", what + "Its report names the graphics card. If this comes back, use less tuning.", "Graphics card", bad]
                          : ["Last crash", what + "Its report doesn't name the graphics card, so it is most likely the game itself.", "The game", wait])
        }
        return l
    }
    readonly property var check: {
        if (!known) return []
        const l = [], b = f.slot
        if (b) {
            l.push(b.bar ? ["Resizable BAR", "The processor reaches the whole video memory at once.", "On", good]
                         : ["Resizable BAR", "Free FPS in many games. Turn on \"Above 4G Decoding\" and \"Resizable BAR\" (or \"Smart Access Memory\") in the PC's settings (BIOS).", "Off", wait])
            if (b.lanes > 0 && b.lanes < 8 && b.most >= 8) l.push(["Graphics card slot", `The card only has ${b.lanes} lanes there. Put it into the top long slot and push it in fully.`, "Slow", bad])
            else if (b.lanes > 0) l.push(["Graphics card slot", `Connected with ${b.lanes} lanes.`, "OK", good])
        }
        const ram = (s.ram || []).filter(m => m[2])
        if (ram.length) {
            const [kind, can, now] = ram[0], profile = "the RAM profile (\"EXPO\", \"XMP\" or \"DOCP\") in the PC's settings (BIOS)"
            if (ram.length === 1 && !kind.startsWith("LP")) l.push(["RAM", `Only one module: ${kind} at ${now} MT/s. A second one of the same kind doubles its speed.`, "Slow", wait])
            else if (now < can * 0.97) l.push(["RAM", `Runs at ${now} MT/s, but can do ${can}. Turn on ${profile}.`, "Slow", wait])
            else if (kind === "DDR5" && now <= 5600 || kind === "DDR4" && now <= 2666) l.push(["RAM", `Runs at ${now} MT/s, a basic speed. If its box or sticker says more, turn on ${profile}.`, "Check", wait])
            else l.push(["RAM", `${kind} at ${now} MT/s.`, "OK", good])
        }
        for (const m of service.screens)
            l.push(m.now < m.best * 0.95 ? [`Monitor ${m.name}`, `Shows ${Math.round(m.now)} Hz, but can do ${Math.round(m.best)}. Change it under Display.`, "Slow", wait]
                                         : [`Monitor ${m.name}`, `${Math.round(m.now)} Hz, the most it can do at this size.`, "OK", good])
        l.push(f.ntsync ? ["Windows timing (ntsync)", "Linux does the timing of Windows games itself.", "On", good] : ["Windows timing (ntsync)", "Loads at the next start of the PC.", "After the next restart", wait])
        return l
    }
    // The numbers come from the card itself
    readonly property var tuning: {
        if (!c || !tuned) return []
        const l = [], active = t.clocks || t.watts > 0, later = ["After the next restart", wait], ready = ["Ready", good]
        const say = (text, fine) => !t.ready ? later : active ? [text, fine ? good : wait] : ready
        if (t.crashed_at) l.push(["Last crash with tuning", `At ${t.crashed_at * 10} mV less and ${t.crashed_at * 40} MHz more, the card hung, the PC went off or the crash report named the card. Nothing was changed. If it comes back, go one step down.`,
            t.crashed_at === t.step ? "At this level" : t.crashed_at < t.step ? "At a lower level" : "At a higher level", t.crashed_at <= t.step ? bad : wait])
        const normal = c.normal || c.cap
        if (normal) l.push(["Power limit", c.most > normal ? `Normally ${normal} W, in games up to ${c.most} W (${Math.round(100 * (c.most - normal) / normal)} % more).` : `${normal} W is already the most this card allows.`, ...say(`${c.cap} W now`, c.cap > normal || c.most <= normal)])
        l.push(t.ready && c.mv === null ? ["Voltage", "This card can't change it.", "Not available", dim] : ["Voltage", "Less voltage leaves more room for higher clocks.", ...say(`${c.mv} mV now`, c.mv < 0)])
        if (c.mhz !== null) l.push(["Highest clock", "It goes that much higher when power and heat allow it.", ...say(`+${c.mhz} MHz now`, c.mhz > 0)])
        if (t.memory) l.push(["Faster video memory", "About 4 % more. If FPS drop or the picture flickers, turn it off.", ...say(`+${t.memory_mhz} MHz now`, t.memory_mhz > 0)])
        l.push(["Game clocks", "The card keeps its clocks up between frames instead of saving power.", ...(t.clocks ? ["On", good] : active ? ["Set by hand", dim] : ready)])
        return l
    }
    readonly property var now: c ? [[c.busy + " %", "busy"], [c.clock + " MHz", "clock"], [c.watts + " W", "power"], [c.heat + " °C", c.spot ? "hottest spot " + c.spot + " °C" : "heat"], [c.rpm + " rpm", "fan"]] : []
    readonly property color warm: !c ? good : c.heat >= 95 || c.spot >= 108 ? bad : c.heat >= 90 || c.spot >= 101 ? wait : good
    readonly property var verdict: {
        const all = during.concat(last, check, tuning)
        const count = x => all.filter(l => Qt.colorEqual(l[3], x)).length
        const b = count(bad), w = count(wait)
        return b ? [b + (b > 1 ? " problems" : " problem"), bad] : w ? [w + (w > 1 ? " things" : " thing") + " could be better", wait] : ["Everything is good", good]
    }

    spacing: unit * 0.8

    component Line: RowLayout {
        id: line
        required property var modelData
        Layout.fillWidth: true
        spacing: page.unit * 0.8
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 0
            QQC2.Label { Layout.fillWidth: true; text: line.modelData[0]; color: page.ink; font.weight: Font.DemiBold; elide: Text.ElideRight }
            QQC2.Label { Layout.fillWidth: true; text: line.modelData[1]; color: page.dim; wrapMode: Text.Wrap; textFormat: Text.PlainText }
        }
        QQC2.Label { Layout.maximumWidth: page.unit * 9; text: line.modelData[2]; color: line.modelData[3]; font.weight: Font.DemiBold; wrapMode: Text.Wrap; horizontalAlignment: Text.AlignRight }
    }
    component Part: Rectangle {
        id: part
        property string title
        property alias lines: list.model
        default property alias content: above.data
        radius: 10
        color: Qt.alpha(page.ink, 0.045)
        border.color: Qt.alpha(page.ink, 0.12)
        Layout.fillWidth: true
        Layout.fillHeight: true
        Layout.alignment: Qt.AlignTop
        implicitHeight: inside.implicitHeight + page.unit * 1.6
        ColumnLayout {
            id: inside
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: page.unit * 0.8 }
            spacing: page.unit * 0.6
            QQC2.Label { Layout.fillWidth: true; text: part.title; textFormat: Text.PlainText; elide: Text.ElideRight; color: page.ink; font.pixelSize: page.unit; font.weight: Font.DemiBold }
            ColumnLayout { id: above; Layout.fillWidth: true; spacing: page.unit * 0.5; visible: children.length > 0 }
            Repeater { id: list; Line {} }
        }
    }

    Flow {
        Layout.fillWidth: true
        spacing: page.unit * 1.2
        QQC2.Switch { id: main; text: "On with every Steam game"; enabled: page.known && !page.service.working; checked: page.on; onClicked: { page.service.act(page.on ? "off" : "on"); checked = Qt.binding(() => page.on) } }
        QQC2.Label { height: main.height; verticalAlignment: Text.AlignVCenter; font.weight: Font.DemiBold; textFormat: Text.PlainText
            text: !page.known ? "" : !page.on ? "Off" : page.playing ? "On for " + page.s.game : page.f.status ? "Waiting for a game" : "Not running. Restart the PC once."
            color: page.playing && page.on ? page.good : page.on && !page.f.status ? page.wait : page.ink }
        QQC2.Label { height: main.height; verticalAlignment: Text.AlignVCenter; visible: page.known; text: page.verdict[0]; color: page.verdict[1]; font.weight: Font.DemiBold }
        QQC2.Label { height: main.height; verticalAlignment: Text.AlignVCenter; visible: text !== ""; text: page.service.note; color: page.wait }
    }
    GridLayout {
        Layout.fillWidth: true
        columns: page.width > page.unit * 66 ? 3 : page.width > page.unit * 42 ? 2 : 1
        columnSpacing: page.unit * 0.7
        rowSpacing: columnSpacing
        uniformCellWidths: true

        Part {
            title: "Graphics card tuning"
            visible: page.f.amd === true && page.on && page.s.tuning !== undefined
            lines: page.tuning
            QQC2.Switch { id: full; text: "Full speed"; enabled: !page.service.working && !page.t.lact; checked: page.t.mode !== "off"
                onClicked: { page.service.act(page.t.mode !== "off" ? "tune off" : "tune power"); checked = Qt.binding(() => page.t.mode !== "off") } }
            QQC2.Label { Layout.fillWidth: true; wrapMode: Text.Wrap; color: page.dim
                text: page.t.lact ? "LACT is installed and looks after the card. Uninstall it in Apps to use this."
                    : page.tuned ? "Only while a game runs. The chip stays under 90 °C. It never gets weaker by itself. Every card is different: go up one step at a time while your games stay stable."
                    : "More power, less voltage and higher clocks while a game runs. The chip stays under 90 °C." }
            QQC2.Label { Layout.fillWidth: true; visible: page.tuned && !page.t.ready; wrapMode: Text.Wrap; color: page.wait; font.weight: Font.DemiBold; text: "Restart the PC once, then everything is on." }
            ColumnLayout {
                visible: page.tuned
                Layout.fillWidth: true
                spacing: page.unit * 0.5
                QQC2.Label { Layout.fillWidth: true; wrapMode: Text.Wrap; font.weight: Font.DemiBold; color: page.t.step >= page.t.full_step ? page.good : page.wait
                    readonly property int over: page.tuned ? page.t.step - page.t.full_step : 0
                    text: page.tuned ? (over === 0 ? "Full speed" : over > 0 ? "Full speed +" + over : "Weaker than Full speed (" + over + ")") + `: ${page.t.next_mv} mV less, ${page.t.next_mhz} MHz more` : "" }
                RowLayout {                                       // the steps as a bar: green up to Full speed, yellow above
                    Layout.fillWidth: true
                    spacing: 3
                    Repeater {
                        model: page.tuned ? page.t.most_step : 0
                        Rectangle {
                            required property int index
                            Layout.fillWidth: true
                            implicitHeight: page.unit * 0.4
                            radius: 2
                            color: index >= page.t.step ? Qt.alpha(page.ink, 0.12) : index < page.t.full_step ? page.good : page.wait
                        }
                    }
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: page.unit * 0.4
                    enabled: !page.service.working
                    QQC2.Button { text: "One step less"; enabled: page.tuned && page.t.step > 0; onClicked: page.service.act("tune back") }
                    QQC2.Button { text: "One step more"; enabled: page.tuned && page.t.step < page.t.most_step; onClicked: page.service.act("tune more") }
                    QQC2.Button { text: "Back to Full speed"; visible: page.tuned && page.t.step !== page.t.full_step; onClicked: page.service.act("tune full") }
                }
                QQC2.Switch { text: "Faster video memory (try it)"; enabled: !page.service.working; checked: page.t.memory === true
                    onClicked: { page.service.act("tune memory"); checked = Qt.binding(() => page.t.memory === true) } }
            }
            Flow {
                Layout.fillWidth: true
                visible: page.now.length > 0
                spacing: page.unit
                Repeater {
                    model: page.now
                    Column {
                        id: number
                        required property var modelData
                        required property int index
                        QQC2.Label { text: number.modelData[0]; color: number.index === 3 ? page.warm : page.ink; font.weight: Font.DemiBold; font.pixelSize: page.unit }
                        QQC2.Label { text: number.modelData[1]; color: page.dim }
                    }
                }
            }
        }
        Part {
            title: page.s.last ? "Last game: " + page.s.last.game : "Your last game"
            lines: page.last
            QQC2.Label { Layout.fillWidth: true; visible: !page.last.length; wrapMode: Text.Wrap; color: page.dim; text: "Play a Steam game for a few minutes, then its numbers are here." }
        }
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.alignment: Qt.AlignTop
            spacing: page.unit * 0.7
            Part { title: "While you play"; visible: page.during.length > 0; lines: page.during; Layout.fillHeight: false }
            Part { title: "Could something be faster?"; lines: page.check }
        }
    }
}
