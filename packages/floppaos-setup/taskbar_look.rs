// How the taskbar looks, for its page in System Settings. SPDX-License-Identifier: GPL-3.0-or-later
//   taskbar-look --facts            {"center":false,"every":false,"screens":2,"kill":false}
//   taskbar-look --center on|off    start button and apps in the middle, or on the left
//   taskbar-look --every on|off     a taskbar on every monitor, or only the main one
//   taskbar-look --kill on|off      "Kill" in the menu of an app (floppaos-taskbar)
//   taskbar-look --set KEY VALUE    everything else, see SETS: size, edge, hide, names, group, mic ...
//   taskbar-look --login            a monitor that is new since the last time gets its taskbar too (floppaos-user-defaults)
//   taskbar-look --script ...       only shows what would be sent (tests)
#[path = "plasma.rs"]
mod plasma;
use std::path::PathBuf;

// bars: the panels with a list of apps. main: the one with the tray. Panels that were added here carry a mark, so that a panel somebody
// made is never taken away.
const TOOLS: &str = r#"
const MIC = "org.floppaos.microphone";
const CLOCKS = ["org.floppaos.clock", "org.kde.plasma.digitalclock"];   // ours, and KDE's until the next start of the taskbar
const TRAYS = ["org.floppaos.tray", "org.kde.plasma.systemtray"];       // Floppa Desktop's, and KDE's where ours is not there (desktop-switch)
const APPS = ["org.floppaos.tasks", "org.kde.plasma.icontasks", "org.kde.plasma.taskmanager"];
const GAP = ["org.floppaos.spacer", "org.kde.plasma.panelspacer"];
const apps = p => APPS.map(n => p.widgets(n)[0]).find(w => w);
const bars = () => panels().filter(p => apps(p));
const main = () => bars().find(p => TRAYS.some(n => p.widgets(n).length)) || bars()[0];
// Without a place yet (-1, a taskbar that is just made or a busy PC) they stay as they were added: Qt's sort mixes what is equal
const sorted = p => p.widgets().map((w, i) => [w.index < 0 ? 999 + i : w.index, w]).sort((a, b) => a[0] - b[0]).map(x => x[1]);
const before = p => p.widgets(GAP[0]).filter(w => w.index >= 0 && w.index < apps(p).index);
const added = p => { p.currentConfigGroup = ["FloppaOS"]; return String(p.readConfig("second", false)) === "true"; };
// Plasma cannot put a widget last, so the last one is not set: the others push it there
// Plasma still counts a part that was taken away just now, then all others are one off: look, and once more
const order = list => {
    const right = () => { const n = list.map(w => w.index); return n.every((x, i) => x >= 0 && (!i || x > n[i - 1])); };
    const was = right();
    for (let n = 0; n < 5 && !right(); n++) list.slice(0, -1).forEach((w, i) => { w.index = i; });
    return was;
};
// A busy PC puts a part in its place, or takes one away, only after this script has ended: the order that is meant is kept, and AGAIN looks later
const mean = (p, list) => { p.currentConfigGroup = ["FloppaOS"]; p.writeConfig("order", list.map(w => w.id).join(" ")); };
const place = (p, list) => { order(list); mean(p, list); };
const get = (w, group, key, plain) => { w.currentConfigGroup = [group]; return String(w.readConfig(key, plain)); };
const put = (w, group, key, v) => { w.currentConfigGroup = [group]; w.writeConfig(key, v); w.reloadConfig(); };
const tasks = (key, v) => bars().forEach(p => put(apps(p), "General", key, v));
const clocks = (key, v) => bars().forEach(p => p.widgets().filter(w => CLOCKS.includes(w.type)).forEach(w => put(w, "Appearance", key, v)));
// what belongs on a taskbar, from left to right. Each with our name first and KDE's for a PC without ours
const START = ["org.floppaos.startmenu", "org.kde.plasma.kickoff"];
const KINDS = [["start", START], ["tasks", APPS], ["gap", GAP], ["mic", [MIC]], ["tray", TRAYS], ["clock", CLOCKS]];
const rank = w => KINDS.findIndex(k => k[1].includes(w.type));
const has = (p, kind) => p.widgets().some(w => { const r = rank(w); return r >= 0 && KINDS[r][0] === kind; });
const bring = (p, kind) => {
    if (has(p, kind)) return;
    const r = KINDS.findIndex(k => k[0] === kind), type = KINDS[r][1].find(t => knownWidgetTypes.includes(t)), old = sorted(p), n = type && p.addWidget(type);
    if (!n) return;
    const at = old.findIndex(w => rank(w) > r);
    if (kind === "start") put(n, "General", "icon", "floppaos");
    if (kind === "tasks") { put(n, "General", "iconSpacing", 1); put(n, "General", "fill", false); put(n, "General", "launchers", ["applications:floppa-files.desktop", "applications:floppa-browser.desktop", "applications:floppa-terminal.desktop", "applications:systemsettings.desktop"]); }
    if (kind === "clock") for (const [k, v] of [["showDate", true], ["autoFontAndSize", false], ["fontSize", 11], ["fontFamily", "Noto Sans"], ["fontWeight", 400], ["fontStyleName", "Regular"], ["dateFormat", "custom"], ["customDateFormat", "d MMM yyyy"], ["dateDisplayFormat", "BelowTime"], ["showSeconds", "Always"]]) put(n, "Appearance", k, v);
    // a new part is the last one by itself. On a new taskbar nothing can be moved yet
    if (at < 0) return mean(p, [...old, n]);
    old.splice(at, 0, n);
    place(p, old);
};
const kill = p => { const t = apps(p); t.currentConfigGroup = ["General"]; return String(t.readConfig("showKill", false)) === "true"; };
"#;

