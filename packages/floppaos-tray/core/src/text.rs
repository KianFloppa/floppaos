// SPDX-License-Identifier: GPL-3.0-or-later
//! Words that come from apps.

/// One line, without anything that is not to be seen or turns the writing around
pub fn line(t: &str) -> String {
    let t: String = t.chars().filter_map(|c| match c { '\n' | '\r' | '\t' => Some(' '), c if c.is_control() || matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}') => None, c => Some(c) }).take(300).collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The text of a tooltip may be a little HTML: only its words
pub fn plain(t: &str) -> String {
    let (mut o, mut rest) = (String::new(), t);
    while let Some(at) = rest.find(['<', '&']) {
        o += &rest[..at];
        rest = &rest[at..];
        if rest.starts_with('<') {
            let word = rest[1..].trim_start_matches('/');
            // "a < b" is no mark
            let end = rest.find('>').filter(|_| word.starts_with(|c: char| c.is_ascii_alphabetic() || c == '!'));
            let Some(end) = end else { o.push('<'); rest = &rest[1..]; continue };
            let mark: String = word.chars().take_while(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
            if ["br", "p", "div", "tr", "li", "h1", "h2", "h3"].contains(&mark.as_str()) && !o.is_empty() && !o.ends_with('\n') {
                o.push('\n');
            }
            rest = &rest[end + 1..];
        } else {
            let known = rest.find(';').filter(|e| *e < 10).and_then(|e| Some((e, match &rest[1..e] {
                "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'', "nbsp" => ' ',
                n => char::from_u32(n.strip_prefix("#x").map_or_else(|| n.strip_prefix('#')?.parse().ok(), |h| u32::from_str_radix(h, 16).ok())?)?,
            })));
            let (skip, c) = known.map_or((1, '&'), |(e, c)| (e + 1, c));
            o.push(c);
            rest = &rest[skip..];
        }
    }
    o += rest;
    o.split('\n').map(line).filter(|l| !l.is_empty()).take(12).collect::<Vec<_>>().join("\n")
}

/// The words of a menu: "_File" is what "&File" is for Qt, where a real "&" is written twice
pub fn label(t: &str) -> String {
    let (mut o, mut c, mut had) = (String::new(), t.chars().peekable(), false);
    while let Some(x) = c.next() {
        match x {
            '&' => o += "&&",
            '_' if c.peek() == Some(&'_') => { c.next(); o.push('_') }
            '_' if !had && c.peek().is_some() => { had = true; o.push('&') }
            '_' => {}
            x => o.push(x),
        }
    }
    line(&o)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words() {
        assert_eq!(line(" a\nb\u{202e}\u{7} c "), "a b c");
        assert_eq!(plain("<b>Two</b> &amp; three<br/>1 < 2 &#33;<p>&x</p>"), "Two & three\n1 < 2 !\n&x");
        assert_eq!(plain("open <"), "open <");
        assert_eq!(label("_Save __all__ & quit_x"), "&Save _all_ && quitx");
    }
}
