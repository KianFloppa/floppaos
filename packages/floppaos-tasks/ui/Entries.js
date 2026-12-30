// SPDX-License-Identifier: GPL-3.0-or-later
// What the right click on an app offers: a list the applet turns into a menu. { text, icon, act } an entry, { text, head: true } a heading,
// { line: true } a line, { sub: [...] } a menu in the menu, "on" with a check mark, "off" cannot be chosen
.pragma library

function short(t) { const s = String(t).replace(/\s+/g, " "); return s.length > 48 ? s.slice(0, 46) + "..." : s }

// about: what the list says about the app. window: only this one of its windows ("": all). has: { kill, pins, group, apart, old, player }. does: the things only the applet can do
function entries(tasks, row, about, window, has, does) {
    const all = about.windows ?? [], ws = window ? all.filter(w => w.id === window) : all, one = ws.length === 1 ? ws[0] : null, out = []
    const every = (what, ...more) => () => { for (const w of ws) tasks.tell([what, w.id, ...more]) }
    const is = k => ws.length > 0 && ws.every(w => w[k])
    const may = k => ws.length > 0 && ws.some(w => w[k] !== false)
    const line = () => { if (out.length && !out[out.length - 1].line) out.push({ line: true }) }
    const actions = window ? [] : about.actions ?? [], recent = window ? [] : about.recent ?? [], places = window ? [] : about.places ?? []

    if (places.length) {
        out.push({ text: "Places", head: true })
        for (const r of places) out.push({ text: short(r.name), icon: r.icon ?? "folder", act: () => tasks.launch(row, [r.url]) })
    }
    if (recent.length && !places.length) {
        out.push({ text: "Recent files", head: true })
        for (const r of recent) out.push({ text: short(r.name), icon: r.icon ?? "document-open-recent", act: () => tasks.launch(row, [r.url]) })
        out.push({ text: "Forget recent files", icon: "edit-clear-history", act: () => tasks.tell(["forget", about.id]) })
    }
    if (actions.length) {
        if (out.length) out.push({ text: "Actions", head: true })
        for (const a of actions) out.push({ text: short(a.name), icon: a.icon ?? "", act: () => tasks.action(row, a.id) })
    }
    const p = has.player
    if (p && p.there && !window) {
        line()
        out.push({ text: "Previous track", icon: "media-skip-backward", off: !p.canBack, act: () => p.press("Previous") })
        out.push({ text: p.playing ? "Pause" : "Play", icon: p.playing ? "media-playback-pause" : "media-playback-start", act: () => p.press("PlayPause") })
        out.push({ text: "Next track", icon: "media-skip-forward", off: !p.canNext, act: () => p.press("Next") })
        out.push({ text: "Stop", icon: "media-playback-stop", act: () => p.press("Stop") })
        if (!ws.length && p.canQuit) out.push({ text: "Quit", icon: "application-exit", act: () => p.press("Quit") })
    }
    if (ws.some(w => w.sound || w.muted || w.volume !== undefined)) out.push({ text: "Mute", icon: "audio-volume-muted", on: is("muted"), act: every("mute", !is("muted")) })
    line()
    if (!window && about.new !== false && about.launcher !== "") out.push({ text: ws.length ? "Open new window" : "Open", icon: ws.length ? "window-new" : about.icon, act: () => tasks.launch(row) })

    if (ws.length) {
        const desks = tasks.desktops, now = tasks.desktop
        if (desks.length > 1) {
            const sub = [{ text: "This desktop", icon: "go-jump", off: ws.every(w => !w.allDesktops && (w.desktops ?? []).includes(now)), act: every("desktop", now) }, { text: "All desktops", on: is("allDesktops"), act: is("allDesktops") ? every("desktop", now) : every("desktop", "all") }, { line: true }]
            for (const d of desks) sub.push({ text: short(d.name), on: ws.every(w => !w.allDesktops && (w.desktops ?? []).includes(d.id)), act: every("desktop", d.id) })
            // on several at once
            if (one && !one.allDesktops) sub.push({ line: true }, { text: "Also on", sub: desks.map(d => { const on = (one.desktops ?? []).includes(d.id); return { text: short(d.name), on, off: on && one.desktops.length < 2, act: every(on ? "desktop-" : "desktop+", d.id) } }) })
            sub.push({ line: true }, { text: "New desktop", icon: "list-add", act: every("desktop", "new") })
            out.push({ text: "Move to desktop", icon: "virtual-desktops", off: !may("canDesktop"), sub })
        }
        const screens = tasks.screens
        if (screens.length > 1) out.push({ text: "Move to monitor", icon: "video-display", sub: screens.map(s => ({ text: s.name, on: ws.every(w => w.screen === s.name), act: every("screen", s.name) })) })
        const more = []
        if (one) more.push({ text: "Move", icon: "transform-move", off: !may("canMove"), act: every("move") }, { text: "Resize", icon: "transform-scale", off: !may("canResize"), act: every("resize") })
        more.push({ text: "Keep above others", icon: "window-keep-above", on: is("above"), act: every("above") }, { text: "Keep below others", icon: "window-keep-below", on: is("below"), act: every("below") }, { text: "Full screen", icon: "view-fullscreen", on: is("fullscreen"), off: !may("canFullscreen"), act: every("fullscreen") })
        more.push({ text: "Without a frame", icon: "edit-none-border", on: ws.every(w => w.border === false), off: !may("canBorder"), act: every("border") }, { text: "Hide in recordings", icon: "view-private", on: is("hidden"), act: every("capture") })
        if (has.group && !window) more.push({ line: true }, { text: "Show each window on its own", icon: "view-group", on: has.apart, act: () => does.apart(!has.apart) })
        out.push({ text: "More", icon: "view-more-symbolic", sub: more })
        out.push({ text: is("minimized") ? "Show" : "Minimize", icon: is("minimized") ? "window-restore" : "window-minimize", off: !is("minimized") && !may("canMinimize"), act: every(is("minimized") ? "activate" : "minimize") })
        out.push({ text: is("maximized") ? "Restore" : "Maximize", icon: is("maximized") ? "window-restore" : "window-maximize", off: !may("canMaximize"), act: every("maximize") })
    }
    line()
    if (!window && has.pins && about.launcher !== "") out.push({ text: about.pinned ? "Unpin from taskbar" : "Pin to taskbar", icon: about.pinned ? "window-unpin" : "window-pin", act: () => tasks.pin(row, !about.pinned) })
    out.push({ text: "Taskbar settings", icon: "configure", act: () => tasks.settings() })
    if (ws.length) {
        line()
        out.push({ text: ws.length > 1 ? `Close all ${ws.length} windows` : "Close", icon: "window-close", off: !may("canClose"), act: every("close") })
        if (has.kill) out.push({ text: "Kill", icon: "process-stop", off: !ws.some(w => w.pid > 1), act: () => { const seen = []; for (const w of ws) if (!seen.includes(w.pid)) { seen.push(w.pid); tasks.tell(["kill", w.id]) } } })
    }
    return out
}
