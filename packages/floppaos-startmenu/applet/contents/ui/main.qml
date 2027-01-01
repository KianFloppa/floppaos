// SPDX-License-Identifier: GPL-3.0-or-later
// The start button and what opens over it. What is seen is ../../../ui, the apps come from a small program of its own (../../../core)
import QtQuick
import QtQuick.Layouts
import org.floppaos.startmenu
import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasma5support as Plasma5Support
import org.kde.plasma.plasmoid
import "menu.js" as Menus

PlasmoidItem {
    id: root
    readonly property var c: Plasmoid.configuration

    Plasmoid.icon: c.icon || "floppaos"
    toolTipMainText: "Start"
    toolTipSubText: ""
    switchWidth: Kirigami.Units.gridUnit * 16
    switchHeight: Kirigami.Units.gridUnit * 16
    hideOnWindowDeactivate: true
    // the Windows key closes it again
    Component.onCompleted: { if ("activationTogglesExpanded" in Plasmoid) Plasmoid.activationTogglesExpanded = true; core.tell(["set", { id: Plasmoid.id, pins: Array.from(c.favoriteApps) }]) }

    Start { id: core }
    Plasma5Support.DataSource { id: executable; engine: "executable"; connectedSources: []; onNewData: s => disconnectSource(s) }
    Plasmoid.contextualActions: [
        PlasmaCore.Action { text: "Task Manager"; icon.name: "floppa-task-manager"; onTriggered: executable.connectSource("floppa-task-manager #" + Date.now()) },
        PlasmaCore.Action { text: "Restart taskbar"; icon.name: "view-refresh"; onTriggered: executable.connectSource("systemctl --user --no-block start floppaos-taskbar.service #" + Date.now()) }
    ]
    function words() { const a = Plasmoid.internalAction("configure"); if (a) a.text = "Start menu settings" }
    Connections { target: Plasmoid; function onContextualActionsAboutToShow() { root.words() } }

    // the list of apps on the same taskbar, to pin something there
    function apps() {
        let at = root.parent
        while (at && !(at instanceof GridLayout)) at = at.parent
        return at ? Array.from(at.children).map(c => c.applet).find(a => a && a.supportsLaunchers) ?? null : null
    }

    compactRepresentation: MouseArea {
        id: button
        property bool was: false
        readonly property bool upright: Plasmoid.formFactor === PlasmaCore.Types.Vertical
        Layout.minimumWidth: upright ? 0 : height
        Layout.minimumHeight: upright ? width : 0
        hoverEnabled: true
        Accessible.role: Accessible.Button
        Accessible.name: "Start"
        onPressed: was = root.expanded
        onClicked: root.expanded = !was
        Rectangle { anchors { fill: parent; margins: 4 } radius: Kirigami.Units.cornerRadius; color: Qt.alpha(Kirigami.Theme.textColor, button.pressed ? 0.06 : root.expanded ? 0.14 : button.containsMouse ? 0.1 : 0) }
        Kirigami.Icon { anchors.centerIn: parent; width: Math.round(Math.min(parent.width, parent.height) * 0.62); height: width; source: Plasmoid.icon; fallback: "start-here-kde"; roundToIconSize: false; scale: button.pressed ? 0.9 : 1 }
        // something is dragged over it: the menu opens
        DropArea { anchors.fill: parent; onEntered: open.restart(); onExited: open.stop(); Timer { id: open; interval: 500; onTriggered: root.expanded = true } }
    }

    fullRepresentation: Item {
        id: full
        property QtObject menu: null
        // Plasma opens it in the smallest size that is allowed. On a small screen it leaves the taskbar and a little more free
        Layout.minimumWidth: Math.min(panel.implicitWidth, Screen.width * 0.95)
        Layout.minimumHeight: Math.min(panel.implicitHeight, Screen.height - Kirigami.Units.gridUnit * 6)
        Layout.preferredWidth: Layout.minimumWidth
        Layout.preferredHeight: Layout.minimumHeight
        // without this it would stay as high as it once was
        Layout.maximumHeight: Layout.minimumHeight
        StartPanel {
            id: panel
            anchors.fill: parent
            focus: true
            start: core
            open: root.expanded
            columns: root.c.numberColumns
            recents: root.c.showRecentDocuments
            taskbar: ({ pinned: id => root.apps()?.hasLauncher("applications:" + id) ?? false, pin: (id, on) => { const a = root.apps(); if (a) { if (on) a.addLauncher("applications:" + id); else a.removeLauncher("applications:" + id) } } })
            onUsed: root.expanded = false
            onMenuWanted: (item, entries) => {
                full.menu?.destroy()
                full.menu = Menus.build(full, item, entries, "top")
                full.menu.openRelative()
            }
            Connections { target: core; function onIconsNew() { looks.fresh = false; looks.fresh = true } }
            look: Look {
                id: looks
                u: Kirigami.Units.gridUnit * 1.05
                accent: Kirigami.Theme.highlightColor
                ink: Kirigami.Theme.textColor
                dim: Kirigami.Theme.disabledTextColor
                hot: Kirigami.Theme.negativeTextColor
                // gone for a moment when there are new drawings: everybody who shows one makes it anew
                property bool fresh: true
                picture: fresh ? drawn : null
                readonly property Component drawn: Component { Kirigami.Icon { roundToIconSize: false; fallback: "application-x-executable" } }
            }
        }
    }
}
