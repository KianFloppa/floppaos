// How the taskbar looks, for its page in System Settings. SPDX-License-Identifier: GPL-3.0-or-later
//   taskbar-look --facts            {"center":false,"every":false,"screens":2,"kill":false}
//   taskbar-look --center on|off    start button and apps in the middle, or on the left
//   taskbar-look --every on|off     a taskbar on every monitor, or only the main one
//   taskbar-look --kill on|off      "Kill" in the menu of an app (floppaos-taskbar)
//   taskbar-look --login            a monitor that is new since the last time gets its taskbar too (floppaos-user-defaults)
//   taskbar-look --script ...       only shows what would be sent (tests)
#[path = "plasma.rs"]
mod plasma;
use std::path::PathBuf;

// bars: the panels with a list of apps. main: the one with the tray. Panels that were added here carry a mark, so that a panel somebody
// made is never taken away.
const TOOLS: &str = r#"
const GAP = ["org.floppaos.spacer", "org.kde.plasma.panelspacer"];
const apps = p => p.widgets("org.kde.plasma.icontasks")[0];
const bars = () => panels().filter(p => apps(p));
const main = () => bars().find(p => p.widgets("org.kde.plasma.systemtray").length) || bars()[0];
const sorted = p => p.widgets().slice().sort((a, b) => (a.index < 0 ? 999 : a.index) - (b.index < 0 ? 999 : b.index));
const before = p => p.widgets(GAP[0]).filter(w => w.index >= 0 && w.index < apps(p).index);
const added = p => { p.currentConfigGroup = ["FloppaOS"]; return String(p.readConfig("second", false)) === "true"; };
// Plasma cannot put a widget last, so the last one is not set: the others push it there
const place = list => list.slice(0, -1).forEach((w, i) => { w.index = i; });
const kill = p => { const t = apps(p); t.currentConfigGroup = ["General"]; return String(t.readConfig("showKill", false)) === "true"; };
"#;

const FACTS: &str = r#"
const m = main();
print(JSON.stringify(m ? { center: before(m).length > 0, every: screenCount > 1 && bars().length >= screenCount, screens: screenCount, kill: kill(m) } : { missing: true }));
"#;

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

fn script(what: &str, how: &str) -> Option<String> {
    let body = match (what, how) {
        ("facts", "") => FACTS.to_string(),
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
    let Some(s) = script(what, how) else { eprintln!("taskbar-look --facts | --login | --center on|off | --every on|off | --kill on|off"); std::process::exit(2) };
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
        for (a, b) in [("facts", ""), ("login", ""), ("center", "on"), ("center", "off"), ("every", "on"), ("every", "off"), ("kill", "on"), ("kill", "off")] { assert!(script(a, b).is_some(), "{a} {b}") }
        for (a, b) in [("", ""), ("facts", "x"), ("center", ""), ("kill", "1"), ("every", "on;")] { assert!(script(a, b).is_none(), "{a} {b}") }
    }
}
