// SPDX-License-Identifier: GPL-3.0-or-later
// The empty part of the taskbar. Plasma's own spacer has no menu entries of its own; this one adds
// "Task Manager" to the right-click menu, as on Windows.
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
    fullRepresentation: Item {
        Layout.fillWidth: true
        Layout.minimumWidth: 0
    }

    Plasma5Support.DataSource {
        id: executable
        engine: "executable"
        connectedSources: []
        onNewData: (source, data) => disconnectSource(source)
    }

    Plasmoid.contextualActions: [
        PlasmaCore.Action {
            text: "Task Manager"
            icon.name: "utilities-system-monitor"
            // the comment makes every start a new source, so it also works while one is still open
            onTriggered: executable.connectSource("plasma-systemmonitor #" + Date.now())
        }
    ]
}
