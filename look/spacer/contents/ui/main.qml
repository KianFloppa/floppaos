// SPDX-License-Identifier: GPL-3.0-or-later
// The empty part of the taskbar. Plasma's own spacer has no menu entries of its own; this one adds
// "Task Manager" to the right-click menu, as on Windows. With two of them on a taskbar, what is between them stands exactly in the
// middle of the screen ("room" is made after KDE's panelspacer, SPDX-FileCopyrightText: 2014 Marco Martin <mart@kde.org>, GPL-3.0).
import QtQuick
import QtQuick.Layouts
import org.kde.plasma.plasmoid
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasma5support as Plasma5Support

PlasmoidItem {
    id: root
    Layout.fillWidth: true
    Layout.minimumWidth: 0
    preferredRepresentation: fullRepresentation

    readonly property GridLayout row: {
        let at = root.parent
        while (at && !(at instanceof GridLayout)) at = at.parent
        return at as GridLayout
    }
    readonly property real room: {
        if (!row || Plasmoid.formFactor === PlasmaCore.Types.Vertical) return 0
        const parts = [0]       // how wide everything before, between and after the spacers is
        let me = -1
        // by their place on the taskbar: the list itself does not tell when somebody moved one
        for (const c of Array.from(row.children).sort((a, b) => (a.index ?? 999) - (b.index ?? 999))) {
            if (!c.visible) continue
            const p = c.applet?.plasmoid
            if (p?.pluginName === "org.floppaos.spacer" || p?.pluginName === "org.kde.plasma.panelspacer" && p.configuration.expanding) {
                if (p === Plasmoid) me = parts.length - 1
                parts.push(0)
            } else {
                parts[parts.length - 1] += Math.min(c.Layout.maximumWidth, Math.max(c.Layout.minimumWidth, c.Layout.preferredWidth)) + row.columnSpacing
            }
        }
        if (me < 0) return 0
        parts[0] *= 2
        parts[parts.length - 1] *= 2
        return Math.max(0, row.width / (parts.length - 1) - parts[me] / 2 - parts[me + 1] / 2)
    }
    // Plasma takes the sizes from here, not from the ones above
    fullRepresentation: Item {
        Layout.fillWidth: true
        Layout.minimumWidth: 0
        Layout.preferredWidth: root.room
    }

    Plasma5Support.DataSource {
        id: executable
        engine: "executable"
        connectedSources: []
        onNewData: (source, data) => disconnectSource(source)
    }

    // Plasma gives every part of the taskbar a "Configure" entry. This one has nothing to configure: its window was empty
    function noSettings() {
        const a = Plasmoid.internalAction("configure")
        if (a) {
            a.visible = false
            a.enabled = false
        }
    }
    Component.onCompleted: noSettings()
    Connections {
        target: Plasmoid
        function onContextualActionsAboutToShow() { root.noSettings() }
    }

    Plasmoid.contextualActions: [
        PlasmaCore.Action {
            text: "Task Manager"
            icon.name: "floppa-task-manager"
            // the comment makes every start a new source, so it also works while one is still open
            onTriggered: executable.connectSource("floppa-task-manager #" + Date.now())
        },
        PlasmaCore.Action {
            text: "Restart taskbar"
            icon.name: "view-refresh"
            onTriggered: executable.connectSource("systemctl --user --no-block start floppaos-taskbar.service #" + Date.now())
        }
    ]
}
