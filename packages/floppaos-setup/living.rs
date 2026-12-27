// The living desktop (look/living-desktop) for its page in System Settings: is it on, how is it set. SPDX-License-Identifier: GPL-3.0-or-later
//   living --facts                  {"on":true,"cfg":{"Style":"corner",...}}
//   living --on | --off             this one on every screen, or the picture from before
//   living --set KEY VALUE ...      changes settings, on every screen, at once
//   living --script on|off|facts|set ...   only shows what would be sent (tests)
// Only Plasma itself may change its desktop: it gets a few lines of its own scripting language. What the settings are called and what
// they may be stands in the desktop's own list (main.xml), so nothing else can get in.
use std::process::Command;

const PLUGIN: &str = "org.floppaos.living";
const LIST: &str = "/usr/share/plasma/wallpapers/org.floppaos.living/contents/config/main.xml";

/// (name, type, default)
fn keys(xml: &str) -> Vec<(String, String, String)> {
    let part = |l: &str, a: &str, b: &str| Some(l.split_once(a)?.1.split_once(b)?.0.to_string());
    xml.lines().filter_map(|l| Some((part(l, "<entry name=\"", "\"")?, part(l, "type=\"", "\"")?, part(l, "<default>", "</default>")?))).collect()
}

/// A value as the script writes it, or None when it isn't one of this type
fn literal(kind: &str, v: &str) -> Option<String> {
    match kind {
        "Bool" => matches!(v, "true" | "false").then(|| v.into()),
        "Int" => v.parse::<i32>().ok().map(|n| n.to_string()),
        "Color" => (v.len() == 7 && v.starts_with('#') && v[1..].bytes().all(|c| c.is_ascii_hexdigit())).then(|| format!("\"{v}\"")),
        "String" => (!v.is_empty() && v.len() < 30 && v.bytes().all(|c| c.is_ascii_lowercase())).then(|| format!("\"{v}\"")),
        _ => None,
    }
}

const GROUP: &str = "d.currentConfigGroup=[\"Wallpaper\",\"org.floppaos.living\",\"General\"];";

fn script(args: &[String], list: &[(String, String, String)]) -> Option<String> {
    let all: Vec<&str> = args.iter().map(String::as_str).collect();
    Some(match all.split_first()? {
        (&"facts", _) => {
            let read: String = list.iter().filter_map(|(n, k, v)| Some(format!("r.{n}=d.readConfig(\"{n}\",{});", literal(k, v)?))).collect();
            format!("var a=desktops(),l=a.filter(function(d){{return d.wallpaperPlugin==\"{PLUGIN}\"}}),d=l[0]||a[0],r={{}};{GROUP}{read}print(JSON.stringify({{on:l.length>0,cfg:r}}))")
        }
        (&"on", _) => format!("desktops().forEach(function(d){{if(d.wallpaperPlugin!=\"{PLUGIN}\")d.wallpaperPlugin=\"{PLUGIN}\"}})"),
        (&"off", _) => format!("desktops().forEach(function(d){{if(d.wallpaperPlugin==\"{PLUGIN}\")d.wallpaperPlugin=\"org.kde.image\"}})"),
        (&"set", pairs) if !pairs.is_empty() && pairs.len() % 2 == 0 => {
            let mut write = String::new();
            for p in pairs.chunks(2) {
                let kind = &list.iter().find(|k| k.0 == p[0])?.1;
                write += &format!("d.writeConfig(\"{}\",{});", p[0], literal(kind, p[1])?);
            }
            format!("desktops().forEach(function(d){{if(d.wallpaperPlugin!=\"{PLUGIN}\")return;{GROUP}{write}d.reloadConfig()}})")
        }
        _ => return None,
    })
}

/// The text in busctl's answer: {"type":"s","data":["..."]}
fn answer(json: &str) -> Option<String> {
    let mut c = json.split_once("\"data\"")?.1.split_once('"')?.1.chars();
    let mut out = String::new();
    loop {
        match c.next()? {
            '"' => return Some(out),
            '\\' => match c.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'u' => out.push(char::from_u32(u32::from_str_radix(&c.by_ref().take(4).collect::<String>(), 16).ok()?)?),
                x => out.push(x),
            },
            x => out.push(x),
        }
    }
}

fn plasma(script: &str) -> Option<String> {
    let o = Command::new("busctl").args(["--user", "--json=short", "--timeout=8", "call", "org.kde.plasmashell", "/PlasmaShell", "org.kde.PlasmaShell", "evaluateScript", "s", script]).output().ok()?;
    o.status.success().then(|| answer(&String::from_utf8_lossy(&o.stdout))).flatten()
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let show = args.first().is_some_and(|a| a == "--script");
    if show { args.remove(0); }
    if let Some(a) = args.first_mut() { *a = a.trim_start_matches("--").to_string() }
    let list = keys(&std::fs::read_to_string(std::env::var("FLOPPAOS_LIVING").unwrap_or(LIST.into())).unwrap_or_default());
    let Some(s) = script(&args, &list) else { eprintln!("living --facts | --on | --off | --set KEY VALUE ..."); std::process::exit(2) };
    if show { println!("{s}"); return }
    let said = plasma(&s);
    if args[0] == "facts" {
        println!("{}", said.filter(|t| t.trim_start().starts_with('{')).map_or("{\"on\":false,\"missing\":true}".into(), |t| t.trim().to_string()));
    } else {
        println!("{{\"wrong\":\"{}\"}}", if said.is_some() { "" } else { "The desktop did not answer. Try again in a moment." });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_what_is_in_the_list() {
        let l = keys("<entry name=\"Style\" type=\"String\"><default>corner</default></entry>\n    <entry name=\"Color\" type=\"Color\"><default>#f58220</default></entry>\n<entry name=\"Size\" type=\"Int\"><default>100</default></entry>\n<entry name=\"Move\" type=\"Bool\"><default>true</default></entry>");
        assert_eq!(l.len(), 4);
        let s = |a: &[&str]| script(&a.iter().map(|x| x.to_string()).collect::<Vec<_>>(), &l);
        assert!(s(&["set", "Style", "clock", "Size", "120", "Move", "false", "Color", "#00FF00"]).unwrap().contains("d.writeConfig(\"Style\",\"clock\");d.writeConfig(\"Size\",120);d.writeConfig(\"Move\",false);d.writeConfig(\"Color\",\"#00FF00\");"));
        for bad in [&["set", "Style", "a\");x("][..], &["set", "Other", "1"], &["set", "Size", "1;2"], &["set", "Move", "1"], &["set", "Color", "#zz0000"], &["set", "Style"], &["set"], &["x"], &[]] { assert_eq!(s(bad), None, "{bad:?}") }
        assert!(s(&["facts"]).unwrap().contains("r.Size=d.readConfig(\"Size\",100);"));
    }
    #[test]
    fn what_plasma_says() {
        assert_eq!(answer("{\"type\":\"s\",\"data\":[\"{\\\"on\\\":true,\\\"a\\\":\\\"\\u0041\\\"}\\n\"]}").as_deref(), Some("{\"on\":true,\"a\":\"A\"}\n"));
        assert_eq!(answer("{}"), None);
    }
}
