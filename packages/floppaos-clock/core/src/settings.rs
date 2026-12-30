// SPDX-License-Identifier: GPL-3.0-or-later
//! Settings of the clocks. Only Plasma itself may change its taskbar while it runs, so it gets a few lines of its own scripting language.

use floppaclock::{city, zone};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

const OURS: &str = "org.floppaos.clock";
const KDES: &str = "org.kde.plasma.digitalclock";

/// KDE's names for everything somebody can set, what it is when nobody has, and what may stand there
const KEYS: &[(&str, &str, Kind)] = &[
    ("showDate", "true", Kind::Yes), ("dateDisplayFormat", "0", Kind::One(&["Adaptive", "BesideTime", "BelowTime"])), ("showSeconds", "1", Kind::One(&["Never", "ToolTip", "Always"])), ("showLocalTimezone", "false", Kind::Yes),
    ("displayTimezoneFormat", "0", Kind::One(&["Code", "FullText", "UTCOffset"])), ("use24hFormat", "1", Kind::Number(0, 2)), ("dateFormat", "shortDate", Kind::Of(&["shortDate", "longDate", "isoDate", "custom"])), ("customDateFormat", "ddd d", Kind::Text),
    ("autoFontAndSize", "true", Kind::Yes), ("fontFamily", "", Kind::Text), ("fontWeight", "50", Kind::Number(1, 1000)), ("fontStyleName", "", Kind::Text), ("boldText", "false", Kind::Yes), ("italicText", "false", Kind::Yes), ("fontSize", "10", Kind::Number(4, 200)),
    ("selectedTimeZones", "Local", Kind::List), ("lastSelectedTimezone", "Local", Kind::Zone), ("wheelChangesTimezone", "false", Kind::Yes), ("showWeekNumbers", "false", Kind::Yes), ("firstDayOfWeek", "-1", Kind::Number(-1, 6)), ("enabledCalendarPlugins", "", Kind::List), ("pin", "false", Kind::Yes),
];

enum Kind { Yes, Number(i64, i64), One(&'static [&'static str]), Of(&'static [&'static str]), Text, Zone, List }

/// How it stands in a script, or nothing when it does not fit
fn literal(key: &str, kind: &Kind, v: &str) -> Option<String> {
    let text = |s: &str| json!(s).to_string().replace('\u{2028}', " ").replace('\u{2029}', " ");
    let place = |z: &str| z == "Local" || zone::known(z);
    match kind {
        Kind::Yes => matches!(v, "true" | "false").then(|| v.into()),
        Kind::Number(a, b) => v.parse::<i64>().ok().filter(|n| (a..=b).contains(&n)).map(|n| n.to_string()),
        // KDE keeps these as words
        Kind::One(l) => l.iter().find(|w| **w == v).map(|w| text(w)),
        Kind::Of(l) => l.contains(&v).then(|| text(v)),
        Kind::Text => (v.len() < 200 && !v.contains(['\n', '\0'])).then(|| text(v)),
        Kind::Zone => place(v).then(|| text(v)),
        Kind::List => {
            let l: Vec<&str> = v.split(',').filter(|s| !s.is_empty()).collect();
            let fits = |s: &&str| if key == "selectedTimeZones" { place(s) } else { s.len() < 100 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) };
            (l.iter().all(fits) && !(l.is_empty() && key == "selectedTimeZones")).then(|| json!(l).to_string())
        }
    }
}

// the ones in taskbars first, then the ones on the desktop
macro_rules! clocks { () => { r#"const TYPES = ["org.floppaos.clock", "org.kde.plasma.digitalclock"];
const clocks = panels().map(p => [p, "panel"]).concat(desktops().map(d => [d, "desktop"])).reduce((l, [p, where]) => l.concat(p.widgets().filter(w => TYPES.includes(w.type)).map(w => ({ w: w, where: where, screen: p.screen, height: p.height, upright: ["left", "right"].includes(p.location) }))), []);
"# } }

pub const FACTS: &str = concat!("(() => {", clocks!(), r#"print(JSON.stringify(clocks.map(c => {
    const o = { id: c.w.id, where: c.where, screen: c.screen, height: c.height, upright: c.upright, shortcut: String(c.w.globalShortcut || ""), old: c.w.type !== TYPES[0], raw: {} };
    c.w.currentConfigGroup = ["Appearance"];
    for (const k of Array.from(c.w.configKeys)) o.raw[k] = String(c.w.readConfig(k, ""));
    return o;
}))); })();"#);

