// What the desktop says about a running game, from the two status files of Game Mode (gamemode.rs, gamenet.rs).
// Only what is true right now: a sign that cannot be known is left out. SPDX-License-Identifier: GPL-3.0-or-later
.pragma library

const MODES = { both: "GAME AND STREAM", game: "GAME ONLY", own: "CUSTOM" }
const LEVELS = ["ULTRA EFFICIENT", "EFFICIENT", "FULL POWER", "OVERCLOCKED", "MAXIMUM OVERCLOCK"]
const STATES = {
    stable: { text: "CONNECTION STABLE", tone: "good" },
    unstable: { text: "CONNECTION UNSTABLE", tone: "wait" },
    loss: { text: "PACKET LOSS", tone: "bad" },
    offline: { text: "CONNECTION LOST", tone: "bad" },
}

// text: one JSON object in each line. {game, since, overclock, signs, ping}, or null when nothing is known
function read(text) {
    let mode = null, net = null
    for (const line of (text || "").split("\n")) {
        try {
            const d = JSON.parse(line)
            if (d && d.power !== undefined) mode = d
            else if (d && d.shaped !== undefined) net = d
        } catch (e) { }
    }
    if (!mode) return null
    if (!mode.game) {   // nobody plays: what is ready for the next game
        const name = net && MODES[net.mode]
        return { game: "", since: 0, overclock: "", ping: null, signs: !name ? [] : [net.measured ? { text: "NETWORK READY: " + name, tone: "good" } : { text: "NETWORK: LINE TEST NEEDED", tone: "wait" }] }
    }
    const t = mode.tuning || {}, signs = []
    if (net) {
        if (net.shaped) signs.push({ text: "NETWORK OPTIMIZED: " + (MODES[net.mode] || "ON"), tone: "good" })
        const state = net.ping && STATES[net.ping.state]
        if (state) signs.push(state)
        if (net.live) signs.push({ text: `LIVE ${net.live.toFixed(1)} MBIT/S`, tone: "good" })
        if (net.waiting) signs.push({ text: "DOWNLOADS WAIT", tone: "wait" })
    }
    return { game: mode.game, since: mode.since || 0, signs: signs, ping: net ? net.ping : null,
        overclock: t.mode && t.mode !== "off" && !t.lact && (t.clocks || t.watts > 0) ? (LEVELS[t.step - 1] || "") : "" }
}

function played(since, now) {
    if (!since) return ""
    const min = Math.floor(now / 60000 - since / 60)
    return min < 1 ? "" : min < 60 ? min + " min" : Math.floor(min / 60) + ":" + String(min % 60).padStart(2, "0") + " h"
}
