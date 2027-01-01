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
    readonly property real u: unit * Math.max(1, Math.min(1.5, across === 3 ? room / (unit * 44) : 1, width / (unit * 24 * across))) * less
    // a little too high for the window: a little smaller, so nothing has to be scrolled for one line. Much too high: it stays readable
    // Only ever smaller, until the window really gets another size: a scroll bar that comes or goes, or a number that gets longer,
    // must not start it all over, or the page changes its size forever (tools/fit-test.py)
    property real less: 1
    property bool tooLong: false        // has to be scrolled: main.qml shows the bar for that, never by itself
    property real fitWide: 0
    property real fitHigh: 0
    readonly property real over: room > 0 ? implicitHeight - room : 0
    function tighten() {
        if (over <= 0.5) return
        if (less * room / implicitHeight > 0.74) less *= room / implicitHeight * 0.995
        else tooLong = true
    }
    function refit() { fitWide = width; fitHigh = room; less = 1; tooLong = false; Qt.callLater(tighten) }
    function sized() { if (Math.abs(width - fitWide) > unit * 2 || Math.abs(room - fitHigh) > unit * 2) refit() }
    onOverChanged: if (over > 0.5) Qt.callLater(tighten); else if (over < -unit * 4) tooLong = false
    onRoomChanged: sized()
    onWidthChanged: sized()
    onNetworkChanged: refit()
    readonly property var f: service.facts
    readonly property bool known: f.on !== undefined
    readonly property var wish: service.wanted
    readonly property bool on: wish.on ?? f.on === true
    readonly property var s: f.status || ({})
    // what is set comes from the tool at once; what the card does right now comes from the service
    readonly property var t: {
        const live = s.tuning || {}, now = Object.assign({ mode: "off" }, f.tuning || live)
        for (const k of ["normal_w", "most_w", "more_mhz", "watts", "less_mv", "clocks", "fan", "held", "memory_mhz"]) if (live[k] !== undefined) now[k] = live[k]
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
            gb ? ["Video memory for the game", `When the ${gb} GB are full, other programs make room, not the game.${s.calm ? " Linux tidies up its memory after the game." : ""}`, ...st("vram")]
               : ["Video memory for the game", "This graphics card or Linux version can't protect it.", "Not available", dim]]
        if (s.first) l.push(["Processor time first", (s.quiet ? `${s.quiet} open app${s.quiet > 1 ? "s" : ""} only get${s.quiet > 1 ? "" : "s"} what the game leaves. ` : "The game gets three times as much as any other program. ") + "Voice, stream and music don't wait.", "On", good])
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
            if (g.others) {
                const sum = Math.round(g.others.reduce((n, o) => n + o[1], 0)), who = g.others.map(o => `${o[0]} ${Math.round(o[1] * 10) / 10} %`).join(", ")
                l.push(["Other programs on the graphics card", sum < 1 ? "Almost nothing. The game has the card for itself." : who + ". When the card is full, your game misses this part." + (sum >= 8 ? " Closing what you don't need gives FPS." : ""), `${sum} %`, sum >= 8 ? wait : good])
            }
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
    readonly property var names: ["Ultra efficient", "Efficient", "Recommended", "Overclocked", "Maximum"]
    readonly property var stages: t.levels || []        // [mV less, MHz more, percent of the power or 0: all]
    // what a level is on this card: "-40 mV, +50 MHz, full power"
    function offsets(level) {
        const l = stages[level - 1]
        return !l ? "" : [l[0] && `-${l[0]} mV`, l[1] && `${l[1] > 0 ? "+" : ""}${l[1]} MHz`, l[2] ? l[2] + " % power" : "full power"].filter(x => x).join(", ")
    }
    // The numbers come from the card itself
    readonly property var tuning: {
        if (!tuned || !c && !t.nvidia) return []
        const l = [], active = t.clocks || t.watts > 0, later = ["After the next restart", wait], ready = ["Ready", good]
        const say = (text, fine) => !t.ready ? later : active ? [text, fine ? good : wait] : ready
        if (t.crashed_at) l.push(["Last crash with tuning", `At "${names[t.crashed_at - 1]}" the card hung, the PC went off or the crash report named the card. Nothing was changed. If it comes back, go one level down.`,
            t.crashed_at === t.step ? "At this level" : t.crashed_at < t.step ? "At a lower level" : "At a higher level", t.crashed_at <= t.step ? bad : wait])
        if (t.nvidia) {
            l.push(["Power limit", !t.watts ? (stages[t.step - 1] || [])[2] ? "Lower than normal, for less heat and noise." : "Goes to the most this card allows." : t.most_w < t.normal_w ? `Normally ${t.normal_w} W, in games ${t.most_w} W.` : t.most_w > t.normal_w ? `Normally ${t.normal_w} W, in games up to ${t.most_w} W.` : `${t.normal_w} W is already the most this card allows.`, ...say(`${t.watts} W now`, true)])
            l.push(["Higher clock", "At the same voltage, so every watt gives more speed.", ...say(`+${t.more_mhz} MHz now`, t.more_mhz > 0)])
            if (t.memory) l.push(["Faster video memory", "If FPS drop or the picture flickers, turn it off.", ...say(`+${t.memory_mhz} MHz now`, t.memory_mhz > 0)])
            return l
        }
        const normal = c.normal || c.cap
        if (normal) l.push(["Power limit", (stages[t.step - 1] || [])[2] ? `Normally ${normal} W. This level takes less, for less heat and noise.` : c.most > normal ? `Normally ${normal} W, in games up to ${c.most} W (${Math.round(100 * (c.most - normal) / normal)} % more).` : `${normal} W is already the most this card allows.`, ...say(`${c.cap} W now`, c.cap !== normal || c.most <= normal)])
        l.push(t.ready && c.mv === null ? ["Voltage", "This card can't change it.", "Not available", dim] : ["Voltage", "Less voltage leaves more room for higher clocks.", ...say(`${c.mv} mV now`, c.mv < 0)])
        if (c.mhz !== null) l.push(["Highest clock", c.mhz < 0 ? "It ends a little earlier, where the last MHz cost the most power." : c.mhz > 0 ? "It goes that much higher when power and heat allow it." : "As the card comes. Less voltage makes it faster by itself.", ...say(c.mhz ? `${c.mhz > 0 ? "+" : ""}${c.mhz} MHz now` : "Normal", true)])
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
        if (f.maker !== "amd" && f.maker !== "nvidia") return [maker, when + "performance mode, video memory and processor time for the game" + (fans.all.length ? ", fans" : "") + ".", good]
        if (t.lact) return [maker, "LACT looks after the card instead of Game Mode.", wait]
        if (!tuned) return [maker, "The overclock is off. Turn it on for more FPS.", wait]
        if (!t.ready) return [maker, "Restart the PC once, then everything is on.", wait]
        return [maker, when + `tuning "${names[t.step - 1]}", ${f.maker === "amd" ? "game clocks, " : ""}video memory and processor time for the game` + (fans.all.length ? ", fans" : "") + ".", t.crashed_at ? wait : good]
    }
    // ---- more FPS for this PC (fps-test.rs)
    readonly property var extra: f.extra || ({ on: [] })
    readonly property var xt: extra.test || ({ state: "", found: [] })
    readonly property bool searching: wish.extra !== undefined ? wish.extra === "test" : extra.fresh === true && (xt.state === "wait" || xt.state === "run")
    readonly property var xNames: ({ cores: ["Other apps on two cores", "The rest of the processor belongs to the game alone."], awake: ["Cores stay awake", "No core falls into deep sleep while you play."] })
    readonly property var xLines: {
        const found = (xt.found || []).filter(r => xNames[r.idea])
        const l = found.map(r => [xNames[r.idea][0], xNames[r.idea][1], r.word === "none" ? "Not measured" : r.kept ? `${r.fps >= 0 ? "+" : ""}${r.fps} % FPS, slowest ${r.low >= 0 ? "+" : ""}${r.low} %` : "No gain, stays off", r.kept ? good : dim])
        return l.concat((extra.on || []).filter(k => xNames[k] && !found.some(r => r.idea === k)).map(k => [...xNames[k], "On", good]))
    }
    readonly property string xText: searching ? (xt.state === "run" ? `Measuring, ${Math.round(100 * xt.step / Math.max(1, xt.of))} %. Stay in the game, about ${Math.max(1, Math.round((xt.of - xt.step) * 32 / 60))} more minutes.`
            : xt.why === "game" ? "Your game is there. Measuring begins in a moment." : "Start your game now and go to a quiet spot, like the practice range. Turn off its FPS limit and V-Sync.")
        : xt.state === "done" ? ((xt.found || []).some(r => r.kept) ? "Found more FPS. It is on in every game from now on." : "Your PC already gives all it can with these. Nothing was changed.")
        : xt.why ? xt.why + " Start it again when you like." : "Measures in your own game what really brings FPS on this PC, and keeps only that. Takes about 10 minutes, picture quality stays the same."
    // ---- the network part (/usr/lib/floppaos/gamenet)
    property bool network: false            // which half of the page is open
    readonly property var n: f.net || ({})
    readonly property string netMode: wish.net_order !== undefined ? "own" : wish.net_mode ?? n.mode ?? "both"
    readonly property bool hold: wish.net_hold !== undefined ? wish.net_hold === "on" : n.hold === true
    readonly property bool testing: wish.net_test !== undefined
    readonly property var order: {          // [key, name]
        const all = (n.known || []).concat(n.apps || [], n.order || []), name = k => (all.find(a => a[0] === k) || [k, k])[1]
        const o = wish.net_order !== undefined ? wish.net_order.split(",") : netMode === "own" ? (n.order || []).map(a => a[0]) : netMode === "both" ? ["game", "voice", "stream"] : netMode === "game" ? ["game", "voice"] : []
        return o.map(k => [k, name(k)])
    }
    readonly property var more: (n.known || []).concat(n.apps || []).filter(a => !order.some(o => o[0] === a[0])).slice(0, 8)
    function move(i, by) {
        const o = order.map(a => a[0]), k = o.splice(i, 1)[0]
        if (by) o.splice(i + by, 0, k)
        service.act("net order " + o.join(","))
    }
    readonly property bool greedy: netMode === "own" && order.length > 0 && !["game", "voice", "stream"].includes(order[0][0])
    readonly property var setUp: {
        const l = [], live = n.live, stopped = netMode === "off" || !on
        if (stopped || !n.mode) return l
        if (!n.online) return [["Internet", "No connection was found.", "Offline", bad]]
        l.push(n.wifi ? ["Wi-Fi", n.signal ? (n.signal >= -60 ? "A strong signal." : n.signal >= -70 ? "The signal is fair. Closer to the router, or a cable, gives a steadier ping." : "The signal is weak: that causes lag nobody can put in order. Use a cable, or go closer to the router.") : "Found by itself. A cable is steadier.", n.signal ? `${n.signal} dBm` : "Found", !n.signal || n.signal >= -60 ? good : n.signal >= -70 ? wait : bad]
                      : ["Cable", "Found by itself. The best way to play.", "Found", good])
        l.push(n.wifi ? ["Wi-Fi stays awake", "Its power saving makes packets wait. Off while you play. Your game also goes first in the air.", live && live.wifi_awake === false ? "Not possible" : "On", live && live.wifi_awake === false ? dim : good]
                      : ["Network card without waiting", "It reports every packet at once and doesn't fall asleep in between, when the card allows it.", live && (live.awake || live.card !== null && live.card !== undefined) ? "On" : live ? "Not needed" : "Ready", good])
        // the line gives less than measured: the queue follows it (gamenet.rs, Side)
        const slower = live && live.fit && Math.min(...live.fit) < 97 ? `Line at ${Math.min(...live.fit)} %` : ""
        l.push(["Room for your apps", slower ? "Your line is slower than measured right now. Followed by itself, so your ping stays low." : "A little of the line stays free (8 % up, 10 % down), so nothing waits in the router.", !n.line ? "After the line test" : live ? (live.shaped ? slower || "On" : "Not possible") : "Ready", !n.line || live && !live.shaped ? wait : good])
        return l
    }
    // the sign at the top, while this half is open: what is chosen and what it does right now
    readonly property var modeName: ({ both: "Game and stream", game: "Game only", own: "Custom", off: "Off" })
    readonly property var netSign: {
        const m = modeName[netMode]
        if (!on) return ["NETWORK OFF", "Game Mode is off", "Turn on the switch below.", dim]
        if (netMode === "off") return ["NETWORK OFF", m, "Your internet stays as it is, also in games.", dim]
        if (n.live && n.live.shaped) return ["NETWORK OPTIMIZED", m, "On right now for " + n.live.game + ".", good]
        if (!n.line) return ["NETWORK NOT READY", m, "Test your line once below, then your apps can take turns.", wait]
        return ["NETWORK READY", m, "Saved. It turns on by itself with your next Steam game.", good]
    }
    readonly property var sign: network ? netSign : [mode[0], f.name || "", mode[1], mode[2]]
    readonly property var ping: n.live ? n.live.ping : n.last ? n.last.ping : null
    function ms(x) { return x <= 35 ? good : x <= 70 ? wait : bad }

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
            color: pick.on ? Qt.alpha(page.good, 0.28) : Qt.alpha(page.ink, pick.down ? 0.2 : pick.hovered ? 0.13 : 0.07)
            border.color: pick.on || pick.visualFocus ? page.good : Qt.alpha(page.ink, 0.15)
            border.width: pick.on ? 2 : 1
        }
        contentItem: Words { text: pick.text; color: pick.on ? page.good : page.ink; font.weight: Font.DemiBold; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight }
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
        Layout.minimumHeight: implicitHeight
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
        visible: page.known && page.sign[0] !== ""
        implicitHeight: sign.implicitHeight + page.u * 1.2
        radius: 10
        color: Qt.alpha(page.sign[3], 0.1)
        border.color: Qt.alpha(page.sign[3], 0.55)
        RowLayout {
            id: sign
            anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: page.u * 0.8 }
            spacing: page.u
            Words { text: page.sign[0]; color: page.sign[3]; font.pixelSize: page.u * 1.7; font.weight: Font.Black; font.letterSpacing: page.u * 0.06 }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 0
                Words { Layout.fillWidth: true; elide: Text.ElideRight; text: page.sign[1]; textFormat: Text.PlainText; color: page.ink; font.pixelSize: page.u; font.weight: Font.DemiBold }
                Words { Layout.fillWidth: true; wrapMode: Text.Wrap; text: page.sign[2]; color: page.dim }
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
        Words { height: main.height; verticalAlignment: Text.AlignVCenter; visible: page.known && !page.network; text: page.verdict[0]; color: page.verdict[1]; font.weight: Font.DemiBold }
        Words { height: main.height; verticalAlignment: Text.AlignVCenter; visible: text !== ""; text: page.service.note; color: page.wait }
    }
    RowLayout {
        visible: page.known && page.n.mode !== undefined
        Layout.maximumWidth: page.u * 24
        spacing: page.u * 0.4
        Pick { text: "This PC"; on: !page.network; onClicked: page.network = false }
        Pick { text: "Network"; on: page.network; onClicked: page.network = true }
    }
    GridLayout {
        visible: page.network && page.n.mode !== undefined
        Layout.fillWidth: true
        columns: page.across
        Layout.minimumHeight: Math.max(implicitHeight, page.room - y)
        columnSpacing: page.u * 0.7
        rowSpacing: columnSpacing
        uniformCellWidths: true
        enabled: page.on

        Part {
            title: "Who goes first"
            GridLayout {
                Layout.fillWidth: true
                columns: 2
                columnSpacing: page.u * 0.4
                rowSpacing: columnSpacing
                Pick { text: "Game and stream"; on: page.netMode === "both"; onClicked: page.service.act("net mode both") }
                Pick { text: "Game only"; on: page.netMode === "game"; onClicked: page.service.act("net mode game") }
                Pick { text: "Custom"; on: page.netMode === "own"; onClicked: page.service.act("net mode own") }
                Pick { text: "Off"; on: page.netMode === "off"; onClicked: page.service.act("net mode off") }
            }
            Words { Layout.fillWidth: true; wrapMode: Text.Wrap; color: page.dim
                text: ({ both: "Recommended. The game always goes first, and your stream keeps its share. Works without setting anything up.", game: "The game and voice chat go first. A stream has to share with everything else.",
                    own: "You choose. The app on top always goes first.", off: "Nothing about your internet is changed." })[page.netMode] }
            Repeater {
                model: page.order
                RowLayout {
                    id: app
                    required property var modelData
                    required property int index
                    Layout.fillWidth: true
                    spacing: page.u * 0.4
                    Words { Layout.preferredWidth: page.u * 1.4; text: app.index + 1; color: page.good; font.pixelSize: page.u * 1.2; font.weight: Font.Bold; horizontalAlignment: Text.AlignHCenter }
                    Words { Layout.fillWidth: true; text: app.modelData[1]; textFormat: Text.PlainText; elide: Text.ElideRight; color: page.ink; font.weight: Font.DemiBold }
                    Pick { visible: page.netMode === "own"; Layout.fillWidth: false; Layout.preferredWidth: page.u * 3.2; objectName: "up" + app.index; text: "Up"; enabled: app.index > 0; onClicked: page.move(app.index, -1) }
                    Pick { visible: page.netMode === "own"; Layout.fillWidth: false; Layout.preferredWidth: page.u * 3.8; text: "Down"; enabled: app.index < page.order.length - 1; onClicked: page.move(app.index, 1) }
                    Pick { visible: page.netMode === "own"; Layout.fillWidth: false; Layout.preferredWidth: page.u * 4.6; text: "Remove"; enabled: page.order.length > 1; onClicked: page.move(app.index, 0) }
                }
            }
            RowLayout {
                visible: page.order.length > 0
                Layout.fillWidth: true
                spacing: page.u * 0.4
                Words { Layout.preferredWidth: page.u * 1.4; text: page.order.length + 1; color: page.dim; font.pixelSize: page.u * 1.2; font.weight: Font.Bold; horizontalAlignment: Text.AlignHCenter }
                Words { Layout.fillWidth: true; text: "Everything else"; color: page.dim; font.weight: Font.DemiBold }
            }
            Words { Layout.fillWidth: true; visible: page.greedy; wrapMode: Text.Wrap; color: page.wait; font.weight: Font.DemiBold
                text: `${page.order.length ? page.order[0][1] : ""} goes before your game now. If it downloads or uploads a lot, your ping can go up.` }
            Words { Layout.fillWidth: true; visible: page.netMode === "own" && page.more.length > 0 && page.order.length < 8; color: page.dim; text: "Add an app that is online right now:" }
            Flow {
                Layout.fillWidth: true
                visible: page.netMode === "own" && page.more.length > 0 && page.order.length < 8
                spacing: page.u * 0.4
                Repeater { model: page.more; Pick { required property var modelData; width: Math.min(implicitWidth, page.u * 16); leftPadding: page.u * 0.8; rightPadding: leftPadding; text: modelData[1]; onClicked: page.service.act("net order " + page.order.map(a => a[0]).concat(modelData[0]).join(",")) } }
            }
        }
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.alignment: Qt.AlignTop
            spacing: page.u * 0.7
            Part {
                title: "Your line"
                RowLayout {
                    visible: !!page.n.line
                    Layout.fillWidth: true
                    spacing: page.u * 1.6
                    Repeater {
                        model: page.n.line ? [[page.n.line.down + " Mbit/s", "download"], [page.n.line.up + " Mbit/s", "upload"]] : []
                        ColumnLayout {
                            id: way
                            required property var modelData
                            Layout.fillWidth: true
                            spacing: 0
                            Words { text: way.modelData[0]; color: page.ink; font.pixelSize: page.u * 1.4; font.weight: Font.Bold }
                            Words { text: way.modelData[1]; color: page.dim }
                        }
                    }
                }
                Words { Layout.fillWidth: true; wrapMode: Text.Wrap; color: page.n.line || page.testing ? page.dim : page.wait
                    text: page.testing ? "Measuring. This takes about 20 seconds." : page.n.line ? `Measured ${Qt.formatDate(new Date(page.n.line.when * 1000), "dd.MM.yyyy")}. Test again after you change your internet contract or router.`
                        : "Not measured yet. It happens by itself 3 minutes after the start of the PC, when nothing else uses the line, or now with the button." }
                RowLayout {
                    Layout.fillWidth: true
                    Pick { Layout.fillWidth: false; Layout.preferredWidth: page.u * 8; text: page.testing ? "Testing" : page.n.line ? "Test again" : "Test now"; enabled: !page.testing && !page.playing && page.n.online === true; onClicked: page.service.act("net test") }
                    Words { Layout.fillWidth: true; wrapMode: Text.Wrap; color: page.dim; text: "Fills the line for 20 seconds, with Cloudflare's speed test. At 100 Mbit/s that is about 150 MB." }
                }
            }
            Part {
                title: "Downloads"
                QQC2.Switch { font.pixelSize: page.u * 0.78; text: "Slow down downloads while I play"; checked: page.hold
                    onClicked: { page.service.act("net hold " + (page.hold ? "off" : "on")); checked = Qt.binding(() => page.hold) } }
                Words { Layout.fillWidth: true; wrapMode: Text.Wrap; color: page.dim; text: "Steam, Epic, updates and other big downloads get 2 Mbit/s during a game, so nothing breaks off. After it they have full speed again." }
            }
        }
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.alignment: Qt.AlignTop
            spacing: page.u * 0.7
            Part {
                title: page.n.live ? "Right now" : page.n.last ? "Last game: " + page.n.last.game : "Ping"
                Words { Layout.fillWidth: true; visible: !page.ping; wrapMode: Text.Wrap; color: page.dim; text: page.n.live ? "Measuring" : "Play a Steam game, then its numbers are here." }
                RowLayout {
                    visible: !!page.ping
                    Layout.fillWidth: true
                    spacing: page.u * 1.6
                    Repeater {
                        model: page.ping ? [[page.ping.now + " ms", page.n.live ? "ping now" : "ping at the end", page.ms(page.ping.now)], [page.ping.high + " ms", "highest", page.ms(page.ping.high)], [page.ping.lost + " %", "lost", page.ping.lost < 0.5 ? page.good : page.ping.lost < 2 ? page.wait : page.bad]] : []
                        ColumnLayout {
                            id: beat
                            required property var modelData
                            Layout.fillWidth: true
                            spacing: 0
                            Words { text: beat.modelData[0]; color: beat.modelData[2]; font.pixelSize: page.u * 1.4; font.weight: Font.Bold }
                            Words { text: beat.modelData[1]; color: page.dim }
                        }
                    }
                }
                Words { Layout.fillWidth: true; visible: !!page.n.live && page.n.live.shaped && page.netMode === "both"; color: page.ink; font.weight: Font.DemiBold
                    text: page.n.live ? `Stream ${page.n.live.up[2]} Mbit/s, everything else ${(page.n.live.up[0] + page.n.live.up[1]).toFixed(1)} Mbit/s up` : "" }
                Words { Layout.fillWidth: true; visible: !!page.ping; wrapMode: Text.Wrap; color: page.dim; text: "To a server near you. The game's own server can be further away." }
            }
            Part { title: "Set up by itself"; visible: page.setUp.length > 0; lines: page.setUp }
            Part {
                title: "Good to know"
                Words { Layout.fillWidth: true; wrapMode: Text.Wrap; color: page.dim; text: "Only while a Steam game runs, then everything is as before. As long as the line has room, every app keeps its full speed. Only the apps on this PC can take turns: a phone or TV that downloads at the same time is not in this list." }
            }
        }
    }
    GridLayout {
        visible: !page.network
        Layout.fillWidth: true
        columns: page.across
        Layout.minimumHeight: Math.max(implicitHeight, page.room - y)
        columnSpacing: page.u * 0.7
        rowSpacing: columnSpacing
        uniformCellWidths: true

        Part {
            title: "Overclock"
            visible: (page.f.amd === true || page.f.maker === "nvidia") && page.on && page.s.tuning !== undefined
            lines: page.tuning
            RowLayout {
                Layout.fillWidth: true
                QQC2.Switch { font.pixelSize: page.u * 0.78; text: "Graphics card at full power in games"; enabled: !page.t.lact; checked: page.t.mode !== "off"
                    onClicked: { page.service.act(page.t.mode !== "off" ? "tune off" : "tune power"); checked = Qt.binding(() => page.t.mode !== "off") } }
                QQC2.BusyIndicator { visible: page.service.working; running: visible; implicitWidth: page.u * 1.4; implicitHeight: implicitWidth }
            }
            Words { Layout.fillWidth: true; visible: !page.tuned; wrapMode: Text.Wrap; color: page.dim
                text: page.t.lact ? "LACT is installed and looks after the card. Uninstall it in Apps to use this."
                    : (page.t.nvidia ? "More power and higher clocks" : "More power and less voltage") + " while a game runs. The chip stays under 90 °C." }
            Words { Layout.fillWidth: true; visible: page.tuned && !page.t.ready; wrapMode: Text.Wrap; color: page.wait; font.weight: Font.DemiBold
                text: page.service.working ? "Getting it ready. This can take a minute, only this once." : "Restart the PC once, then everything is on." }
            ColumnLayout {
                visible: page.tuned
                Layout.fillWidth: true
                spacing: page.u * 0.5
                ColumnLayout {
                    spacing: 0
                    Layout.fillWidth: true
                    Words { font.pixelSize: page.u * 1.5; font.weight: Font.Bold; color: page.t.step > 3 ? page.wait : page.good; text: page.tuned ? page.names[page.t.step - 1] || "" : "" }
                    Words { Layout.fillWidth: true; elide: Text.ElideRight; color: page.ink; font.weight: Font.DemiBold; text: page.tuned ? page.offsets(page.t.step) : "" }
                }
                RowLayout {                                       // the levels: green up to the middle, yellow above. A click goes there
                    Layout.fillWidth: true
                    spacing: 4
                    Repeater {
                        model: page.tuned ? page.stages.length : 0
                        QQC2.AbstractButton {
                            id: stage
                            required property int index
                            readonly property bool now: index + 1 === page.t.step
                            // red: from here on the card has crashed
                            readonly property color tint: page.t.crashed_at > 0 && index + 1 >= page.t.crashed_at ? page.bad : index < 3 ? page.good : page.wait
                            objectName: "step" + (index + 1)
                            text: page.names[index]
                            Layout.fillWidth: true
                            Layout.preferredWidth: 1
                            implicitHeight: page.u * 2.6
                            onClicked: page.service.act("tune level " + (index + 1))
                            background: Rectangle {
                                radius: 6
                                color: Qt.alpha(stage.tint, stage.now ? 0.9 : stage.down ? 0.5 : stage.hovered ? 0.35 : 0.14)
                                border.color: Qt.alpha(stage.tint, stage.now || stage.visualFocus ? 1 : 0.4)
                            }
                            contentItem: Words { text: stage.text; font.pixelSize: page.u * 0.62; minimumPixelSize: 7; fontSizeMode: Text.HorizontalFit; font.weight: Font.DemiBold; wrapMode: Text.WordWrap; leftPadding: 3; rightPadding: 3; color: stage.now ? "#0b0b0c" : page.ink; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                        }
                    }
                }
                QQC2.Switch { font.pixelSize: page.u * 0.78; text: "Faster video memory (try it)"; checked: page.t.memory === true
                    onClicked: { page.service.act(page.t.memory === true ? "tune memory off" : "tune memory on"); checked = Qt.binding(() => page.t.memory === true) } }
                Words { Layout.fillWidth: true; wrapMode: Text.Wrap; color: page.playing ? page.wait : page.dim
                    text: page.playing ? "Changes count from the next game on." : page.stages.length < 4 ? "Only while a game runs, under 90 °C. This card has a power limit, but no other clock or voltage to set." : "Only while a game runs, under 90 °C. More to the right is faster, but games crash sooner: every card is different." }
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
                title: "More FPS for this PC"
                visible: page.on && page.f.extra !== undefined
                lines: page.xLines
                Words { Layout.fillWidth: true; wrapMode: Text.Wrap; color: page.searching ? page.good : page.dim; text: page.xText }
                RowLayout {
                    spacing: page.u * 0.4
                    Pick { Layout.fillWidth: false; Layout.preferredWidth: page.u * 9; text: page.searching ? "Stop" : page.xLines.length ? "Search again" : "Find more FPS"; on: page.searching; onClicked: page.service.act(page.searching ? "extra stop" : "extra test") }
                    Pick { Layout.fillWidth: false; Layout.preferredWidth: page.u * 7; visible: !page.searching && page.xLines.length > 0; text: "Forget it"; onClicked: page.service.act("extra off") }
                }
            }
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
                        : page.fans.own ? "Fans with a setting of their own, chosen on the page Fans, keep it in games too. This is for the others."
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
