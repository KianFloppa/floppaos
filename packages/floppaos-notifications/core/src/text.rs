// SPDX-License-Identifier: GPL-3.0-or-later
//! Text from apps is not trusted. Out comes text with a handful of tags that we wrote ourselves, whatever came in.

/// More than anybody reads in a message
const LONG: usize = 6000;
const PICTURES: usize = 2;

/// Plain words of one line: names, titles, buttons
pub fn line(t: &str, most: usize) -> String {
    let mut out: String = t.chars().map(|c| if c.is_control() { ' ' } else { c }).filter(|c| !hidden(*c)).take(most).collect();
    if t.chars().nth(most).is_some() {
        out.push('\u{2026}');
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Marks that turn the direction of the text around can make a file "gnp.exe" look like "exe.png"
fn hidden(c: char) -> bool { matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}') }

pub fn escape(t: &str) -> String {
    let mut o = String::with_capacity(t.len());
    for c in t.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            c => o.push(c),
        }
    }
    o
}

/// Links that may be opened from a message. Not "javascript:" and the like, and no files that would run something
pub fn link(url: &str) -> Option<String> {
    let url = url.trim();
    let scheme = url.split_once(':')?.0.to_ascii_lowercase();
    let fine = !scheme.is_empty() && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) && !["javascript", "data", "vbscript"].contains(&scheme.as_str());
    (fine && url.len() < 4000 && !url.chars().any(|c| c.is_control())).then(|| url.to_string())
}

/// The path of a file on this PC: "/home/x", "file:///home/x"
pub fn local(url: &str) -> Option<String> {
    if url.starts_with('/') {
        return Some(url.to_string());
    }
    let rest = url.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    rest.starts_with('/').then(|| decode(rest))
}

fn decode(t: &str) -> String {
    let b = t.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| t.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// "file:///home/x%20y" from "/home/x y"
pub fn url(path: &str) -> String {
    let mut o = String::from("file://");
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~+,=@:!$'()*".contains(&b) { o.push(b as char) } else { o.push_str(&format!("%{b:02X}")) }
    }
    o
}

/// One sign out of "&lt;", "&#39;", "&#x41;", and how long it was
fn entity(t: &str) -> Option<(char, usize)> {
    let end = t.char_indices().take(10).find(|(_, c)| *c == ';')?.0;
    let name = &t[1..end];
    let c = match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        n => char::from_u32(match n.strip_prefix('#')?.strip_prefix(['x', 'X']) {
            Some(h) => u32::from_str_radix(h, 16).ok()?,
            None => n[1..].parse().ok()?,
        })?,
    };
    Some((c, end + 1))
}

/// The tag at the start of the text: its name, is it a closing one, its attributes, and how long it was
fn tag(t: &str) -> Option<(String, bool, Vec<(String, String)>, usize)> {
    let b = t.as_bytes();
    let closing = b.get(1) == Some(&b'/');
    let start = 1 + usize::from(closing);
    if !b.get(start)?.is_ascii_alphabetic() {
        return None;
    }
    // the end, not inside of quotes
    let mut quote = 0;
    let end = b.iter().enumerate().skip(start).find(|(_, c)| {
        match **c {
            c if quote != 0 => quote = if c == quote { 0 } else { quote },
            c @ (b'"' | b'\'') => quote = c,
            b'>' => return true,
            _ => {}
        }
        false
    })?.0;
    let inside = &t[start..end];
    let cut = inside.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(inside.len());
    let mut rest = &inside[cut..];
    // "a < b and c > d", or a mail address: words, not a tag
    if !(rest.is_empty() || rest.starts_with(|c: char| c.is_whitespace() || c == '/')) {
        return None;
    }
    let mut with = vec![];
    while let Some((k, v)) = rest.split_once('=') {
        let v = v.trim_start();
        let (value, after) = match v.chars().next() {
            Some(q @ ('"' | '\'')) => v[1..].split_once(q).unwrap_or((&v[1..], "")),
            _ => v.split_at(v.find(char::is_whitespace).unwrap_or(v.len())),
        };
        let k = k.split_whitespace().last().unwrap_or("").trim_start_matches('/').to_ascii_lowercase();
        with.push((k, plain(value)));
        rest = after;
    }
    Some((inside[..cut].to_ascii_lowercase(), closing, with, end + 1))
}

