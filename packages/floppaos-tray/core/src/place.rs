// SPDX-License-Identifier: GPL-3.0-or-later
//! Where every icon is: in the taskbar, behind the arrow, or not at all; and in which order. The settings are those of KDE's tray.

use crate::item::Status;
use serde_json::Value;

#[derive(Default)]
pub struct Wishes {
    pub shown: Vec<String>,
    pub hidden: Vec<String>,
    pub off: Vec<String>,
    pub all: bool,
}

impl Wishes {
    pub fn from(v: &Value) -> Wishes {
        let l = |k: &str| v[k].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
        Wishes { shown: l("shown"), hidden: l("hidden"), off: l("off"), all: v["all"] == true }
    }

    pub fn place(&self, id: &str, status: Status) -> &'static str {
        let is = |l: &[String]| l.iter().any(|x| x == id);
        if self.all || is(&self.shown) {
            return "bar";
        }
        match status {
            _ if is(&self.off) => "off",
            Status::Hidden => "off",
            Status::Passive => "behind",
            _ if is(&self.hidden) => "behind",
            _ => "bar",
        }
    }
}

/// Apps first, then what belongs to the system, as people know it from KDE's tray; inside of that by name
pub fn rank(id: &str, category: &str, title: &str) -> (u8, String, String) {
    let n = match category { _ if id == "org.kde.plasma.notifications" => 0, "ApplicationStatus" => 2, "Communications" => 3, "SystemServices" => 4, "Hardware" => 5, _ => 1 };
    (n, title.to_lowercase(), id.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn places() {
        let w = Wishes::from(&serde_json::json!({"shown": ["a"], "hidden": ["b"], "off": ["c", "a"]}));
        let p = |id, s| w.place(id, s);
        assert_eq!([p("a", Status::Passive), p("b", Status::Attention), p("c", Status::Active), p("d", Status::Active), p("d", Status::Passive), p("d", Status::Hidden)], ["bar", "behind", "off", "bar", "behind", "off"]);
        assert_eq!(Wishes { all: true, ..Wishes::default() }.place("x", Status::Passive), "bar");
        assert!(rank("x", "", "z") < rank("y", "Communications", "a") && rank("y", "Communications", "a") < rank("y", "Hardware", "A"));
    }
}