const FACTS: &str = r#"
const m = main();
// Plasma's scripts know no {...a}
print(JSON.stringify(m ? Object.assign({ center: before(m).length > 0, every: screenCount > 1 && bars().length >= screenCount, screens: screenCount, kill: kill(m), mic: m.widgets(MIC).length > 0, whole: ["start", "tasks", "gap", "tray", "clock"].every(k => has(m, k)) }, more(m)) : { missing: true }));
"#;

// KDE keeps some choices as a number and, once they were changed, as a word
const MORE: &str = r#"
const pick = (v, words) => { const i = words.findIndex(w => w.toLowerCase() === v.toLowerCase()); return i < 0 ? Number(v) || 0 : i; };
const more = m => {
    const t = apps(m), g = (k, plain) => get(t, "General", k, plain), on = (k, plain) => g(k, plain) === "true", c = m.widgets().find(w => CLOCKS.includes(w.type));
    return {
        size: m.height, edge: m.location, hide: m.hiding, glass: m.opacity, floating: m.floating,
        names: t.type === APPS[2] || t.type === APPS[0] && on("names", false), group: Number(g("groupingStrategy", 1)) > 0, room: Number(g("iconSpacing", 1)), previews: on("showToolTips", true),
        here: on("showOnlyCurrentScreen", false), desk: on("showOnlyCurrentDesktop", true), sound: on("indicateAudioStreams", true), wheel: pick(g("wheelEnabled", 0), ["None", "AllTask", "TaskOnly", "AdjustVolume"]),
        middle: pick(g("middleClickAction", 2), ["None", "Close", "NewInstance", "ToggleMinimized", "ToggleGrouping", "BringToCurrentDesktop"]), minimize: on("minimizeActiveTaskOnClick", true),
        clock: !!c, seconds: !!c && ["always", "2"].includes(get(c, "Appearance", "showSeconds", "ToolTip").toLowerCase()), date: !!c && get(c, "Appearance", "showDate", true) === "true", day24: c ? Number(get(c, "Appearance", "use24hFormat", 1)) : 1,
    };
};
"#;

// In KDE's the list of apps with names is another widget: it takes the place and all settings of the one before. Ours has a setting for it
const NAMES: &str = r#"
bars().forEach(p => {
    const t = apps(p);
    if (t.type === APPS[0]) { put(t, "General", "names", WANTED === APPS[2]); return; }
    if (t.type === WANTED) return;
    const old = sorted(p), at = old.findIndex(w => w.id === t.id), n = p.addWidget(WANTED);
    if (!n) return;
    t.currentConfigGroup = ["General"];
    n.currentConfigGroup = ["General"];
    for (const k of Array.from(t.configKeys)) n.writeConfig(k, t.readConfig(k));
    n.writeConfig("launchers", t.readConfig("launchers"));
    n.writeConfig("groupedTaskVisualization", 1);
    n.reloadConfig();
    old[at] = n;
    t.remove();
    place(p, old);
});
"#;

