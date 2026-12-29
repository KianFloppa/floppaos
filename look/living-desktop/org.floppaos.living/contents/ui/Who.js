// Which app uses the most (usage.rs), as lines under the numbers. SPDX-License-Identifier: GPL-3.0-or-later
.pragma library

const speed = v => v < 1000000 ? Math.round(v / 1000) + " KB/s" : (v / 1000000).toFixed(1) + " MB/s"
const percent = v => Math.round(v) + " %", gb = v => (v / 1073741824).toFixed(1) + " GB"
const KINDS = { "CPU": ["cpu", percent], "GPU": ["gpu", percent], "RAM": ["ram", gb], "VRAM": ["vram", gb], "Down": ["down", speed], "Up": ["up", speed], "Disk": ["disk", speed] }

// one line of JSON from usage.rs, or null
function read(text) {
    try { return JSON.parse(text) } catch (e) { return null }
}
// what usage.rs said, line by line: which app uses the most, the pictures per second, and what Game Mode wrote down (for Esports.read)
function parts(text) {
    const out = { users: null, frames: null, rest: "" }
    for (const line of (text || "").split("\n")) {
        const d = read(line)
        if (!d) continue
        if (d.fps !== undefined) out.frames = d.fps
        else if (d.power !== undefined || d.shaped !== undefined) out.rest += line + "\n"
        else out.users = d
    }
    return out
}
// the letters usage.rs is asked with; empty: nobody wants to know
function ask(cfg) {
    const watts = cfg.ShowPower ? "w" : ""      // KDE's own number is missing on some cards
    if (!cfg.ShowWho) return watts
    return (cfg.ShowCpu ? "c" : "") + (cfg.ShowGpu ? "g" : "") + (cfg.ShowRam ? "r" : "") + (cfg.ShowVram ? "v" : "") + (cfg.ShowNet ? "n" : "") + (cfg.ShowDisk ? "d" : "") + watts
}
// [["THE FINALS", "31 %"], ...] for a number. many: always so many lines, so nothing jumps when an app stops
function lines(all, label, many) {
    const kind = KINDS[label]
    if (!all || !kind || !all[kind[0]]) return []
    const list = all[kind[0]].slice(0, many).map(a => [String(a[0]), kind[1](a[1])])
    while (list.length < many) list.push(["", ""])
    return list
}
