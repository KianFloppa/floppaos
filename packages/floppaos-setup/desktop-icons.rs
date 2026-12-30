// The icons on the desktop: size, room for the names, order. For the page "Desktop icons" in System Settings.
// SPDX-License-Identifier: GPL-3.0-or-later
//   desktop-icons --facts              {"size":3,"room":1,"lines":2,...}
//   desktop-icons --set KEY VALUE      only what is in KEYS below
//   desktop-icons --script ...         only shows what would be sent (tests)
#[path = "plasma.rs"]
mod plasma;

/// Key of the page, KDE's own name for it, what it is without a choice, how many values there are
const KEYS: [(&str, &str, u8, u8); 9] = [
    ("size", "iconSize", 3, 7),          // 22, 32, 48, 64, 96, 128, 256 pixels
    ("room", "labelWidth", 1, 3),
    ("lines", "textLines", 2, 6),
    ("sort", "sortMode", 1, 5),          // by hand, name, size, type, date: KDE's numbers are in ORDERS
    ("columns", "arrangement", 0, 2),
    ("right", "alignment", 0, 2),
    ("locked", "locked", 0, 2),
    ("previews", "previews", 1, 2),
    ("tips", "toolTips", 0, 2),
];
/// What KDE's code calls them (the text in its settings file is wrong: 0 is not "by hand")
const ORDERS: [i8; 5] = [-1, 0, 1, 6, 2];
const SWITCHES: [&str; 3] = ["locked", "previews", "tips"];
// a desktop without icons (another kind, or made by somebody) has no such settings and is left alone
const DESKS: &str = r#"const desks = desktops().filter(d => d.type === "org.floppaos.desktop" || d.type === "org.kde.plasma.folder" || d.type === "org.kde.desktopcontainment");"#;

fn script(a: &[&str]) -> Option<String> {
    let body = match a {
        ["--facts"] => {
            let l: Vec<String> = KEYS.iter().map(|(k, name, plain, _)| {
                if SWITCHES.contains(k) { format!("{k}: String(d.readConfig(\"{name}\", {})) === \"true\"", *plain == 1) } else if *k == "sort" { format!("{k}: Math.max(0, {ORDERS:?}.indexOf(Number(d.readConfig(\"{name}\", 0))))") } else { format!("{k}: Number(d.readConfig(\"{name}\", {plain}))") }
            }).collect();
            format!("const d = desks[0]; if (!d) {{ print(\"{{\\\"missing\\\":true}}\"); return; }} d.currentConfigGroup = [\"General\"]; print(JSON.stringify({{ {}, screens: desks.length }}));", l.join(", "))
        }
        ["--set", key, value] => {
            let (k, name, _, many) = KEYS.iter().find(|x| x.0 == *key)?;
            let n: u8 = value.parse().ok().filter(|n| n < many)?;
            let v = if SWITCHES.contains(k) { (n == 1).to_string() } else if *k == "lines" { n.max(1).to_string() } else if *k == "sort" { ORDERS[n as usize].to_string() } else { n.to_string() };
            format!("desks.forEach(d => {{ d.currentConfigGroup = [\"General\"]; d.writeConfig(\"{name}\", {v}); d.reloadConfig(); }});")
        }
        _ => return None,
    };
    Some(format!("(() => {{{DESKS}{body}}})();"))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut a: Vec<&str> = args.iter().map(String::as_str).collect();
    let show = a.first() == Some(&"--script");
    if show { a.remove(0); }
    let Some(s) = script(&a) else { eprintln!("desktop-icons --facts | --set KEY VALUE"); std::process::exit(2) };
    if show { println!("{s}"); return }
    let said = plasma::run(&s);
    if a[0] == "--facts" { println!("{}", said.filter(|t| t.trim_start().starts_with('{')).map_or("{\"missing\":true}".into(), |t| t.trim().to_string())); return }
    println!("{{\"wrong\":\"{}\"}}", if said.is_some_and(|t| t.trim().is_empty()) { "" } else { "The desktop did not answer. Try again in a moment." });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_what_is_known() {
        for (k, _, plain, many) in KEYS { assert!(plain < many && script(&["--set", k, "0"]).is_some() && script(&["--set", k, &many.to_string()]).is_none(), "{k}") }
        for a in [&["--set", "size", "x"][..], &["--set", "size"], &["--set", "nothing", "1"], &["--set", "size", "1;"], &[], &["--facts", "x"]] { assert!(script(a).is_none(), "{a:?}") }
        assert!(script(&["--set", "locked", "1"]).unwrap().contains("\"locked\", true"));
        assert!(script(&["--set", "sort", "0"]).unwrap().contains("\"sortMode\", -1") && script(&["--set", "sort", "3"]).unwrap().contains("\"sortMode\", 6"));
    }
}
