// SPDX-License-Identifier: GPL-3.0-or-later
//! One icon of an app: what the app says about it, and how that is told to the taskbar.

use crate::picture::{self, Shelf};
use crate::text::{line, plain};
use crate::value::V;
use serde_json::{Value, json};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Status { Passive, Active, Attention, Hidden }

impl Status {
    pub fn from(word: &str) -> Status {
        match word {
            "Passive" | "passive" => Status::Passive,
            "NeedsAttention" | "attention" => Status::Attention,
            "hidden" => Status::Hidden,
            _ => Status::Active,
        }
    }
}

/// An icon: its name, and a file for the case that no icon theme knows the name
#[derive(Default, Clone, PartialEq)]
pub struct Icon {
    pub name: String,
    pub file: String,
    /// the file is one of ours
    kept: bool,
}

impl Icon {
    pub fn new(shelf: &mut Shelf, name: &str, folder: &str, pixmaps: &V) -> Icon {
        if name.starts_with('/') {
            return Icon { file: name.into(), ..Icon::default() };
        }
        if let Some(file) = picture::find(folder, name) {
            return Icon { file, ..Icon::default() };
        }
        let file = shelf.pixmaps(pixmaps);
        Icon { name: line(name), kept: file.is_some(), file: file.unwrap_or_default() }
    }
    pub fn png(shelf: &mut Shelf, name: &str, data: &[u8]) -> Icon {
        let file = if name.is_empty() { shelf.png(data) } else { None };
        Icon { name: line(name), kept: file.is_some(), file: file.unwrap_or_default() }
    }
    pub fn free(self, shelf: &mut Shelf) { if self.kept { shelf.drop(&self.file) } }
    pub fn some(&self) -> bool { !self.name.is_empty() || !self.file.is_empty() }
    pub fn json(&self) -> Value { json!({"name": self.name, "file": self.file}) }
}

/// Our apps send a picture that never changes its color. Their icon in the theme does, and has the background that was chosen
fn ours(id: &str, program: &str) -> Option<&'static str> {
    Some(match id {
        "floppa-shot" => "floppa-shot",
        "floppa-streamchat" => "floppa-streamchat",
        "floppa-launcher" => "floppa-launcher",
        "floppa-task-manager" => "floppa-task-manager",
        "finals-data" => "floppaos-finals-data-2",
        "floppachat" => "floppaos-chat",
        _ if program == "floppa-studio" => "io.github.kianfloppa.FloppaStudio",
        _ => return None,
    })
}

#[derive(Default)]
pub struct Shown {
    pub id: String,
    pub title: String,
    pub category: String,
    pub is_menu: bool,
    pub menu: String,
    pub folder: String,
    icon: Icon,
    alarm: Icon,
    over: Icon,
    /// the color of the dot that our own apps have in their picture
    sign: Option<&'static str>,
    tip: (String, String),
}

pub struct Item {
    /// "service/path", as the watcher calls it
    pub key: String,
    pub service: String,
    pub path: String,
    pub owner: String,
    pub status: Status,
    pub shown: Shown,
    /// nothing is shown before the app has answered once
    pub ready: bool,
    pub busy: bool,
    pub again: Option<Instant>,
    pub asked: Option<Instant>,
    /// of the program: the name of an app that calls itself like many others, and the Flatpak that it runs in
    pub program: String,
    pub flatpak: String,
    pub tries: u8,
}

impl Item {
    pub fn new(key: &str) -> Option<Item> {
        let at = key.find('/')?;
        (at > 0).then(|| Item {
            key: key.into(), service: key[..at].into(), path: key[at..].into(), owner: String::new(), status: Status::Passive, shown: Shown::default(), ready: false, busy: false, again: None, asked: None,
            program: String::new(), flatpak: String::new(), tries: 0,
        })
    }

    /// The name under which settings remember it. The same names as in KDE's tray, so that what was chosen there stays
    pub fn id(&self) -> String {
        let id = &self.shown.id;
        if id.starts_with("dropbox-client-") {
            return "dropbox-client-PID".into(); // it puts a new number behind it every time
        }
        // everything made with Electron calls itself like this
        if id.starts_with("chrome_status_icon_") && !self.program.is_empty() { format!("{id}@{}", self.program) } else { id.clone() }
    }

    pub fn take(&mut self, all: &V, shelf: &mut Shelf) {
        let t = |k: &str| all.at(k).text();
        let folder = t("IconThemePath");
        let mut icon = |n: &str, p: &str| Icon::new(shelf, t(n), folder, all.at(p));
        let (i, a, o) = (icon("IconName", "IconPixmap"), icon("AttentionIconName", "AttentionIconPixmap"), icon("OverlayIconName", "OverlayIconPixmap"));
        let tip = all.at("ToolTip");
        // Discord and others only have the title of the tooltip
        let title = plain(tip.nth(2).text());
        let menu = t("Menu");
        let new = Shown {
            id: line(t("Id")), title: Some(line(t("Title"))).filter(|t| !t.is_empty()).unwrap_or_else(|| title.lines().next().unwrap_or("").into()), category: t("Category").into(), is_menu: all.at("ItemIsMenu").yes(),
            // the second is how KDE's library says that there is none
            menu: if menu == "/" || menu == "/NO_DBUSMENU" { String::new() } else { menu.into() }, folder: folder.into(), icon: i, alarm: a, over: o, sign: picture::sign(all.at("IconPixmap")),
            tip: if title.is_empty() { Default::default() } else { (title, plain(tip.nth(3).text())) },
        };
        self.status = Status::from(t("Status"));
        self.ready = true;
        std::mem::replace(&mut self.shown, new).free(shelf);
    }

    pub fn json(&self) -> Value {
        let s = &self.shown;
        let alarm = self.status == Status::Attention;
        let mut o = json!({"kind": "app", "key": self.key, "id": self.id(), "title": s.title, "icon": if alarm && s.alarm.some() { s.alarm.json() } else { s.icon.json() },
            "over": if s.over.some() { s.over.json() } else { Value::Null }, "tip": [s.tip.0, s.tip.1], "alarm": alarm, "menu": !s.menu.is_empty()});
        if let Some(name) = ours(&s.id, &self.program).filter(|_| s.icon.name.is_empty()) {
            // the picture stays for the case that the theme does not have it
            o["icon"]["name"] = json!(name);
            o["sign"] = json!(s.sign);
        }
        o
    }
}

impl Shown {
    pub fn free(self, shelf: &mut Shelf) { [self.icon, self.alarm, self.over].into_iter().for_each(|i| i.free(shelf)); }
}
