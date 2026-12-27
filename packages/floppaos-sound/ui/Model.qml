// SPDX-License-Identifier: GPL-3.0-or-later
// What the panel and the page both need to know about the state from the core
import QtQuick

QtObject {
    required property var sound
    readonly property var s: sound.state ?? ({})
    readonly property var levels: sound.levels ?? ({})
    readonly property var outs: (s.outs ?? []).filter(d => d.there || d.chosen)
    readonly property var ins: (s.ins ?? []).filter(d => d.there || d.chosen)
    readonly property var apps: s.apps ?? []
    readonly property var recs: s.recs ?? []
    readonly property var out: outs.find(d => d.chosen) ?? outs[0] ?? null
    readonly property var input: ins.find(d => d.chosen) ?? ins[0] ?? null
    readonly property var keys: s.keys ?? ({})
    // the same as the volume keys: KDE's setting
    readonly property real most: keys.RaiseMaximumVolume ? 150 : 100
    readonly property var icons: ({ headphones: "audio-headphones", speaker: "audio-speakers", hdmi: "video-television", bluetooth: "audio-headset", webcam: "camera-web", microphone: "audio-input-microphone" })
    function level(kind, ids) { return String(ids).split(",").reduce((m, i) => Math.max(m, levels[kind + i] ?? 0), 0) }
    // What a device is called here: without the words that all of them have, and the sockets of the PC and the screens by what they are
    // instead of by their chip ("Starship/Matisse HD Audio Controller Analog Stereo")
    function short(d) {
        const n = String(d?.name ?? "")
        if (!d?.own_name && /HD Audio|High Definition Audio|HDMI\/DP Audio|HDA /i.test(n)) {
            if (d.looks === "hdmi") return "Screen (HDMI)"
            const port = (d.ports ?? []).find(p => p.id === d.port)?.name
            return port ? "PC, " + port : "PC"
        }
        return n.replace(/ (Analog|Digital) (Stereo|Mono|Surround [\d.]+)( \(.*\))?$/, "").replace(/ (Stereo|Mono)$/, "")
    }
    // two that would be called the same keep their whole name
    function brief(d) { const n = short(d); return [...(s.outs ?? []), ...(s.ins ?? [])].filter(o => o.id !== d.id && o.there && outsHas(o) === outsHas(d) && short(o) === n).length ? String(d.name) : n }
    function outsHas(d) { return (s.outs ?? []).some(o => o.key === d.key) }
    function named(d) { return Object.assign({}, d, { name: brief(d) }) }
    function choices(list) { return list.map(d => ({ id: d.id, name: brief(d), there: d.there })) }
}
