// SPDX-License-Identifier: GPL-3.0-or-later
// The bell in the taskbar, the list over it, and the popups on the screen. The core is a service of its own (../core), what is seen is ../ui
import QtQuick
import QtQuick.Layouts
import org.floppaos.notifications
import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid
import org.kde.taskmanager as TaskManager

PlasmoidItem {
    id: root

    readonly property var core: Notifications
    readonly property var s: core.state ?? ({})
    readonly property var dnd: s.dnd ?? ({})
    readonly property bool leads: core.first === root       // with several taskbars only one shows popups
    readonly property bool wanted: (s.jobs ?? 0) > 0 || (s.unread ?? 0) > 0 || (s.waits ?? 0) > 0 || !!dnd.on

    Plasmoid.icon: (s.valid === false || dnd.on ? "notifications-disabled" : (s.unread ?? 0) > 0 ? "notification-active" : "notification-inactive") + "-symbolic"
    // in the tray: next to the clock when there is something, else behind the arrow
    Plasmoid.status: wanted ? PlasmaCore.Types.ActiveStatus : PlasmaCore.Types.PassiveStatus
    toolTipMainText: "Notifications"
    toolTipSubText: {
        const l = []
        if (s.jobs > 0) l.push((s.job || (s.jobs === 1 ? "1 job" : `${s.jobs} jobs`)) + (s.percent > 0 ? ` (${s.percent} %)` : ""))
        if (!core.ready) return [...l, "Waiting for the notification service"].join("\n")
        if (s.unread > 0) l.push(s.unread === 1 ? "1 unread" : `${s.unread} unread`)
        if (s.waits > 0) l.push(`${s.waits} still active`)
        if (dnd.on) {
            const d = new Date(dnd.until ?? 0), left = d - Date.now()
            l.push(left > 0 && left < 100 * 86400000 ? `Do not disturb until ${Qt.formatDateTime(d, left < 86400000 ? "HH:mm" : "ddd HH:mm")}` : "Do not disturb is on")
        } else if (!l.length) l.push("Nothing new")
        l.push(`Middle click: Do not disturb ${dnd.on ? "off" : "on"}`)
        return l.join("\n")
    }
    toolTipTextFormat: Text.PlainText
    switchWidth: Kirigami.Units.gridUnit * 12
    switchHeight: Kirigami.Units.gridUnit * 10
    hideOnWindowDeactivate: true

    // Plasma's own "Configure" entry, and the gear above the list in the tray: the page in System Settings
    PlasmaCore.Action { id: configure; text: "Notification settings"; icon.name: "configure"; onTriggered: { root.core.settings(root, {}); root.expanded = false } }
    Component.onCompleted: { Plasmoid.setInternalAction("configure", configure); core.adopt(root) }
    Plasmoid.contextualActions: [
        PlasmaCore.Action { text: root.dnd.on ? "Turn Do not disturb off" : "Turn Do not disturb on"; icon.name: "notifications-disabled"; onTriggered: root.core.tell(["dnd-toggle"]) },
        PlasmaCore.Action { text: "Clear all notifications"; icon.name: "edit-clear-history"; visible: !!root.s.clear; onTriggered: root.core.tell(["clear"]) }
    ]
    Connections {
        target: root.core
        function onShow() { if (root.leads) root.expanded = true }
    }

    readonly property Look colors: Look {
        u: Kirigami.Units.gridUnit * 1.05
        accent: Kirigami.Theme.highlightColor
        ink: Kirigami.Theme.textColor
        dim: Kirigami.Theme.disabledTextColor
        hot: Kirigami.Theme.negativeTextColor
        picture: Component { Kirigami.Icon { fallback: "application-x-executable" } }
        preview: Component { FilePreview { } }
    }

    // the windows of all apps: is one in fullscreen, and which belongs to a message. Only one taskbar needs them
    Loader {
        id: windows
        active: root.leads
        sourceComponent: Component { TaskManager.TasksModel { groupMode: TaskManager.TasksModel.GroupDisabled; filterHidden: true } }
    }
    Binding { when: root.leads; target: root; property: "tracked"; value: root.s.track?.fullscreen ? windows.item : null }
    property var tracked: null
    onTrackedChanged: core.track(tracked)
    function windowOf(entry) { return core.hasWindow(windows.item, entry) }

    // ---- on the screen
    readonly property rect screen: {
        const c = Plasmoid.containment
        return c ? Qt.rect(c.screenGeometry.x + c.availableScreenRect.x, c.screenGeometry.y + c.availableScreenRect.y, c.availableScreenRect.width, c.availableScreenRect.height) : Qt.rect(0, 0, 0, 0)
    }
    // 0: next to the bell; else as chosen in System Settings, Notifications
    readonly property int place: s.place ?? 0
    readonly property bool above: place ? place < 4 : Plasmoid.location === PlasmaCore.Types.TopEdge
    readonly property int side: place ? (place - 1) % 3 : Plasmoid.location === PlasmaCore.Types.LeftEdge ? 0 : Plasmoid.location === PlasmaCore.Types.RightEdge ? 2 : half
    // which half of the taskbar the bell is in: looked up a moment after it moved, the taskbar needs a while to put everything in its place.
    // Behind the arrow of the tray it is in no taskbar: then as before
    property int half: 2
    readonly property var bellWindow: compactRepresentationItem?.Window.window ?? null
    onBellWindowChanged: settled.restart()
    Plasmoid.onStatusChanged: settled.restart()
    Timer {
        id: settled
        interval: 1500
        onTriggered: {
            const i = root.compactRepresentationItem, w = root.bellWindow
            if (w && i.visible && String(w).startsWith("PanelView")) root.half = i.mapToItem(null, i.width / 2, 0).x > w.width / 2 ? 2 : 0
        }
    }
    PlasmaCore.Dialog {
        id: dialog
        objectName: "floppaos-popups"
        readonly property int edge: Math.round(Kirigami.Units.gridUnit * 0.7)
        // some other window of the taskbar in this corner: past it
        readonly property int past: {
            const o = root.core.other
            if (o.width <= 0 || o.height > root.screen.height * 0.8 || x >= o.x + o.width || o.x >= x + width) return 0
            return root.above ? Math.max(0, o.y + o.height - root.screen.y) : Math.max(0, root.screen.y + root.screen.height - o.y)
        }
        type: popups.over ? PlasmaCore.Dialog.CriticalNotification : PlasmaCore.Dialog.Notification
        flags: Qt.FramelessWindowHint | (popups.typing ? 0 : Qt.WindowDoesNotAcceptFocus)
        location: PlasmaCore.Types.Floating
        backgroundHints: PlasmaCore.Dialog.NoBackground
        hideOnWindowDeactivate: false
        outputOnly: false
        visible: root.leads && popups.some && root.screen.width > 0
        x: root.side === 0 ? root.screen.x + edge : root.side === 1 ? Math.round(root.screen.x + (root.screen.width - width) / 2) : root.screen.x + root.screen.width - width - edge
        y: root.above ? root.screen.y + edge + past : root.screen.y + root.screen.height - height - edge - past
        mainItem: Popups {
            id: popups
            width: Math.max(look.u, Math.min(implicitWidth, root.screen.width - dialog.edge * 2))
            height: Math.max(look.u, implicitHeight)
            core: root.core; menus: Menus; look: root.colors
            upper: root.above
            room: root.screen.height * 0.8
            windowOf: root.windowOf
            onShowWindow: n => root.core.showWindow(windows.item, n.entry ?? "")
            onWantsKeys: dialog.requestActivate()
        }
    }

    compactRepresentation: MouseArea {
        id: icon
        property bool was: false
        Layout.minimumWidth: Plasmoid.formFactor === PlasmaCore.Types.Horizontal ? height : 0
        Layout.minimumHeight: Plasmoid.formFactor === PlasmaCore.Types.Vertical ? width : 0
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton
        onPressed: m => { if (m.button === Qt.LeftButton) was = root.expanded; else root.core.tell(["dnd-toggle"]) }
        onClicked: m => { if (m.button === Qt.LeftButton) root.expanded = !was }
        Sign { anchors.fill: parent; look: root.colors; s: root.s; lit: icon.containsMouse }
    }

    fullRepresentation: Item {
        Layout.preferredWidth: panel.implicitWidth
        Layout.minimumWidth: Kirigami.Units.gridUnit * 15
        Layout.preferredHeight: panel.implicitHeight
        Layout.minimumHeight: Kirigami.Units.gridUnit * 15
        NotificationPanel {
            id: panel
            anchors.fill: parent
            focus: true
            core: root.core; menus: Menus; look: root.colors
            open: root.expanded
            gear: !(Plasmoid.containmentDisplayHints & PlasmaCore.Types.ContainmentDrawsPlasmoidHeading)
            onUsed: root.expanded = false
        }
    }
}
