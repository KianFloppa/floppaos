// SPDX-License-Identifier: GPL-3.0-or-later
// The list of all messages, by app, and Do not disturb. Only Qt's own parts, so it can be looked at without KDE (test-panel.py)
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

FocusScope {
    id: panel
    required property var core          // notifications.h
    required property var menus         // files.h
    required property Look look
    property bool open: true
    property var windowOf: e => false
    readonly property real u: look.u
    readonly property var s: core.state ?? ({})
    readonly property var dnd: s.dnd ?? ({})
    property bool gear: true            // the tray has one of its own above the list
    property bool asks: false           // for how long
    property double now: Date.now()
    property var wide: ({})             // group: how many are shown
    signal showWindow(var note)
    signal used()                       // something else is in front now
    implicitWidth: u * 22
    implicitHeight: u * 30

    Rows { id: here }
    property bool was: false
    onOpenChanged: {
        now = Date.now(); asks = false; wide = ({})
        if (open || was) core.tell([open ? "open" : "close"])   // "close" means that everything was seen
        was = open
        if (open) list.positionViewAtBeginning()
    }
    Component.onCompleted: { if (open && !was) { was = true; core.tell(["open"]) } take() }
    function take() {
        here.take((core.groups ?? []).map(g => ({ key: g.k, app: g.app, icon: g.icon, origin: g.origin, entry: g.entry, rc: g.rc, gear: g.gear, closes: g.closes, notes: g.notes.map(n => n.k) })))
        const all = {}
        for (const g of core.groups ?? []) for (const n of g.notes) all[n.k] = n
        notes = all
    }
    property var notes: ({})
    signal changed(var note)
    Connections {
        target: panel.core
        function onGroupsChanged() { panel.take() }
        function onNoteChanged(n) { panel.notes[n.k] = n; panel.changed(n) }
        // the service was started again while the list is open
        function onStateChanged() { if (panel.core.ready && panel.lost && panel.open) panel.core.tell(["open"]); panel.lost = !panel.core.ready }
    }
    property bool lost: false
    Timer { interval: 30000; repeat: true; running: panel.open; onTriggered: panel.now = Date.now() }

    function times() {
        const d = new Date(), at = (days, hour) => { const x = new Date(d); x.setDate(x.getDate() + days); x.setHours(hour, 0, 0, 0); return x.getTime() }
        const l = [["1 hour", d.getTime() + 3600000], ["4 hours", d.getTime() + 4 * 3600000]]
        if (d.getHours() < 20) l.push(["Until this evening", at(0, 20)])
        if (d.getHours() > 6) l.push(["Until tomorrow morning", at(1, 6)])
        if (d.getDay() >= 5) l.push(["Until Monday", at(8 - d.getDay(), 6)])
        l.push(["Until I turn it off", d.getTime() + 365 * 86400000])
        return l
    }
    function why() {
        if (!dnd.on) return ""
        const l = [], left = (dnd.until ?? 0) - now, d = new Date(dnd.until ?? 0)
        if (left > 0 && left < 100 * 86400000) l.push("Ends " + (d.toDateString() === new Date(now).toDateString() ? "at " : Qt.locale().dayName(d.getDay()) + " at ") + Qt.formatTime(d, Qt.locale().timeFormat(Locale.ShortFormat).replace(/.ss?/i, "")))
        else if (left > 0) l.push("Until you turn it off")
        for (const [name, reason] of dnd.apps ?? []) l.push(`While ${name} is active` + (reason ? ` (${reason})` : ""))
        if (dnd.mirrored) l.push("Your screens show the same")
        if (dnd.fullscreen) l.push("An app is in fullscreen")
        return l.join("\n")
    }

    // with the keys through all messages
    function cards() { const l = []; for (let i = 0; i < list.count; i++) { const g = list.itemAtIndex(i); if (g) for (const c of g.cards()) l.push(c) } return l }
    function step(by) {
        const l = cards(), at = l.findIndex(c => c.activeFocus), to = l[by === "first" ? 0 : by === "last" ? l.length - 1 : Math.max(0, Math.min(l.length - 1, at + by))]
        if (!to) return
        to.take()
        const y = to.mapToItem(list.contentItem, 0, 0).y
        if (y < list.contentY) list.contentY = Math.max(list.originY, y - u); else if (y + to.height > list.contentY + list.height) list.contentY = y + to.height - list.height + u * 0.5
    }
    function side(more) { for (let i = 0; i < list.count; i++) { const g = list.itemAtIndex(i); if (g && g.cards().some(c => c.activeFocus)) { g.show(more); return } } }
    Keys.onDownPressed: step(1)
    Keys.onUpPressed: step(-1)
    Keys.onRightPressed: side(true)
    Keys.onLeftPressed: side(false)
    Keys.onPressed: e => { if (e.key === Qt.Key_Home) step("first"); else if (e.key === Qt.Key_End) step("last"); else return; e.accepted = true }

    component Words: QQC2.Label { textFormat: Text.PlainText; color: panel.look.dim; font.pixelSize: panel.u * 0.72 }

    ColumnLayout {
        id: top
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: panel.u * 0.8 }
        spacing: panel.u * 0.35
        RowLayout {
            Layout.fillWidth: true
            spacing: panel.u * 0.35
            QQC2.AbstractButton {
                id: quiet
                Layout.fillWidth: true
                implicitHeight: panel.u * 2
                enabled: panel.core.ready
                opacity: enabled ? 1 : 0.4
                text: "Do not disturb"
                Accessible.role: Accessible.CheckBox
                Accessible.checked: !!panel.dnd.on
                onClicked: if (panel.dnd.on) { panel.asks = false; panel.core.tell(["dnd", 0]) } else panel.asks = !panel.asks
                background: Rectangle { radius: panel.u * 0.4; color: Qt.alpha(panel.look.ink, quiet.down ? 0.2 : quiet.hovered ? 0.13 : 0.06); border.width: quiet.visualFocus ? 2 : 0; border.color: panel.look.accent }
                contentItem: Item {
                    Loader { id: moon; anchors { left: parent.left; leftMargin: panel.u * 0.5; verticalCenter: parent.verticalCenter } width: Math.round(panel.u * 0.95); height: width; sourceComponent: panel.look.picture; onLoaded: item.source = "notifications-disabled-symbolic" }
                    Words { anchors { left: moon.right; leftMargin: panel.u * 0.45; right: turn.left; verticalCenter: parent.verticalCenter } text: quiet.text; color: panel.look.ink; elide: Text.ElideRight; font.pixelSize: panel.u * 0.76 }
                    Rectangle {
                        id: turn
                        anchors { right: parent.right; rightMargin: panel.u * 0.4; verticalCenter: parent.verticalCenter }
                        width: panel.u * 1.55; height: panel.u * 0.87; radius: height / 2
                        color: panel.dnd.on ? panel.look.accent : Qt.alpha(panel.look.ink, 0.18)
                        Rectangle { y: panel.u * 0.11; x: panel.dnd.on ? parent.width - width - y : y; width: panel.u * 0.65; height: width; radius: width / 2; color: "white"; Behavior on x { NumberAnimation { duration: 110 } } }
                    }
                }
            }
            Push { look: panel.look; implicitHeight: panel.u * 2; text: "Clear all"; enabled: !!panel.s.clear; onClicked: panel.core.tell(["clear"]) }
            Push { visible: panel.gear; look: panel.look; implicitHeight: panel.u * 2; icon_: "configure-symbolic"; text: "Notification settings"; onClicked: { panel.core.settings(panel, {}); panel.used() } }
        }
        Words { Layout.fillWidth: true; Layout.leftMargin: panel.u * 0.2; visible: text !== ""; text: panel.why(); wrapMode: Text.Wrap }
        GridLayout {
            visible: panel.asks && !panel.dnd.on
            Layout.fillWidth: true
            columns: panel.width < panel.u * 17 ? 1 : 2
            columnSpacing: panel.u * 0.35; rowSpacing: columnSpacing
            Repeater {
                id: spans
                model: panel.asks ? panel.times() : []
                Push { required property var modelData; required property int index; look: panel.look; text: modelData[0]; Layout.fillWidth: true; Layout.preferredWidth: 1; Layout.columnSpan: index % 2 === 0 && index === spans.count - 1 ? parent.columns : 1; onClicked: { panel.core.tell(["dnd", modelData[1]]); panel.asks = false } }
            }
        }
    }

    ColumnLayout {
        visible: list.count === 0
        anchors.centerIn: list
        spacing: panel.u * 0.6
        Loader { Layout.alignment: Qt.AlignHCenter; Layout.preferredWidth: Math.round(panel.u * 2.4); Layout.preferredHeight: Layout.preferredWidth; opacity: 0.35; sourceComponent: panel.look.picture; onLoaded: item.source = "notification-inactive-symbolic" }
        Words { Layout.alignment: Qt.AlignHCenter; text: panel.core.ready ? "No notifications" : "Waiting for the notification service"; font.pixelSize: panel.u * 0.8 }
    }

    ListView {
        id: list
        anchors { left: parent.left; right: parent.right; top: top.bottom; bottom: parent.bottom; leftMargin: panel.u * 0.8; rightMargin: panel.u * 0.15; topMargin: panel.u * 0.5; bottomMargin: panel.u * 0.4 }
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        spacing: panel.u * 0.7
        model: here.list
        keyNavigationEnabled: false         // step() does it, message by message
        cacheBuffer: panel.u * 20
        QQC2.ScrollBar.vertical: QQC2.ScrollBar { width: Math.round(panel.u * 0.5); policy: list.contentHeight > list.height + 1 ? QQC2.ScrollBar.AsNeeded : QQC2.ScrollBar.AlwaysOff }
        delegate: ColumnLayout {
            id: group
            required property string key
            readonly property var g: here.by[key] ?? ({})
            readonly property var keys: g.notes ?? []
            readonly property int most: panel.wide[key] ?? 2
            // jobs that go on are always there
            readonly property var seen: keys.filter((k, i) => i < most || ["runs", "paused"].includes(panel.notes[k]?.job?.state))
            width: list.width - panel.u * 0.65
            spacing: panel.u * 0.3
            function cards() { const l = []; for (let i = 0; i < rows.count; i++) if (rows.itemAt(i)) l.push(rows.itemAt(i)); return l }
            function show(more) { panel.wide = Object.assign({}, panel.wide, { [key]: more ? Math.min(keys.length, most + 20) : 2 }) }
            RowLayout {
                Layout.fillWidth: true
                spacing: panel.u * 0.4
                Loader { readonly property string what: group.g.icon ?? ""; active: what !== ""; visible: active; Layout.preferredWidth: Math.round(panel.u * 0.95); Layout.preferredHeight: Layout.preferredWidth; sourceComponent: panel.look.picture; onLoaded: item.source = Qt.binding(() => what) }
                Words { Layout.fillWidth: true; text: (group.g.app || "Other") + (group.g.origin ? ` on ${group.g.origin}` : ""); elide: Text.ElideRight; font.weight: Font.DemiBold }
                Push { visible: !!group.g.gear; look: panel.look; implicitHeight: panel.u * 1.35; icon_: "configure-symbolic"; text: "Settings for this app"; Accessible.name: `Settings for ${group.g.app}`; onClicked: { panel.core.settings(panel, { entry: group.g.entry ?? "", rc: group.g.rc ?? "" }); panel.used() } }
                Push { visible: !!group.g.closes; look: panel.look; implicitHeight: panel.u * 1.35; icon_: "window-close-symbolic"; text: "Close all of this app"; Accessible.name: `Close all of ${group.g.app}`; onClicked: panel.core.tell(["dismiss-group", group.key]) }
            }
            // the same ones stay when something new comes: somebody may be typing an answer
            Rows { id: mine }
            onSeenChanged: mine.take(seen.map(k => ({ key: k })))
            Repeater {
                id: rows
                model: mine.list
                Card {
                    id: card
                    required property string key
                    Layout.fillWidth: true
                    listed: true
                    core: panel.core; menus: panel.menus; look: panel.look
                    now: panel.now
                    one: panel.notes[key] ?? ({})
                    Connections { target: panel; function onChanged(n) { if (n.k === card.key) card.one = n } }
                }
            }
            Push {
                visible: group.keys.length > group.seen.length || group.most > 2 && group.keys.length > 2
                look: panel.look
                implicitHeight: panel.u * 1.4
                text: group.keys.length > group.seen.length ? `Show ${Math.min(20, group.keys.length - group.seen.length)} more` : "Show fewer"
                onClicked: group.show(group.keys.length > group.seen.length)
            }
        }
    }
}
