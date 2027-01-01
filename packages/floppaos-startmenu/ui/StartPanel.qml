// SPDX-License-Identifier: GPL-3.0-or-later
// The start menu: search, pinned apps, all apps, recent files, and the buttons for the session. Only Qt's own parts, so it can be looked at without
// KDE (test-panel.py)
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

FocusScope {
    id: panel
    required property var start         // startmenu.h
    required property Look look
    property bool open: true
    property bool recents: true         // from the settings
    property int columns: 6
    // "" the first page, "all", "recent"
    property string page: ""
    property string group: ""
    readonly property real u: look.u
    readonly property var s: start.state ?? ({})
    readonly property string find: search.text.trim()
    readonly property bool finds: find !== ""
    property var hits: []
    signal used()
    // the applet makes it a menu of the desktop. entries: [{text, icon, act} or {line: true}]
    signal menuWanted(Item item, var entries)
    // what the taskbar can do with an app: { pinned(id), pin(id, on) }, or nothing
    property var taskbar: null
    implicitWidth: u * 35
    // as high as what is in it. Searching and the long lists need room: then it is tall, and stays so until it closes
    property bool tall: false
    readonly property real needs: {
        if (!s.pins) return 34
        const rows = pins.list.length ? Math.ceil(pins.list.length / columns) * 4.6 : 2.4, files = (s.recent ?? []).length
        return 12.1 + rows + (recents ? 2.6 + (files ? Math.ceil(Math.min(6, files) / 2) * 2.6 : 2.4) : 0)
    }
    implicitHeight: Math.round(u * (tall ? 34 : Math.min(34, needs)))

    onOpenChanged: { search.clear(); page = ""; group = ""; tall = false; pins.current = -1; pins.contentY = 0; hits = []; if (open) { start.tell(["open"]); search.forceActiveFocus() } else start.tell(["close"]) }
    Component.onCompleted: search.forceActiveFocus()
    onFindChanged: { if (finds) tall = true; if (finds) start.tell(["find", search.text]); else hits = [] }
    onPageChanged: { if (page !== "") tall = true; all.currentIndex = -1; all.positionViewAtBeginning() }
    Connections {
        target: panel.start
        function onSaid(what) {
            if (what.type !== "found" || String(what.words).trim() !== panel.find) return
            // files come a moment later: what was chosen stays chosen
            const id = results.currentIndex > 0 ? panel.hits[results.currentIndex]?.id : ""
            panel.hits = what.hits
            const n = id ? what.hits.findIndex(h => h.id === id) : 0
            results.currentIndex = Math.max(0, n)
        }
    }

    function run(what, action) { start.launch(what, action ?? ""); used() }
    function pinned(id) { return (s.pins ?? []).some(p => p.id === id) }
    function entries(w) {
        const l = []
        if (w.kind === "file") {
            l.push({ text: "Open", icon: "document-open", act: () => run(w) }, { text: "Show in its folder", icon: "folder-open", act: () => { start.show(w.id); used() } })
            if ((s.recent ?? []).some(r => r.url === w.url)) l.push({ line: true }, { text: "Take off this list", icon: "edit-delete-remove", act: () => start.tell(["forget", w.url]) }, { text: "Clear the whole list", icon: "edit-clear-history", act: () => start.tell(["forget", ""]) })
            return l
        }
        l.push({ text: "Open", icon: w.icon, act: () => run(w) })
        if (w.kind !== "app") return l
        for (const a of w.actions ?? []) l.push({ text: a.name, icon: "", act: () => run(w, a.id) })
        l.push({ line: true })
        const on = pinned(w.id)
        l.push({ text: on ? "Unpin from Start" : "Pin to Start", icon: on ? "window-unpin" : "window-pin", act: () => start.tell(["pin", w.id, !on]) })
        if (taskbar) { const t = taskbar.pinned(w.id); l.push({ text: t ? "Unpin from taskbar" : "Pin to taskbar", icon: t ? "window-unpin" : "window-pin", act: () => taskbar.pin(w.id, !t) }) }
        l.push({ line: true }, { text: "Show its file", icon: "folder-open", act: () => { start.show(w.file); used() } })
        const h = (s.hidden ?? []).some(a => a.id === w.id)
        l.push({ text: h ? "Show in All apps" : "Hide from All apps", icon: h ? "view-visible" : "view-hidden", act: () => start.tell(["hide", w.id, !h]) }, { text: "Uninstall", icon: "edit-delete", act: () => { start.settings("kcm_floppaos_apps"); used() } })
        return l
    }

    // the mouse only chooses when it really moves
    property point mouse: Qt.point(-1, -1)
    function moves(at) { const m = mouse.x >= 0 && Math.abs(at.x - mouse.x) + Math.abs(at.y - mouse.y) > 1; if (m || mouse.x < 0) mouse = at; return m }
    // typing anywhere goes into the search
    Keys.onPressed: e => {
        if (e.text.length === 1 && e.text >= " " && !(e.modifiers & (Qt.ControlModifier | Qt.AltModifier))) { search.forceActiveFocus(); search.insert(search.length, e.text); e.accepted = true }
        else if (e.key === Qt.Key_Escape) { step(Qt.Key_Escape); e.accepted = true }
    }
    // the keys of the search field move what is chosen
    function step(key) {
        if (key === Qt.Key_Escape) { if (finds) search.clear(); else if (page !== "") page = ""; else used(); return }
        const view = finds ? results : page !== "" ? all : null
        if (view) {
            const n = view.count, wide = view === all ? all.across : 1
            if (key === Qt.Key_Return) { const w = (finds ? hits : all.model)[Math.max(0, view.currentIndex)]; if (w) run(w); return }
            const by = key === Qt.Key_Down ? wide : key === Qt.Key_Up ? -wide : key === Qt.Key_Right ? 1 : -1
            if (n) view.currentIndex = view.currentIndex < 0 ? 0 : Math.max(0, Math.min(n - 1, view.currentIndex + by))
            return
        }
        const n = pins.list.length
        if (key === Qt.Key_Return) { if (pins.current >= 0) run(pins.list[pins.current]); return }
        if (!n) return
        const by = key === Qt.Key_Down ? columns : key === Qt.Key_Up ? -columns : key === Qt.Key_Right ? 1 : -1
        pins.current = pins.current < 0 ? 0 : Math.max(0, Math.min(n - 1, pins.current + by))
    }

    component Title: QQC2.Label { color: panel.look.ink; font.pixelSize: panel.u * 0.82; font.weight: Font.DemiBold; textFormat: Text.PlainText }

    Field {
        id: search
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: panel.u }
        implicitHeight: panel.u * 2.2
        look: panel.look
        before: panel.u * 2.2
        placeholderText: "Search apps, settings, files and the web"
        focus: true
        Accessible.name: "Search"
        Keys.onPressed: e => {
            const move = [Qt.Key_Down, Qt.Key_Up, Qt.Key_Escape, Qt.Key_Return].includes(e.key) || e.key === Qt.Key_Enter || !panel.finds && [Qt.Key_Left, Qt.Key_Right].includes(e.key)
            if (!move) return
            panel.step(e.key === Qt.Key_Enter ? Qt.Key_Return : e.key)
            e.accepted = true
        }
        Loader { anchors { left: parent.left; leftMargin: panel.u * 0.75; verticalCenter: parent.verticalCenter } width: Math.round(panel.u * 0.95); height: width; sourceComponent: panel.look.picture; onLoaded: item.source = "search-symbolic" }
        Push { visible: search.text !== ""; anchors { right: parent.right; rightMargin: panel.u * 0.3; verticalCenter: parent.verticalCenter } look: panel.look; text: "Clear"; icon_: "edit-clear"; onClicked: search.clear() }
    }

    Item {
        id: middle
        anchors { left: parent.left; right: parent.right; top: search.bottom; bottom: foot.top; margins: panel.u }

        // ---- the first page
        ColumnLayout {
            anchors.fill: parent
            visible: !panel.finds && panel.page === ""
            spacing: panel.u * 0.5
            RowLayout {
                Layout.fillWidth: true
                Layout.fillHeight: false
                Title { Layout.fillWidth: true; text: "Pinned" }
                Push { look: panel.look; text: "All apps  \u203a"; onClicked: panel.page = "all" }
            }
            Pins {
                id: pins
                Layout.fillWidth: true
                Layout.fillHeight: true
                look: panel.look
                list: panel.s.pins ?? []
                columns: panel.columns
                onOpened: w => panel.run(w)
                onMenuWanted: (i, w) => panel.menuWanted(i, panel.entries(w))
                onOver: at => { if (panel.moves(at)) current = -1 }
                onMoved: (id, to) => panel.start.tell(["move", id, to])
                QQC2.Label { visible: !!panel.s.pins && !pins.list.length; anchors.centerIn: parent; text: "Right-click an app and choose Pin to Start"; color: panel.look.dim; font.pixelSize: panel.u * 0.74 }
            }
            RowLayout {
                visible: panel.recents
                Layout.fillWidth: true
                Layout.fillHeight: false
                Title { Layout.fillWidth: true; text: "Recent files" }
                Push { visible: (panel.s.recent ?? []).length > 6; look: panel.look; text: "Show more  \u203a"; onClicked: panel.page = "recent" }
            }
            GridLayout {
                visible: panel.recents
                Layout.fillWidth: true
                Layout.fillHeight: false
                Layout.preferredHeight: panel.u * ((panel.s.recent ?? []).length ? Math.ceil(Math.min(6, panel.s.recent.length) / 2) * 2.6 : 2.4)
                columns: 2
                columnSpacing: panel.u * 0.3
                rowSpacing: 0
                Repeater {
                    model: (panel.s.recent ?? []).slice(0, 6)
                    App { id: file; required property var modelData; Layout.fillWidth: true; Layout.preferredWidth: 1; Layout.preferredHeight: panel.u * 2.6; Layout.alignment: Qt.AlignTop; look: panel.look; what: modelData; onOpened: panel.run(what); onMenu: panel.menuWanted(file, panel.entries(what)) }
                }
                Item { visible: (panel.s.recent ?? []).length === 1; Layout.fillWidth: true; Layout.preferredWidth: 1 }
                QQC2.Label { visible: !(panel.s.recent ?? []).length; Layout.columnSpan: 2; Layout.fillWidth: true; Layout.fillHeight: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; text: "Files you open show up here"; color: panel.look.dim; font.pixelSize: panel.u * 0.74 }
                Item { Layout.columnSpan: 2; Layout.fillHeight: true }
            }
        }

        // ---- all apps, all recent files
        ColumnLayout {
            anchors.fill: parent
            visible: !panel.finds && panel.page !== ""
            spacing: panel.u * 0.6
            RowLayout {
                Layout.fillWidth: true
                Layout.fillHeight: false
                Title { Layout.fillWidth: true; text: panel.page === "recent" ? "Recent files" : "All apps" }
                Push { visible: panel.page === "recent"; look: panel.look; text: "Clear the list"; onClicked: { panel.start.tell(["forget", ""]); panel.page = "" } }
                Push { look: panel.look; text: "\u2039  Back"; onClicked: panel.page = "" }
            }
            Flow {
                visible: panel.page === "all"
                Layout.fillWidth: true
                spacing: panel.u * 0.35
                Repeater {
                    model: panel.page === "all" ? ["", ...["Games", "Internet", "Sound and video", "Pictures", "Office", "Developing", "Tools", "Settings", "System", "Other"].filter(g => (panel.s.apps ?? []).some(a => a.group === g))] : []
                    Push { required property string modelData; look: panel.look; text: modelData || "All"; main: panel.group === modelData; onClicked: panel.group = modelData }
                }
            }
            GridView {
                id: all
                readonly property int across: 2
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                cellWidth: Math.floor(width / across); cellHeight: Math.round(panel.u * 2.7)
                currentIndex: -1
                onModelChanged: currentIndex = -1
                model: panel.page === "recent" ? panel.s.recent ?? [] : panel.page === "all" ? (panel.s.apps ?? []).filter(a => !panel.group || a.group === panel.group) : []
                QQC2.ScrollBar.vertical: QQC2.ScrollBar { }
                delegate: App { id: row; required property int index; required property var modelData; width: all.cellWidth - 4; height: all.cellHeight; look: panel.look; what: modelData; current: all.currentIndex === index; onOpened: panel.run(what); onMenu: panel.menuWanted(row, panel.entries(what)); onOver: at => { if (panel.moves(at)) all.currentIndex = -1 } }
            }
        }

        // ---- the search
        ListView {
            id: results
            anchors.fill: parent
            visible: panel.finds
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            model: panel.hits
            highlightMoveDuration: 0
            QQC2.ScrollBar.vertical: QQC2.ScrollBar { }
            delegate: Column {
                id: hit
                required property int index
                required property var modelData
                readonly property string head: ({ app: "Apps", page: "Settings", file: "Files", sum: "Calculator", run: "Command", web: "Web" })[modelData.kind] ?? ""
                readonly property bool first: index === 0 || panel.hits[index - 1]?.kind !== modelData.kind
                width: results.width - panel.u * 0.6
                Title { visible: hit.first; topPadding: hit.index ? panel.u * 0.5 : 0; bottomPadding: panel.u * 0.2; text: hit.head; color: panel.look.dim; font.pixelSize: panel.u * 0.7 }
                App { id: line; width: parent.width; height: Math.round(panel.u * (hit.index ? 2.4 : 3)); look: panel.look; what: hit.modelData; current: results.currentIndex === hit.index; onOpened: panel.run(what); onMenu: panel.menuWanted(line, panel.entries(what)); onOver: at => { if (panel.moves(at)) results.currentIndex = hit.index } }
            }
        }
    }

    // ---- who is here, and the session
    Rectangle { anchors { left: parent.left; right: parent.right; bottom: foot.top } height: 1; color: Qt.alpha(panel.look.ink, 0.1) }
    RowLayout {
        id: foot
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: panel.u; rightMargin: panel.u }
        height: panel.u * 2.8
        spacing: panel.u * 0.4
        component Do: Push { look: panel.look; implicitHeight: panel.u * 1.9 }
        QQC2.AbstractButton {
            id: who
            Layout.maximumWidth: panel.u * 12
            focusPolicy: Qt.TabFocus
            text: panel.s.user?.name ?? ""
            Accessible.name: text + ", account settings"
            onClicked: { panel.start.settings("kcm_users"); panel.used() }
            padding: panel.u * 0.3; rightPadding: panel.u * 0.6
            background: Rectangle { radius: panel.u * 0.4; color: Qt.alpha(panel.look.ink, who.down ? 0.16 : who.hovered ? 0.1 : 0); border.width: who.visualFocus ? 2 : 0; border.color: panel.look.accent }
            contentItem: RowLayout {
                spacing: panel.u * 0.5
                Loader { Layout.preferredWidth: Math.round(panel.u * 1.4); Layout.preferredHeight: Layout.preferredWidth; sourceComponent: panel.look.picture; onLoaded: item.source = Qt.binding(() => panel.s.user?.face || "user-identity") }
                QQC2.Label { Layout.fillWidth: true; text: who.text; textFormat: Text.PlainText; elide: Text.ElideRight; color: panel.look.ink; font.pixelSize: panel.u * 0.78 }
            }
        }
        Do { text: "Your files"; icon_: "user-home-symbolic"; onClicked: { panel.start.home(); panel.used() } }
        Do { text: "System Settings"; icon_: "configure"; onClicked: { panel.start.settings(""); panel.used() } }
        Item { Layout.fillWidth: true }
        Do { text: "Lock"; icon_: "system-lock-screen-symbolic"; onClicked: { panel.used(); panel.start.tell(["do", "lock"]) } }
        Do { text: "Sleep"; icon_: "system-suspend-symbolic"; onClicked: { panel.used(); panel.start.tell(["do", "sleep"]) } }
        Do {
            id: again
            readonly property var into: panel.s.into ?? []
            function go(what) { panel.used(); panel.start.tell(["do", what]) }
            text: panel.s.due ? "Restart: an update is waiting for it" : "Restart"
            icon_: "system-reboot-symbolic"
            // with Windows or a boot menu on this PC it asks where to. Those two count for one start
            onClicked: {
                if (!into.length) return go("restart")
                const l = [{ text: "Restart", icon: "system-reboot", act: () => go("restart") }, { line: true }]
                if (into.includes("windows")) l.push({ text: "Restart into Windows", icon: "computer", act: () => go("windows") })
                if (into.includes("menu")) l.push({ text: "Restart to the boot menu", icon: "view-list-text", act: () => go("menu") })
                panel.menuWanted(again, l)
            }
            Rectangle { visible: !!panel.s.due; anchors { right: parent.right; top: parent.top; margins: panel.u * 0.25 } width: panel.u * 0.42; height: width; radius: width / 2; color: panel.look.accent }
        }
        Do { text: "Shut down"; icon_: "system-shutdown-symbolic"; onClicked: { panel.used(); panel.start.tell(["do", "off"]) } }
    }
}
