// SPDX-License-Identifier: GPL-3.0-or-later
// USB sticks and drives in the taskbar and what opens over it. The core is a small program of its own (../core), the panel is ../ui
import QtQuick
import QtQuick.Layouts
import org.floppaos.drives
import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

PlasmoidItem {
    id: root
    readonly property var c: Plasmoid.configuration
    Drives {
        id: core
        which: root.c.allDevices ? "all" : root.c.nonRemovableDevices ? "fixed" : "removable"
        onPlugged: if (root.c.popupOnNewDevice) root.expanded = true
        onOpened: root.expanded = false
    }
    readonly property var items: core.state.items ?? []
    readonly property bool writes: items.some(i => i.busy === "eject")

    Plasmoid.icon: "device-notifier-symbolic"
    // only there when something is plugged in, as KDE's
    Plasmoid.status: items.length ? PlasmaCore.Types.ActiveStatus : PlasmaCore.Types.PassiveStatus
    Plasmoid.busy: items.some(i => i.busy)
    toolTipMainText: "Drives"
    toolTipTextFormat: Text.PlainText
    toolTipSubText: writes ? "Still writing. Do not pull it out yet" : items.length ? items.map(i => i.name + (i.free ? `, ${i.free} free` : "")).join("\n") : "Nothing is plugged in"
    switchWidth: Kirigami.Units.gridUnit * 10
    switchHeight: Kirigami.Units.gridUnit * 10
    hideOnWindowDeactivate: true
    function show(which) { c.removableDevices = which === "removable"; c.nonRemovableDevices = which === "fixed"; c.allDevices = which === "all" }
    Plasmoid.contextualActions: [
        PlasmaCore.Action { text: "Only what can be pulled out"; checkable: true; checked: core.which === "removable"; onTriggered: root.show("removable") },
        PlasmaCore.Action { text: "Only built-in drives"; checkable: true; checked: core.which === "fixed"; onTriggered: root.show("fixed") },
        PlasmaCore.Action { text: "All drives"; checkable: true; checked: core.which === "all"; onTriggered: root.show("all") },
        PlasmaCore.Action { isSeparator: true },
        PlasmaCore.Action { text: "Open this when something is plugged in"; checkable: true; checked: root.c.popupOnNewDevice; onTriggered: on => root.c.popupOnNewDevice = on }
    ]
    function noSettings() {
        const a = Plasmoid.internalAction("configure")
        if (a) { a.visible = false; a.enabled = false }
    }
    Component.onCompleted: noSettings()
    Connections { target: Plasmoid; function onContextualActionsAboutToShow() { root.noSettings() } }

    compactRepresentation: MouseArea {
        id: icon
        property bool was: false
        Layout.minimumWidth: height
        Layout.minimumHeight: width
        hoverEnabled: true
        onPressed: was = root.expanded
        onClicked: root.expanded = !was
        Kirigami.Icon { anchors.fill: parent; source: Plasmoid.icon; fallback: "device-notifier"; active: icon.containsMouse }
    }

    fullRepresentation: Item {
        Layout.preferredWidth: panel.implicitWidth
        Layout.minimumWidth: Kirigami.Units.gridUnit * 16
        Layout.preferredHeight: panel.implicitHeight
        Layout.minimumHeight: Kirigami.Units.gridUnit * 12
        DrivesPanel {
            id: panel
            anchors.fill: parent
            drives: core
            open: root.expanded
            look: Look {
                u: Kirigami.Units.gridUnit * 1.05
                accent: Kirigami.Theme.highlightColor
                ink: Kirigami.Theme.textColor
                dim: Kirigami.Theme.disabledTextColor
                hot: Kirigami.Theme.negativeTextColor
                picture: Component { Kirigami.Icon { fallback: "drive-removable-media" } }
            }
        }
    }
}