/// "&amp;" and its friends back into signs
fn plain(t: &str) -> String {
    let (mut o, mut i) = (String::new(), 0);
    while let Some(c) = t[i..].chars().next() {
        let (c, n) = if c == '&' { entity(&t[i..]).unwrap_or(('&', 1)) } else { (c, c.len_utf8()) };
        o.push(c);
        i += n;
    }
    o
}

/// A cleaned body: the text with our own tags, the pictures that were in it (files on this PC), and the same without tags
#[derive(Default, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Body {
    pub rich: String,
    pub pictures: Vec<String>,
    /// is there any tag at all? Plain text is cheaper to show
    pub tags: bool,
}

pub fn body(t: &str) -> Body {
    let t = t.trim();
    let mut b = Body::default();
    let mut open: Vec<&'static str> = vec![];
    let (mut i, mut n) = (0, 0);
    let mut lines = 0; // line ends that wait for the next word, so that there are none at the end and never two in a row
    let mut space = false;
    macro_rules! put {
        ($s:expr) => {{
            if std::mem::take(&mut lines) > 0 && !b.rich.is_empty() {
                b.rich.push_str("<br/>");
            }
            b.rich.push_str($s);
        }};
    }
    while let Some(c) = t[i..].chars().next() {
        if n >= LONG {
            put!("\u{2026}");
            break;
        }
        if c == '<'
            && let Some((name, closing, with, len)) = tag(&t[i..])
        {
            i += len;
            let get = |k: &str| with.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
            let name = match name.as_str() {
                "b" | "strong" => "b",
                "i" | "em" => "i",
                "u" => "u",
                "a" => "a",
                "br" | "p" | "tr" | "div" | "li" => {
                    lines += 1;
                    space = false;
                    continue;
                }
                "td" | "th" => {
                    space = true;
                    continue;
                }
                "img" => {
                    let file = get("src").and_then(local).filter(|f| crate::picture::fits(f));
                    match (file, get("alt")) {
                        (Some(f), _) => if b.pictures.len() < PICTURES { b.pictures.push(f) },
                        (None, Some(alt)) if !alt.trim().is_empty() => put!(&escape(&line(alt, 200))),
                        _ => {}
                    }
                    continue;
                }
                _ => continue,
            };
            if closing {
                // everything that was opened inside of it ends too
                if let Some(at) = open.iter().rposition(|o| *o == name) {
                    for o in open.drain(at..).rev() {
                        b.rich.push_str(&format!("</{o}>"));
                    }
                }
                continue;
            }
            if open.contains(&name) || open.len() > 8 {
                continue;
            }
            if space && !b.rich.is_empty() && lines == 0 {
                b.rich.push(' ');
            }
            space = false;
            if name == "a" {
                let Some(to) = get("href").and_then(link) else { continue };
                put!(&format!("<a href=\"{}\">", escape(&to)));
            } else {
                put!(&format!("<{name}>"));
            }
            b.tags = true;
            open.push(name);
            continue;
        }
        let (c, len) = if c == '&' { entity(&t[i..]).unwrap_or(('&', 1)) } else { (c, c.len_utf8()) };
        i += len;
        n += 1;
        if c == '\n' {
            lines += 1;
            space = false;
        } else if c.is_whitespace() && c != '\u{a0}' {
            space = true;
        } else if !c.is_control() && !hidden(c) {
            let gap = std::mem::take(&mut space) && lines == 0 && !b.rich.is_empty();
            put!(if gap { " " } else { "" });
            match c {
                '&' | '<' | '>' | '"' => b.rich.push_str(&escape(c.encode_utf8(&mut [0; 4]))),
                c => b.rich.push(c),
            }
        }
    }
    for o in open.drain(..).rev() {
        b.rich.push_str(&format!("</{o}>"));
    }
    b
}