pub fn set(which: &str, pairs: &[&str]) -> Option<String> {
    if pairs.is_empty() || pairs.len() % 2 != 0 || which != "all" && which.parse::<u32>().is_err() { return None }
    let mut write = String::new();
    for p in pairs.chunks(2) {
        if p[0] == "shortcut" {
            let fits = p[1].len() < 60 && p[1].chars().all(|c| !c.is_control() && c != '"' && c != '\\');
            write += &format!("c.w.globalShortcut = {};", fits.then(|| json!(p[1]))?);
            continue;
        }
        let k = KEYS.iter().find(|k| k.0 == p[0])?;
        write += &format!("c.w.writeConfig(\"{}\", {});", k.0, literal(k.0, &k.2, p[1])?);
    }
    let one = if which == "all" { String::new() } else { format!(".filter(c => c.w.id === {which})") };
    Some(format!("(() => {{{}clocks{one}.forEach(c => {{ c.w.currentConfigGroup = [\"Appearance\"]; {write} c.w.reloadConfig(); }}); }})();", clocks!()))
}

/// What Plasma has written down, as the page wants it: words become numbers, lists become lists, what is missing is KDE's default
pub fn facts(said: Option<&str>) -> Value {
    let Some(Value::Array(mut l)) = said.and_then(|s| serde_json::from_str(s.trim()).ok()) else { return json!({"missing": true}) };
    let cities = city::Cities::new(&city::language());
    for c in &mut l {
        let raw = c["raw"].take();
        let mut cfg = serde_json::Map::new();
        for (key, plain, kind) in KEYS {
            let v = raw[*key].as_str().filter(|s| !s.is_empty()).unwrap_or(plain);
            cfg.insert((*key).into(), match kind {
                Kind::Yes => json!(v == "true"),
                Kind::Number(..) => json!(v.parse::<i64>().unwrap_or_else(|_| plain.parse().unwrap_or(0))),
                Kind::One(w) => json!(w.iter().position(|w| w.eq_ignore_ascii_case(v)).map_or_else(|| v.parse().unwrap_or(0), |i| i as i64)),
                Kind::List => json!(v.split(',').filter(|s| !s.is_empty()).collect::<Vec<_>>()),
                _ => json!(v),
            });
        }
        // an empty format is something somebody chose
        if raw["customDateFormat"] == "" { cfg.insert("customDateFormat".into(), json!("")); }
        c.as_object_mut().unwrap().remove("raw");
        // the place it shows, for the example on the page, and the names of all its places
        let now = zone::now_ms() / 1000;
        let at = |id: &str| zone::Zone::open(id).map_or((0, "UTC".into(), id.to_string()), |z| { let (o, code) = z.at(now); (o, code, z.id) });
        let (o, code, id) = at(cfg["lastSelectedTimezone"].as_str().unwrap_or("Local"));
        c["here"] = json!({"minutes": (o - at("Local").0) / 60, "code": code, "city": cities.name(&id), "utc": zone::from_utc(o)});
        c["names"] = cfg["selectedTimeZones"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|z| *z != "Local").map(|z| (z.to_string(), json!(cities.name(z)))).collect::<serde_json::Map<_, _>>().into();
        c["cfg"] = Value::Object(cfg);
    }
    let missing = l.is_empty();
    let id = zone::local_id().unwrap_or("UTC".into());
    json!({"clocks": l, "missing": missing, "local": {"id": id, "city": cities.name(&id)}})
}

pub fn plasma(script: &str) -> Option<String> {
    let o = Command::new("busctl").args(["--user", "--json=short", "--timeout=8", "call", "org.kde.plasmashell", "/PlasmaShell", "org.kde.PlasmaShell", "evaluateScript", "s", script]).output().ok()?;
    let v: Value = o.status.success().then(|| serde_json::from_slice(&o.stdout).ok())??;
    v["data"][0].as_str().map(String::from)
}

// ---- from KDE's clock

/// Only the name of the clock changes: its number, its place and all its settings stay, they are called the same here
fn ours(text: &str) -> Option<String> {
    let (mut out, mut inside, mut found) = (String::with_capacity(text.len()), false, false);
    for l in text.split_inclusive('\n') {
        let t = l.trim_end();
        if t.starts_with('[') {
            // [Containments][2][Applets][7]
            let p: Vec<&str> = t.trim_matches(['[', ']']).split("][").collect();
            inside = p.len() == 4 && p[0] == "Containments" && p[2] == "Applets";
        }
        if inside && t.strip_prefix("plugin=") == Some(KDES) {
            found = true;
            out += &l.replacen(KDES, OURS, 1);
        } else {
            out += l;
        }
    }
    found.then_some(out)
}

