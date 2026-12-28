// The living desktop (look/living-desktop) for its page in System Settings: is it on, how is it set. SPDX-License-Identifier: GPL-3.0-or-later
//   living --facts                  {"on":true,"cfg":{"Style":"corner",...}}
//   living --on | --off             this one on every screen, or the picture from before
//   living --set KEY VALUE ...      changes settings, on every screen, at once
//   living --script on|off|facts|set ...   only shows what would be sent (tests)
// What the settings are called and what
// they may be stands in the desktop's own list (main.xml), so nothing else can get in.
#[path = "plasma.rs"]
mod plasma;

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

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let show = args.first().is_some_and(|a| a == "--script");
    if show { args.remove(0); }
    if let Some(a) = args.first_mut() { *a = a.trim_start_matches("--").to_string() }
    let list = keys(&std::fs::read_to_string(std::env::var("FLOPPAOS_LIVING").unwrap_or(LIST.into())).unwrap_or_default());
    let Some(s) = script(&args, &list) else { eprintln!("living --facts | --on | --off | --set KEY VALUE ..."); std::process::exit(2) };
    if show { println!("{s}"); return }
    let said = plasma::run(&s);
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
        assert_eq!(plasma::answer("{\"type\":\"s\",\"data\":[\"{\\\"on\\\":true,\\\"a\\\":\\\"\\u0041\\\"}\\n\"]}").as_deref(), Some("{\"on\":true,\"a\":\"A\"}\n"));
        assert_eq!(plasma::answer("{}"), None);
    }
}