// every sign in the tray gets the same room, so the wide microphone stands right before the tray (floppaos-sound/mic)
const WIDE: &str = r#"
const m = main();
if (m && !m.widgets(MIC).length) {
    const old = sorted(m), at = old.findIndex(w => TRAYS.includes(w.type)), n = m.addWidget(MIC);
    if (n) { old.splice(at < 0 ? old.length : at, 0, n); place(m, old); }
}
"#;

const NO_WIDE: &str = "panels().forEach(p => p.widgets(MIC).forEach(w => w.remove()));";

// Only what is missing comes back, and KDE's part next to ours goes. Without any taskbar there is a new one
const BACK: &str = r#"
let p = main() || panels().find(q => ["tray", "clock", "start"].some(k => has(q, k)));
if (!p) { p = new Panel; p.location = "bottom"; p.height = 54; try { p.lengthMode = "fill"; p.floating = false; } catch (e) {} }
for (const [kind, names] of KINDS) if (kind !== "mic" && p.widgets(names[0]).length) names.slice(1).forEach(n => p.widgets(n).forEach(w => w.remove()));
for (const kind of ["start", "tasks", "gap", "tray", "clock"]) bring(p, kind);
"#;

/// Key, value, what Plasma is told. Nothing else ever gets into a script
const SETS: &[(&str, &str, &str)] = &[
    ("size", "small", "bars().forEach(p => { p.height = 40; });"),
    ("size", "normal", "bars().forEach(p => { p.height = 54; });"),
    ("size", "large", "bars().forEach(p => { p.height = 68; });"),
    ("size", "huge", "bars().forEach(p => { p.height = 84; });"),
    ("edge", "bottom", "bars().forEach(p => { p.location = \"bottom\"; });"),
    ("edge", "top", "bars().forEach(p => { p.location = \"top\"; });"),
    ("hide", "never", "bars().forEach(p => { p.hiding = \"none\"; });"),
    ("hide", "windows", "bars().forEach(p => { p.hiding = \"dodgewindows\"; });"),
    ("hide", "always", "bars().forEach(p => { p.hiding = \"autohide\"; });"),
    ("glass", "solid", "bars().forEach(p => { p.opacity = \"opaque\"; });"),
    ("glass", "clear", "bars().forEach(p => { p.opacity = \"translucent\"; });"),
    ("glass", "auto", "bars().forEach(p => { p.opacity = \"adaptive\"; });"),
    ("floating", "on", "bars().forEach(p => { p.floating = true; });"),
    ("floating", "off", "bars().forEach(p => { p.floating = false; });"),
    ("names", "on", "const WANTED = \"org.kde.plasma.taskmanager\";"),
    ("names", "off", "const WANTED = \"org.kde.plasma.icontasks\";"),
    ("group", "on", "tasks(\"groupingStrategy\", 1);"),
    ("group", "off", "tasks(\"groupingStrategy\", 0);"),
    ("room", "small", "tasks(\"iconSpacing\", 0);"),
    ("room", "normal", "tasks(\"iconSpacing\", 1);"),
    ("room", "large", "tasks(\"iconSpacing\", 3);"),
    ("previews", "on", "tasks(\"showToolTips\", true);"),
    ("previews", "off", "tasks(\"showToolTips\", false);"),
    ("here", "on", "tasks(\"showOnlyCurrentScreen\", true);"),
    ("here", "off", "tasks(\"showOnlyCurrentScreen\", false);"),
    ("desk", "on", "tasks(\"showOnlyCurrentDesktop\", true);"),
    ("desk", "off", "tasks(\"showOnlyCurrentDesktop\", false);"),
    ("sound", "on", "tasks(\"indicateAudioStreams\", true);"),
    ("sound", "off", "tasks(\"indicateAudioStreams\", false);"),
    ("minimize", "on", "tasks(\"minimizeActiveTaskOnClick\", true);"),
    ("minimize", "off", "tasks(\"minimizeActiveTaskOnClick\", false);"),
    ("wheel", "nothing", "tasks(\"wheelEnabled\", 0);"),
    ("wheel", "switch", "tasks(\"wheelEnabled\", 1);"),
    ("wheel", "volume", "tasks(\"wheelEnabled\", 3);"),
    ("middle", "nothing", "tasks(\"middleClickAction\", 0);"),
    ("middle", "close", "tasks(\"middleClickAction\", 1);"),
    ("middle", "new", "tasks(\"middleClickAction\", 2);"),
    ("seconds", "on", "clocks(\"showSeconds\", \"Always\");"),
    ("seconds", "off", "clocks(\"showSeconds\", \"Never\");"),
    ("date", "on", "clocks(\"showDate\", true);"),
    ("date", "off", "clocks(\"showDate\", false);"),
    ("hours", "24", "clocks(\"use24hFormat\", 2);"),
    ("hours", "12", "clocks(\"use24hFormat\", 0);"),
    ("mic", "small", NO_WIDE),
    ("mic", "off", NO_WIDE),
    ("mic", "wide", WIDE),
    ("clock", "on", "bars().forEach(p => bring(p, \"clock\"));"),
    ("clock", "off", "bars().forEach(p => p.widgets().filter(w => CLOCKS.includes(w.type)).forEach(w => w.remove()));"),
    ("parts", "back", BACK),
];