/// The same as plain text, for screen readers and for "Copy"
pub fn without_tags(rich: &str) -> String {
    let (mut o, mut i) = (String::new(), 0);
    while let Some(c) = rich[i..].chars().next() {
        if c == '<' {
            let end = rich[i..].find('>').map_or(rich.len(), |e| i + e + 1);
            if rich[i..end].starts_with("<br") {
                o.push('\n');
            }
            i = end;
            continue;
        }
        let (c, n) = if c == '&' { entity(&rich[i..]).unwrap_or(('&', 1)) } else { (c, c.len_utf8()) };
        o.push(c);
        i += n;
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    fn r(t: &str) -> String { body(t).rich }
    #[test]
    fn harmless() {
        assert_eq!(r("Hello <b>you</b> &amp; me"), "Hello <b>you</b> &amp; me");
        assert_eq!(r("a < b and c > d, x<y"), "a &lt; b and c &gt; d, x&lt;y");
        assert_eq!(r("<kian@example.org> wrote"), "&lt;kian@example.org&gt; wrote");
        assert_eq!(r("AT&T & Co &#39;x&#x41;"), "AT&amp;T &amp; Co 'xA");
        assert_eq!(r("one\n  \n\ntwo\n"), "one<br/>two");
        assert_eq!(r("one<br>two<br></br>three"), "one<br/>two<br/>three");
        assert_eq!(r("<table><tr><td>a</td><td>b</td></tr><tr><td>c</td></tr></table>"), "a b<br/>c");
        assert_eq!(r("two  <b>words</b> here"), "two <b>words</b> here");
        assert!(!body("a &amp; b").tags && body("<i>a</i>").tags);
    }
    #[test]
    fn bad_things() {
        assert_eq!(r("<script>alert(1)</script>x"), "alert(1)x");
        assert_eq!(r("<b onclick='x'>hi"), "<b>hi</b>");
        assert_eq!(r("<b><i>x</b>y</i>"), "<b><i>x</i></b>y");
        assert_eq!(r("<a href=\"javascript:x\">click</a>"), "click");
        assert_eq!(r("<a href='https://a.org/?a=1&b=2\" onx=\"'>c</a>"), "<a href=\"https://a.org/?a=1&amp;b=2&quot; onx=&quot;\">c</a>");
        assert_eq!(body("<img src=\"https://spy.example/x.png\" alt=\"A cat\"/>"), Body { rich: "A cat".into(), ..Default::default() });
        assert_eq!(r("<style>b</style><font size=99>big</font>"), "bbig");
        assert_eq!(r("&lt;img src=x&gt;"), "&lt;img src=x&gt;");
        assert_eq!(r("<b"), "&lt;b");
        assert_eq!(r("photo\u{202e}gnp.exe"), "photognp.exe");
        let long = "x".repeat(100_000);
        assert!(r(&long).len() < LONG + 10);
        // whatever comes in, every tag that opens closes again
        for t in ["<b><b><b>", "</b></i>", "<a><a href=x:y><u>", "<<<b>>>", "&&&#;&#x;&#99999999;", "<img", "<a href=", "<a href='", "ä<b>ö</b", "<b \u{0}>"] {
            let o = r(t);
            for n in ["b", "i", "u", "a"] {
                assert_eq!(o.matches(&format!("<{n}>")).count() + o.matches(&format!("<{n} ")).count(), o.matches(&format!("</{n}>")).count(), "{t} {o}");
            }
        }
    }
    #[test]
    fn small_things() {
        assert_eq!(line(" a\nb\tc ", 50), "a b c");
        assert_eq!(line("abcdef", 3), "abc\u{2026}");
        assert_eq!(local("file:///home/a%20b").as_deref(), Some("/home/a b"));
        assert_eq!(local("https://x/y"), None);
        assert_eq!(local("file://server/x"), None);
        assert_eq!(url("/home/a b/ü"), "file:///home/a%20b/%C3%BC");
        assert_eq!(without_tags("<b>a</b> &amp; b<br/>c"), "a & b\nc");
        assert!(link("mailto:a@b.c").is_some() && link("kdeconnect://x").is_some() && link("no link").is_none());
    }
}
