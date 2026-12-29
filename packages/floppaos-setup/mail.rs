// Email: opens your mail site in the browser, and new emails from email links. Asks once which site. SPDX-License-Identifier: GPL-3.0-or-later
use std::path::PathBuf;
use std::{env, fs, process::Command};

const SITES: [(&str, &str, &str); 3] = [("proton", "Proton Mail", "https://mail.proton.me/"), ("gmail", "Gmail", "https://mail.google.com/mail/"), ("outlook", "Outlook", "https://outlook.live.com/mail/")];

fn quote(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"_.-~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
fn unquote(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        let code = (b[i] == b'%').then(|| s.get(i + 1..i + 3)).flatten().filter(|h| h.bytes().all(|c| c.is_ascii_hexdigit())).and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(code.unwrap_or(b[i]));
        i += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}
fn is_mail(link: &str) -> bool { link.get(..7).is_some_and(|s| s.eq_ignore_ascii_case("mailto:")) }

/// The web address for this site: the inbox, or a new email for a mailto: link
fn address(site: &str, link: &str) -> String {
    match site {
        _ if !is_mail(link) => SITES.iter().find(|s| s.0 == site).map_or(String::new(), |s| s.2.into()),
        "proton" => format!("https://mail.proton.me/inbox/#mailto={}", quote(link)),
        "gmail" => format!("https://mail.google.com/mail/?extsrc=mailto&url={}", quote(link)),
        _ => {
            let (to, rest) = link[7..].split_once('?').unwrap_or((&link[7..], ""));
            // in mailto links a plus is a plus, not a space
            let fields: Vec<(String, String)> = rest.split('&').filter_map(|f| f.split_once('=')).map(|(k, v)| (unquote(k).to_lowercase(), unquote(v))).filter(|f| !f.1.is_empty()).collect();
            let field = |k: &str| fields.iter().rev().find(|f| f.0 == k).map(|f| f.1.clone()).unwrap_or_default();
            let all = [unquote(to), field("to")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(",");
            let parts: Vec<String> = ["to", "cc", "bcc", "subject", "body"].iter().map(|k| (k, if *k == "to" { all.clone() } else { field(k) })).filter(|p| !p.1.is_empty()).map(|(k, v)| format!("{k}={}", quote(&v))).collect();
            format!("https://outlook.live.com/mail/0/deeplink/compose?{}", parts.join("&"))
        }
    }
}

fn choose(file: &PathBuf) -> Option<String> {
    let o = Command::new("kdialog").args(["--title", "Email", "--menu", "Which email do you use?"]).args(SITES.iter().flat_map(|s| [s.0, s.1])).output().ok()?;
    let site = String::from_utf8_lossy(&o.stdout).trim().to_string();
    SITES.iter().any(|s| s.0 == site).then(|| {
        let _ = file.parent().map(fs::create_dir_all);
        let _ = fs::write(file, format!("{site}\n"));
        site
    })
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if let [test, site, link] = &args[..] && test == "--address" { return println!("{}", address(site, link)) }
    let config = env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".config"));
    let file = config.join("floppaos/mail");
    let saved = fs::read_to_string(&file).map(|t| t.trim().to_string()).ok().filter(|s| SITES.iter().any(|x| x.0 == s));
    let site = saved.filter(|_| !args.iter().any(|a| a == "--choose")).or_else(|| choose(&file));
    if let Some(site) = site {
        let _ = Command::new("xdg-open").arg(address(&site, args.iter().find(|a| is_mail(a)).map_or("", |a| a))).status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn links() {
        assert_eq!(address("gmail", ""), "https://mail.google.com/mail/");
        assert_eq!(address("proton", "mailto:a@b.de?subject=Hi"), "https://mail.proton.me/inbox/#mailto=mailto%3Aa%40b.de%3Fsubject%3DHi");
        assert_eq!(address("outlook", "MAILTO:a+1@b.de?Subject=A%20%26%20B+C&to=c@d.de&cc="), "https://outlook.live.com/mail/0/deeplink/compose?to=a%2B1%40b.de%2Cc%40d.de&subject=A%20%26%20B%2BC");
        assert_eq!(unquote("100%25 %zz ä"), "100% %zz ä");
    }
}