const CENTER: &str = r#"
bars().forEach(p => {
    if (before(p).length) return;
    const t = apps(p), old = sorted(p), at = old.findIndex(w => w.id === t.id);
    t.currentConfigGroup = ["General"];
    t.writeConfig("fill", false);
    if (!old.slice(at + 1).some(w => GAP.includes(w.type))) old.splice(at + 1, 0, p.addWidget(GAP[0]));
    place(p, [p.addWidget(GAP[0]), ...old]);
});
"#;

const LEFT: &str = "bars().forEach(p => before(p).forEach(w => w.remove()));";

// the same taskbar again, without the tray: like Windows, that one is on the main monitor only
const EVERY: &str = r#"
const m = main();
for (let s = 0; m && s < screenCount; s++) {
    if (bars().some(p => p.screen === s)) continue;
    const q = new Panel;
    q.screen = s;
    for (const k of ["location", "height", "lengthMode", "floating", "floatingApplets", "hiding", "opacity"]) try { q[k] = m[k]; } catch (e) {}
    q.currentConfigGroup = ["FloppaOS"];
    q.writeConfig("second", true);
    for (const w of sorted(m)) {
        if (TRAYS.includes(w.type) || w.type === MIC) continue;
        const n = q.addWidget(w.type);
        if (!n) continue;
        w.currentConfigGroup = [];
        for (const g of Array.from(w.configGroups)) {
            w.currentConfigGroup = [g];
            n.currentConfigGroup = [g];
            for (const k of Array.from(w.configKeys)) n.writeConfig(k, w.readConfig(k));
        }
        if (w.id === apps(m).id) {
            n.currentConfigGroup = ["General"];
            n.writeConfig("showOnlyCurrentScreen", true);
        }
        n.reloadConfig();
    }
}
"#;

/// After a change of the order: is it still so? Says "moved" when it was not. With END the order is forgotten, somebody may move things by hand
const AGAIN: &str = r#"
let moved = false;
panels().forEach(p => {
    p.currentConfigGroup = ["FloppaOS"];
    const ids = String(p.readConfig("order", "")).split(" ").filter(x => x);
    if (END) p.writeConfig("order", "");
    const list = ids.map(i => p.widgets().find(w => String(w.id) === i)).filter(w => w);
    if (list.length > 1 && !order(list)) moved = true;
});
if (moved) print("moved");
"#;

const ONE: &str = "panels().filter(added).forEach(p => p.remove());";

fn script(what: &str, how: &str, value: &str) -> Option<String> {
    let body = match (what, how) {
        ("set", key) => { let s = SETS.iter().find(|s| s.0 == key && s.1 == value)?.2; if key == "names" { format!("{s}{NAMES}") } else { s.into() } }
        _ if !value.is_empty() => return None,
        ("facts", "") => format!("{MORE}{FACTS}"),
        ("center", "on") => CENTER.into(),
        ("center", "off") => LEFT.into(),
        ("every", "on") | ("login", "") => EVERY.into(),
        ("every", "off") => ONE.into(),
        ("kill", "on" | "off") => format!("bars().forEach(p => {{ const t = apps(p); t.currentConfigGroup = [\"General\"]; t.writeConfig(\"showKill\", {}); t.reloadConfig(); }});", how == "on"),
        _ => return None,
    };
    // a scope of its own: Plasma keeps names between two scripts
    Some(format!("(() => {{{TOOLS}{body}}})();"))
}

