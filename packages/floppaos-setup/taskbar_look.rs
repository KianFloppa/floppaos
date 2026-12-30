// How the taskbar looks, for its page in System Settings. SPDX-License-Identifier: GPL-3.0-or-later
//   taskbar-look --facts            {"center":false,"every":false,"screens":2,"kill":false}
//   taskbar-look --center on|off    start button and apps in the middle, or on the left
//   taskbar-look --every on|off     a taskbar on every monitor, or only the main one
//   taskbar-look --kill on|off      "Kill" in the menu of an app (floppaos-taskbar)
//   taskbar-look --set KEY VALUE    everything else, see SETS: size, edge, hide, names, group ...
//   taskbar-look --login            a monitor that is new since the last time gets its taskbar too (floppaos-user-defaults)
//   taskbar-look --script ...       only shows what would be sent (tests)
#[path = "plasma.rs"]
mod plasma;
use std::path::PathBuf;

// bars: the panels with a list of apps. main: the one with the tray. Panels that were added here carry a mark, so that a panel somebody
// made is never taken away.
const TOOLS: &str = r#"
const GAP = ["org.floppaos.spacer", "org.kde.plasma.panelspacer"];
const apps = p => p.widgets("org.kde.plasma.icontasks")[0] || p.widgets("org.kde.plasma.taskmanager")[0];
const bars = () => panels().filter(p => apps(p));
const main = () => bars().find(p => p.widgets("org.kde.plasma.systemtray").length) || bars()[0];
const sorted = p => p.widgets().slice().sort((a, b) => (a.index < 0 ? 999 : a.index) - (b.index < 0 ? 999 : b.index));
const before = p => p.widgets(GAP[0]).filter(w => w.index >= 0 && w.index < apps(p).index);
const added = p => { p.currentConfigGroup = ["FloppaOS"]; return String(p.readConfig("second", false)) === "true"; };
// Plasma cannot put a widget last, so the last one is not set: the others push it there
const place = list => list.slice(0, -1).forEach((w, i) => { w.index = i; });
const get = (w, group, key, plain) => { w.currentConfigGroup = [group]; return String(w.readConfig(key, plain)); };
const put = (w, group, key, v) => { w.currentConfigGroup = [group]; w.writeConfig(key, v); w.reloadConfig(); };
const tasks = (key, v) => bars().forEach(p => put(apps(p), "General", key, v));
const clocks = (key, v) => bars().forEach(p => p.widgets("org.kde.plasma.digitalclock").forEach(w => put(w, "Appearance", key, v)));
const kill = p => { const t = apps(p); t.currentConfigGroup = ["General"]; return String(t.readConfig("showKill", false)) === "true"; };
"#;

const FACTS: &str = r#"
const m = main();
// Plasma's scripts know no {...a}
print(JSON.stringify(m ? Object.assign({ center: before(m).length > 0, every: screenCount > 1 && bars().length >= screenCount, screens: screenCount, kill: kill(m) }, more(m)) : { missing: true }));
"#;

// KDE keeps some choices as a number and, once they were changed, as a word
const MORE: &str = r#"
const pick = (v, words) => { const i = words.findIndex(w => w.toLowerCase() === v.toLowerCase()); return i < 0 ? Number(v) || 0 : i; };
const more = m => {
    const t = apps(m), g = (k, plain) => get(t, "General", k, plain), on = (k, plain) => g(k, plain) === "true", c = m.widgets("org.kde.plasma.digitalclock")[0];
    return {
        size: m.height, edge: m.location, hide: m.hiding, glass: m.opacity, floating: m.floating,
        names: t.type === "org.kde.plasma.taskmanager", group: Number(g("groupingStrategy", 1)) > 0, room: Number(g("iconSpacing", 1)), previews: on("showToolTips", true),
        here: on("showOnlyCurrentScreen", false), desk: on("showOnlyCurrentDesktop", true), sound: on("indicateAudioStreams", true), wheel: pick(g("wheelEnabled", 0), ["None", "AllTask", "TaskOnly", "AdjustVolume"]),
        middle: pick(g("middleClickAction", 2), ["None", "Close", "NewInstance", "ToggleMinimized", "ToggleGrouping", "BringToCurrentDesktop"]), minimize: on("minimizeActiveTaskOnClick", true),
        clock: !!c, seconds: !!c && ["always", "2"].includes(get(c, "Appearance", "showSeconds", "ToolTip").toLowerCase()), date: !!c && get(c, "Appearance", "showDate", true) === "true", day24: c ? Number(get(c, "Appearance", "use24hFormat", 1)) : 1,
    };
};
"#;

// The list of apps with names is another widget: it takes the place and all settings of the one before
const NAMES: &str = r#"
bars().forEach(p => {
    const t = apps(p);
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
    place(old);
});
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
];

const CENTER: &str = r#"
bars().forEach(p => {
    if (before(p).length) return;
    const t = apps(p), old = sorted(p), at = old.findIndex(w => w.id === t.id);
    t.currentConfigGroup = ["General"];
    t.writeConfig("fill", false);
    if (!old.slice(at + 1).some(w => GAP.includes(w.type))) old.splice(at + 1, 0, p.addWidget(GAP[0]));
    place([p.addWidget(GAP[0]), ...old]);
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
        if (w.type === "org.kde.plasma.systemtray") continue;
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

/// There while every monitor should have a taskbar
fn wish() -> Option<PathBuf> {
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/state")))?;
    Some(state.join("floppaos/taskbar-every"))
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
        if !wish().is_some_and(|w| w.exists()) { return }
        // the desktop may still be starting
        for _ in 0..6 {
            if plasma::run(&s).is_some() { return }
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
        return;
    }
    let said = plasma::run(&s);
    if what == "facts" {
        println!("{}", said.filter(|t| t.trim_start().starts_with('{')).map_or("{\"missing\":true}".into(), |t| t.trim().to_string()));
        return;
    }
    // Plasma writes what went wrong instead of nothing
    let well = said.as_deref().is_some_and(|t| t.trim().is_empty());
    if well && what == "every" && let Some(w) = wish() {
        let _ = if how == "on" { std::fs::create_dir_all(w.parent().unwrap()).and_then(|()| std::fs::write(&w, "")) } else { std::fs::remove_file(&w) };
    }
    if !well { eprintln!("{}", said.unwrap_or_default()) }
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
    }
}
