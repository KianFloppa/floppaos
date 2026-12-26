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
    property real room: 0               // height to fill
    readonly property int across: width > unit * 66 ? 3 : width > unit * 42 ? 2 : 1
    // everything grows when there is more room than it needs
    readonly property real u: unit * Math.max(1, Math.min(1.5, across === 3 ? room / (unit * 44) : 1, width / (unit * 24 * across)))
    readonly property var f: service.facts
    readonly property bool known: f.on !== undefined
    readonly property var wish: service.wanted
    readonly property bool on: wish.on ?? f.on === true
    readonly property var s: f.status || ({})
    // what is set comes from the tool at once; what the card does right now comes from the service
    readonly property var t: {
        const live = s.tuning || {}, now = Object.assign({ mode: "off" }, f.tuning || live)
        for (const k of ["watts", "less_mv", "clocks", "fan", "held", "memory_mhz"]) if (live[k] !== undefined) now[k] = live[k]
        return Object.assign(now, wish)
    }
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
    // processor and case fans, when the mainboard lets us
    readonly property var fans: f.fans || { mode: "hot", all: [] }
    readonly property string fanMode: wish.fans ?? fans.mode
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
    readonly property var now: c ? [[c.busy + " %", "busy"], [c.clock + " MHz", "clock"], [c.watts + " W", "power"], [c.heat + " °C", c.spot ? "spot " + c.spot + " °C" : "heat"], [c.rpm + " rpm", "fan"]] : []
    readonly property color warm: !c ? good : c.heat >= 95 || c.spot >= 108 ? bad : c.heat >= 90 || c.spot >= 101 ? wait : good
    // [sign, what it does, color]
    readonly property var mode: {
        const maker = { amd: "AMD MODE", nvidia: "NVIDIA MODE", intel: "INTEL MODE" }[f.maker] || ""
        if (!on) return [maker && maker + " OFF", "Turn on the switch below, then your games get everything this PC has.", dim]
        const when = playing ? "On right now: " : "Ready for the next game: "
        if (f.maker !== "amd") return [maker, when + "performance mode, video memory and processor time for the game" + (fans.all.length ? ", fans" : "") + ".", good]
        if (t.lact) return [maker, "LACT looks after the card instead of Game Mode.", wait]
        if (!tuned) return [maker, "The overclock is off. Turn it on for more FPS.", wait]
        if (!t.ready) return [maker, "Restart the PC once, then everything is on.", wait]
        return [maker, when + `overclock level ${t.step} of ${t.most_step}, highest power limit, game clocks, video memory and processor time for the game` + (fans.all.length ? ", fans" : "") + ".", t.crashed_at ? wait : good]
    }
    readonly property var verdict: {
        const all = during.concat(last, check, tuning)
        const count = x => all.filter(l => Qt.colorEqual(l[3], x)).length
        const b = count(bad), w = count(wait)
        return b ? [b + (b > 1 ? " problems" : " problem"), bad] : w ? [w + (w > 1 ? " things" : " thing") + " could be better", wait] : ["Everything is good", good]
    }

    spacing: u * 0.8

    component Words: QQC2.Label { font.pixelSize: page.u * 0.78 }

    component Line: RowLayout {
        id: line
        required property var modelData
        Layout.fillWidth: true
        spacing: page.u * 0.8
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 0
            Words { Layout.fillWidth: true; text: line.modelData[0]; color: page.ink; font.weight: Font.DemiBold; elide: Text.ElideRight }
            Words { Layout.fillWidth: true; text: line.modelData[1]; color: page.dim; wrapMode: Text.Wrap; textFormat: Text.PlainText }
        }
        Words { Layout.maximumWidth: page.u * 9; text: line.modelData[2]; color: line.modelData[3]; font.weight: Font.DemiBold; wrapMode: Text.Wrap; horizontalAlignment: Text.AlignRight }
    }
    component Pick: QQC2.AbstractButton {
        id: pick
        property bool on: false
        Layout.fillWidth: true
        Layout.preferredWidth: 1
        implicitHeight: page.u * 2.1
        opacity: enabled ? 1 : 0.4
        background: Rectangle {
            radius: 8
            color: pick.on ? Qt.alpha(page.good, 0.18) : Qt.alpha(page.ink, pick.down ? 0.2 : pick.hovered ? 0.13 : 0.07)
            border.color: pick.on || pick.visualFocus ? page.good : Qt.alpha(page.ink, 0.15)
            border.width: pick.on ? 2 : 1
        }
        contentItem: Words { text: pick.text; color: page.ink; font.weight: Font.DemiBold; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight }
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
        implicitHeight: inside.implicitHeight + page.u * 1.6
        ColumnLayout {
            id: inside
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: page.u * 0.8 }
            spacing: page.u * 0.6
            Words { Layout.fillWidth: true; text: part.title; textFormat: Text.PlainText; elide: Text.ElideRight; color: page.ink; font.pixelSize: page.u * 1.05; font.weight: Font.DemiBold }
            ColumnLayout { id: above; Layout.fillWidth: true; spacing: page.u * 0.5; Layout.bottomMargin: implicitHeight > 0 ? 0 : -parent.spacing }   // never "visible: ...children": hidden once, it would stay hidden
            Repeater { id: list; Line {} }
        }
    }

    // which card this PC has, and that everything for it is on
    Rectangle {
        Layout.fillWidth: true
        visible: page.known && page.mode[0] !== ""
        implicitHeight: sign.implicitHeight + page.u * 1.2
        radius: 10
        color: Qt.alpha(page.mode[2], 0.1)
        border.color: Qt.alpha(page.mode[2], 0.55)
        RowLayout {
            id: sign
            anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: page.u * 0.8 }
            spacing: page.u
            Words { text: page.mode[0]; color: page.mode[2]; font.pixelSize: page.u * 1.7; font.weight: Font.Black; font.letterSpacing: page.u * 0.06 }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 0
                Words { Layout.fillWidth: true; elide: Text.ElideRight; text: page.f.name || ""; textFormat: Text.PlainText; color: page.ink; font.pixelSize: page.u; font.weight: Font.DemiBold }
                Words { Layout.fillWidth: true; wrapMode: Text.Wrap; text: page.mode[1]; color: page.dim }
            }
        }
    }
    Flow {
        Layout.fillWidth: true
        spacing: page.u * 1.2
        QQC2.Switch { id: main; font.pixelSize: page.u * 0.78; text: "On with every Steam game"; enabled: page.known; checked: page.on; onClicked: { page.service.act(page.on ? "off" : "on"); checked = Qt.binding(() => page.on) } }
        Words { height: main.height; verticalAlignment: Text.AlignVCenter; font.weight: Font.DemiBold; textFormat: Text.PlainText
            text: !page.known ? "" : !page.on ? "Off" : page.playing ? "On for " + page.s.game : page.f.status ? "Waiting for a game" : "Not running. Restart the PC once."
            color: page.playing && page.on ? page.good : page.on && !page.f.status ? page.wait : page.ink }
        Words { height: main.height; verticalAlignment: Text.AlignVCenter; visible: page.known; text: page.verdict[0]; color: page.verdict[1]; font.weight: Font.DemiBold }
        Words { height: main.height; verticalAlignment: Text.AlignVCenter; visible: text !== ""; text: page.service.note; color: page.wait }
    }
    GridLayout {
        Layout.fillWidth: true
        columns: page.across
        Layout.minimumHeight: page.room - y
        columnSpacing: page.u * 0.7
        rowSpacing: columnSpacing
        uniformCellWidths: true

        Part {
            title: "Overclock"
            visible: page.f.amd === true && page.on && page.s.tuning !== undefined
            lines: page.tuning
            RowLayout {
                Layout.fillWidth: true
                QQC2.Switch { font.pixelSize: page.u * 0.78; text: "Graphics card at full power in games"; enabled: !page.t.lact; checked: page.t.mode !== "off"
                    onClicked: { page.service.act(page.t.mode !== "off" ? "tune off" : "tune power"); checked = Qt.binding(() => page.t.mode !== "off") } }
                QQC2.BusyIndicator { visible: page.service.working; running: visible; implicitWidth: page.u * 1.4; implicitHeight: implicitWidth }
            }
            Words { Layout.fillWidth: true; visible: !page.tuned; wrapMode: Text.Wrap; color: page.dim
                text: page.t.lact ? "LACT is installed and looks after the card. Uninstall it in Apps to use this."
                    : "More power, less voltage and higher clocks while a game runs. The chip stays under 90 °C." }
            Words { Layout.fillWidth: true; visible: page.tuned && !page.t.ready; wrapMode: Text.Wrap; color: page.wait; font.weight: Font.DemiBold
                text: page.service.working ? "Getting it ready. This can take a minute, only this once." : "Restart the PC once, then everything is on." }
            ColumnLayout {
                visible: page.tuned
                Layout.fillWidth: true
                spacing: page.u * 0.5
                readonly property int over: page.tuned ? page.t.step - page.t.full_step : 0
                ColumnLayout {
                    spacing: 0
                    Layout.fillWidth: true
                    Words { font.pixelSize: page.u * 1.5; font.weight: Font.Bold; color: parent.parent.over > 0 ? page.wait : page.good
                        text: page.tuned ? `Level ${page.t.step} of ${page.t.most_step}` : "" }
                    Words { Layout.fillWidth: true; elide: Text.ElideRight; color: page.ink; font.weight: Font.DemiBold
                        text: page.tuned ? (parent.parent.over === 0 ? "Recommended: " : parent.parent.over > 0 ? "Faster, less safe: " : "Slower, safer: ") + `-${page.t.step * 10} mV, +${page.t.step * 40} MHz` : "" }
                }
                RowLayout {                                       // the steps: green up to what most cards run with, yellow above. A click goes there
                    Layout.fillWidth: true
                    spacing: 3
                    Repeater {
                        model: page.tuned ? page.t.most_step : 0
                        QQC2.AbstractButton {
                            id: stage
                            required property int index
                            objectName: "step" + (index + 1)
                            Layout.fillWidth: true
                            implicitHeight: page.u * 1.5
                            onClicked: page.service.act("tune level " + (index + 1))
                            background: Rectangle {
                                radius: 4
                                color: stage.index >= page.t.step ? Qt.alpha(page.ink, stage.hovered ? 0.25 : 0.1) : Qt.alpha(stage.index < page.t.full_step ? page.good : page.wait, stage.hovered ? 0.8 : 1)
                            }
                        }
                    }
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: page.u * 0.4
                    Pick { text: "One step less"; enabled: page.tuned && page.t.step > 0; onClicked: page.service.act("tune level " + (page.t.step - 1)) }
                    Pick { text: "Recommended"; on: page.t.step === page.t.full_step; onClicked: page.service.act("tune level " + page.t.full_step) }
                    Pick { text: "One step more"; enabled: page.tuned && page.t.step < page.t.most_step; onClicked: page.service.act("tune level " + (page.t.step + 1)) }
                }
                QQC2.Switch { font.pixelSize: page.u * 0.78; text: "Faster video memory (try it)"; checked: page.t.memory === true
                    onClicked: { page.service.act(page.t.memory === true ? "tune memory off" : "tune memory on"); checked = Qt.binding(() => page.t.memory === true) } }
                Words { Layout.fillWidth: true; wrapMode: Text.Wrap; color: page.playing ? page.wait : page.dim
                    text: page.playing ? "Changes count from the next game on." : "Only while a game runs, under 90 °C, and never weaker by itself. More to the right is faster, until games crash: every card is different. Go up one step at a time." }
            }
            RowLayout {
                Layout.fillWidth: true
                visible: page.now.length > 0
                spacing: page.u * 0.6
                Repeater {
                    model: page.now
                    ColumnLayout {
                        id: number
                        required property var modelData
                        required property int index
                        spacing: 0
                        Layout.fillWidth: true
                        Words { text: number.modelData[0]; color: number.index === 3 ? page.warm : page.ink; font.weight: Font.DemiBold; font.pixelSize: page.u }
                        Words { text: number.modelData[1]; color: page.dim; font.pixelSize: page.u * 0.7 }
                    }
                }
            }
        }
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.alignment: Qt.AlignTop
            spacing: page.u * 0.7
            Part {
                title: page.s.last ? "Last game: " + page.s.last.game : "Your last game"
                lines: page.last
                Words { Layout.fillWidth: true; visible: !page.last.length; wrapMode: Text.Wrap; color: page.dim; text: "Play a Steam game for a few minutes, then its numbers are here." }
            }
            Part {
                title: "Processor and case fans"
                visible: page.on
                Words { Layout.fillWidth: true; wrapMode: Text.Wrap; color: page.dim
                    text: !page.fans.all.length ? "This mainboard doesn't let Linux set its fans. Its own fan settings are in the BIOS, for example as Q-Fan or Smart Fan."
                        : page.fanMode === "bios" ? "The BIOS decides alone."
                        : page.fanMode === "full" ? "At the top for as long as a game runs. Loud, but as cool as it gets."
                        : `The BIOS decides, but from ${page.fans.hot} °C on they go to the top at once, before the processor slows itself down.` }
                RowLayout {
                    visible: page.fans.all.length > 0
                    Layout.fillWidth: true
                    spacing: page.u * 0.4
                    Pick { text: "When it gets hot"; on: page.fanMode === "hot"; onClicked: page.service.act("fans hot") }
                    Pick { text: "Always full"; on: page.fanMode === "full"; onClicked: page.service.act("fans full") }
                    Pick { text: "BIOS"; on: page.fanMode === "bios"; onClicked: page.service.act("fans bios") }
                }
                Words { Layout.fillWidth: true; visible: page.fans.all.length > 0; wrapMode: Text.Wrap; color: page.ink; font.weight: Font.DemiBold
                    text: `Processor ${page.f.cpu || 0} °C, fans ` + page.fans.all.map(x => `${x[0]} rpm (${x[1]} %)`).join(", ") }
            }
        }
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.alignment: Qt.AlignTop
            spacing: page.u * 0.7
            Part { title: "Could something be faster?"; lines: page.check }
            Part { title: "While you play"; visible: page.during.length > 0; lines: page.during }
        }
    }
}