/// What is remembered outside of Plasma. taskbar-every: there while every monitor should have a taskbar; mic-sign: small, wide or off
fn kept(name: &str) -> Option<PathBuf> {
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/state")))?;
    Some(state.join("floppaos").join(name))
}

/// What the microphone shows. Somebody can take the wide one off the taskbar by hand: then it is the small one again
fn mic(said: &str, wide_there: bool) -> &'static str {
    match said.trim() { "off" => "off", "wide" if wide_there => "wide", _ => "small" }
}

/// Always whole: the taskbar looks at the file as soon as it is there
fn keep(file: &PathBuf, text: &str) -> std::io::Result<()> {
    let part = file.with_extension("part");
    std::fs::create_dir_all(file.parent().unwrap())?;
    std::fs::write(&part, text)?;
    std::fs::rename(&part, file)
}

/// Looks until the order has held twice, at most about three seconds
fn settle() {
    let look = |end: bool| plasma::run(&format!("(() => {{{TOOLS}const END = {end};{AGAIN}}})();")).is_some_and(|t| t.trim().is_empty());
    let mut held = 0;
    for _ in 0..12 {
        std::thread::sleep(std::time::Duration::from_millis(250));
        held = if look(false) { held + 1 } else { 0 };
        if held == 2 { break }
    }
    look(true);
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let show = args.first().is_some_and(|a| a == "--script");
    if show { args.remove(0); }
    let what = args.first().map_or("", |a| a.trim_start_matches("--"));
    let how = args.get(1).map_or("", String::as_str);
    let Some(s) = script(what, how, args.get(2).map_or("", String::as_str)) else { eprintln!("taskbar-look --facts | --set KEY VALUE | --login | --center on|off | --every on|off | --kill on|off"); std::process::exit(2) };
    if show { println!("{s}"); return }
    if what == "login" {
        if !kept("taskbar-every").is_some_and(|w| w.exists()) { return }
        // the desktop may still be starting
        for _ in 0..6 {
            if plasma::run(&s).is_some() { return }
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
        return;
    }
    let said = plasma::run(&s);
    if what == "facts" {
        println!("{}", said.filter(|t| t.trim_start().starts_with('{')).map_or("{\"missing\":true}".into(), |t| {
            let sign = kept("mic-sign").and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
            [true, false].iter().fold(t.trim().to_string(), |t, w| t.replace(&format!("\"mic\":{w}"), &format!("\"mic\":\"{}\"", mic(&sign, *w))))
        }));
        return;
    }
    // Plasma writes what went wrong instead of nothing
    let well = said.as_deref().is_some_and(|t| t.trim().is_empty());
    if well && what == "every" && let Some(w) = kept("taskbar-every") {
        let _ = if how == "on" { std::fs::create_dir_all(w.parent().unwrap()).and_then(|()| std::fs::write(&w, "")) } else { std::fs::remove_file(&w) };
    }
    if well && what == "set" && how == "mic" && let Some(f) = kept("mic-sign") { let _ = keep(&f, &args[2]); }
    if !well { eprintln!("{}", said.unwrap_or_default()) }
    if well && (matches!(what, "center" | "every") || what == "set" && matches!(how, "parts" | "clock" | "mic" | "names")) { settle() }
    println!("{{\"wrong\":\"{}\"}}", if well { "" } else { "The taskbar did not answer. Try again in a moment." });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_what_is_known() {
        for (a, b) in [("facts", ""), ("login", ""), ("center", "on"), ("center", "off"), ("every", "on"), ("every", "off"), ("kill", "on"), ("kill", "off")] { assert!(script(a, b, "").is_some(), "{a} {b}") }
        for (a, b) in [("", ""), ("facts", "x"), ("center", ""), ("kill", "1"), ("every", "on;")] { assert!(script(a, b, "").is_none(), "{a} {b}") }
        for (k, v, _) in SETS { assert!(script("set", k, v).is_some(), "{k} {v}") }
        for (k, v) in [("size", ""), ("size", "9"), ("", ""), ("size", "large;"), ("nothing", "on")] { assert!(script("set", k, v).is_none(), "{k} {v}") }
        assert!(script("kill", "on", "x").is_none());
        assert!(script("set", "mic", "loud").is_none());
        assert_eq!([mic("", true), mic("wide\n", true), mic("wide", false), mic("off", true), mic("x", false)], ["small", "wide", "small", "off", "small"]);
    }
}
