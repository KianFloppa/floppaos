// SPDX-License-Identifier: GPL-3.0-or-later
// The calendar. Its settings are the ones of the clock in the taskbar; what is not set is as KDE's clock has it
import org.floppaos.clock

Host {
    id: host
    property bool pinned: false
    function yes(k, or) { const v = conf[k]; return v === undefined ? or : v === "true" }
    function number(k, or) { const n = parseInt(conf[k]); return isNaN(n) ? or : n }
    function word(k, or) { return conf[k] ?? or }
    function list(k, or) { const v = conf[k]; return v === undefined ? or : v.split(",").filter(x => x) }
    readonly property Events days: Events { }
    readonly property Clock core: Clock {
        conf: ({
            showDate: host.yes("showDate", true), dateDisplayFormat: host.number("dateDisplayFormat", 0), showSeconds: host.number("showSeconds", 1), showLocalTimezone: host.yes("showLocalTimezone", false), displayTimezoneFormat: host.number("displayTimezoneFormat", 0),
            use24hFormat: host.number("use24hFormat", 1), dateFormat: host.word("dateFormat", "shortDate"), customDateFormat: host.word("customDateFormat", "ddd d"), selectedTimeZones: host.list("selectedTimeZones", ["Local"]), lastSelectedTimezone: host.word("lastSelectedTimezone", "Local"),
            autoFontAndSize: host.yes("autoFontAndSize", true), fontFamily: host.word("fontFamily", ""), fontWeight: host.number("fontWeight", 50), italicText: host.yes("italicText", false), fontSize: host.number("fontSize", 10),
            showWeekNumbers: host.yes("showWeekNumbers", false), firstDayOfWeek: host.number("firstDayOfWeek", -1), enabledCalendarPlugins: host.list("enabledCalendarPlugins", [])
        })
        need: host.open ? 1 : 0
    }
    ClockPanel {
        clock: host.core; events: host.days
        open: host.open
        pinned: host.pinned
        onPin: on => host.pinned = on
        look: Look { u: host.u; accent: host.accent; ink: host.ink; dim: host.dim; hot: host.hot; picture: host.picture }
    }
}