fn swap(file: &Path) -> std::io::Result<()> {
    // a link to somewhere else stays a link
    let file = std::fs::canonicalize(file)?;
    let Some(new) = ours(&std::fs::read_to_string(&file)?) else { return Ok(()) };
    let part = file.with_extension("floppaos-part");
    std::fs::write(&part, new)?;
    std::fs::set_permissions(&part, std::fs::metadata(&file)?.permissions())?;
    std::fs::File::open(&part)?.sync_all()?;
    std::fs::rename(&part, &file)
}

pub fn take_over() {
    // only when ours is really there
    if !Path::new("/usr/share/plasma/plasmoids").join(OURS).join("metadata.json").exists() { return }
    let Some(home) = std::env::var_os("XDG_CONFIG_HOME").filter(|h| !h.is_empty()).map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config"))) else { return };
    let file = home.join("plasma-org.kde.plasma.desktop-appletsrc");
    if let Err(e) = swap(&file) && e.kind() != std::io::ErrorKind::NotFound { eprintln!("clock: {}: {e}", file.display()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_fits() {
        let s = |k, v| set("all", &[k, v]).is_some();
        for (k, v) in [("showDate", "false"), ("showSeconds", "Always"), ("use24hFormat", "2"), ("customDateFormat", "d MMM \"yyyy\""), ("selectedTimeZones", "Local,America/New_York"), ("lastSelectedTimezone", "Asia/Tokyo"), ("enabledCalendarPlugins", ""), ("enabledCalendarPlugins", "holidaysevents,pimevents"), ("shortcut", "Meta+C"), ("shortcut", ""), ("firstDayOfWeek", "-1")] { assert!(s(k, v), "{k} {v}") }
        for (k, v) in [("showDate", "1"), ("showSeconds", "2"), ("use24hFormat", "3"), ("selectedTimeZones", ""), ("selectedTimeZones", "../../x"), ("lastSelectedTimezone", "Europe/Nowhere"), ("enabledCalendarPlugins", "a/b"), ("shortcut", "\""), ("nothing", "1"), ("fontSize", "x"), ("fontFamily", "a\nb")] { assert!(!s(k, v), "{k} {v}") }
        assert!(set("x", &["showDate", "true"]).is_none() && set("7", &["showDate"]).is_none() && set("7", &[]).is_none());
        let s = set("7", &["customDateFormat", "\"); evil(\"", "showDate", "true"]).unwrap();
        assert!(s.contains(r#"c.w.writeConfig("customDateFormat", "\"); evil(\"");c.w.writeConfig("showDate", true);"#) && s.contains("c.w.id === 7"));
    }

    #[test]
    fn as_plasma_says_it() {
        let f = facts(Some(r#"[{"id":7,"where":"panel","raw":{"showSeconds":"Always","dateDisplayFormat":"2","customDateFormat":"d MMM yyyy","selectedTimeZones":"Local,Asia/Tokyo","showDate":"false","fontSize":"11"}}]"#));
        let c = &f["clocks"][0]["cfg"];
        assert_eq!((&c["showSeconds"], &c["dateDisplayFormat"], &c["showDate"], &c["selectedTimeZones"], &c["fontSize"], &c["use24hFormat"], &c["enabledCalendarPlugins"]), (&json!(2), &json!(2), &json!(false), &json!(["Local", "Asia/Tokyo"]), &json!(11), &json!(1), &json!([])));
        assert_eq!((facts(None)["missing"].clone(), facts(Some("[]"))["missing"].clone(), facts(Some("Error"))["missing"].clone()), (json!(true), json!(true), json!(true)));
    }

    #[test]
    fn the_old_clock_becomes_ours() {
        let old = "[Containments][2]\nplugin=org.kde.panel\n\n[Containments][2][Applets][7]\nimmutability=1\nplugin=org.kde.plasma.digitalclock\n\n[Containments][2][Applets][7][Configuration][Appearance]\nshowSeconds=Always\nplugin=org.kde.plasma.digitalclock\n\n[Containments][2][General]\nAppletOrder=4;7\n";
        let new = ours(old).unwrap();
        assert_eq!(new, old.replacen(KDES, OURS, 1));
        assert!(ours(&new).is_none() && ours("").is_none());
    }
}
