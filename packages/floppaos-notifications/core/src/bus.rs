// SPDX-License-Identifier: GPL-3.0-or-later
//! What apps can ask for, for those that look before they ask (Qt, Python).

pub const NOTES: &str = "org.freedesktop.Notifications";
pub const NOTES_PATH: &str = "/org/freedesktop/Notifications";
pub const MANAGER: &str = "org.kde.NotificationManager";
pub const JOBS: &str = "org.kde.JobViewServer";
pub const JOBS_PATH: &str = "/JobViewServer";
pub const KUI: &str = "org.kde.kuiserver";
pub const PORTAL_NAME: &str = "org.freedesktop.impl.portal.desktop.plasmanotify";
pub const PORTAL: &str = "org.freedesktop.impl.portal.Notification";
pub const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
pub const VIEWS: [&str; 2] = ["org.kde.JobViewV2", "org.kde.JobViewV3"];
pub const NAMES: [&str; 4] = [NOTES, JOBS, KUI, PORTAL_NAME];
/// As KDE's, word for word: apps look at this list to decide what they send
pub const CAN: [&str; 13] = ["body", "body-hyperlinks", "body-markup", "body-images", "icon-static", "actions", "persistence", "inline-reply", "sound", "x-kde-urls", "x-kde-origin-name", "x-kde-display-appname", "inhibitions"];

const HEAD: &str = r#"<!DOCTYPE node PUBLIC "-//freedesktop//DTD D-BUS Object Introspection 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd">
<node><interface name="org.freedesktop.DBus.Introspectable"><method name="Introspect"><arg type="s" direction="out"/></method></interface>
<interface name="org.freedesktop.DBus.Peer"><method name="Ping"/></interface>
<interface name="org.freedesktop.DBus.Properties"><method name="Get"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="v" direction="out"/></method><method name="GetAll"><arg type="s" direction="in"/><arg type="a{sv}" direction="out"/></method><signal name="PropertiesChanged"><arg type="s"/><arg type="a{sv}"/><arg type="as"/></signal></interface>
"#;

/// "Name in -> out"; "!Name args" is a signal
fn interface(name: &str, parts: &[&str], more: &str) -> String {
    let mut o = format!("<interface name=\"{name}\">{more}");
    let types = |t: &str, dir: &str| t.split_whitespace().map(|t| format!("<arg type=\"{t}\"{dir}/>")).collect::<String>();
    for p in parts {
        let (n, rest) = p.split_once(' ').unwrap_or((p, ""));
        if let Some(n) = n.strip_prefix('!') {
            o += &format!("<signal name=\"{n}\">{}</signal>", types(rest, ""));
        } else {
            let (i, r) = rest.split_once("->").unwrap_or((rest, ""));
            o += &format!("<method name=\"{n}\">{}{}</method>", types(i, " direction=\"in\""), types(r, " direction=\"out\""));
        }
    }
    o + "</interface>\n"
}

pub fn describe(path: &str) -> String {
    let inside = match path {
        NOTES_PATH => {
            interface(NOTES, &["Notify s u s s s as a{sv} i -> u", "CloseNotification u", "GetCapabilities -> as", "GetServerInformation -> s s s s", "Inhibit s s a{sv} -> u", "UnInhibit u", "!NotificationClosed u u", "!ActionInvoked u s", "!NotificationReplied u s", "!ActivationToken u s"], "<property name=\"Inhibited\" type=\"b\" access=\"read\"/>")
                + &interface(MANAGER, &["RegisterWatcher", "UnRegisterWatcher", "InvokeAction u s"], "")
        }
        JOBS_PATH => interface(JOBS, &["requestView s s i -> o"], "") + &interface("org.kde.JobViewServerV2", &["requestView s i a{sv} -> o"], "") + &interface(KUI, &["registerService s s", "emitJobUrlsChanged", "requiresJobTracker -> b", "registeredJobContacts -> as", "!jobUrlsChanged as", "!requiresJobTrackerChanged b"], ""),
        PORTAL_PATH => interface(PORTAL, &["AddNotification s s a{sv}", "RemoveNotification s s", "!ActionInvoked s s s av"], "<property name=\"version\" type=\"u\" access=\"read\"/>"),
        p if crate::job::number(p).is_some() => {
            let asks = ["!suspendRequested", "!resumeRequested", "!cancelRequested"];
            interface(VIEWS[0], &[&["terminate s", "setSuspended b", "setTotalAmount t s", "setProcessedAmount t s", "setPercent u", "setSpeed t", "setInfoMessage s", "setDescriptionField u s s -> b", "clearDescriptionField u", "setDestUrl v", "setError u"][..], &asks].concat(), "")
                + &interface(VIEWS[1], &[&["terminate u s a{sv}", "update a{sv}", "!updateRequested"][..], &asks].concat(), "")
        }
        "/" => "<node name=\"JobViewServer\"/><node name=\"org\"/>".into(),
        _ => String::new(),
    };
    format!("{HEAD}{inside}</node>")
}
