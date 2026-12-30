// SPDX-License-Identifier: GPL-3.0-or-later
// Bluetooth in the taskbar and what opens over it. The core is a small program of its own (../core), the panel is ../ui
import QtQuick
import QtQuick.Layouts
import org.floppaos.bluetooth
import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

PlasmoidItem {
    id: root

    Bluetooth { id: core }
    readonly property var s: core.state
    readonly property bool on: s.on === true
    readonly property bool can: s.there === true && s.hard !== true
    readonly property int count: (s.devices ?? []).filter(d => d.state === "on").length
    property bool pairs: false      // "Pair a device" was chosen in the menu

    readonly property string sign: s.icon || "network-bluetooth-inactive"
    Plasmoid.icon: sign + "-symbolic"
    // as KDE's: while it is off it waits behind the arrow of the tray
    Plasmoid.status: on ? PlasmaCore.Types.ActiveStatus : PlasmaCore.Types.PassiveStatus
    Plasmoid.busy: !!s.pair || (s.devices ?? []).some(d => d.state === "connecting" || d.state === "leaving")
    toolTipMainText: "Bluetooth"
    // the names in it come from the devices
    toolTipTextFormat: Text.PlainText
    toolTipSubText: (s.tip || "Waiting for the Bluetooth service") + (can ? `\nMiddle click: turn it ${on ? "off" : "on"}` : "")
    badgeText: Plasmoid.configuration.showNumberOfConnectedDevices && count > 0 ? count : ""
    switchWidth: Kirigami.Units.gridUnit * 10
    switchHeight: Kirigami.Units.gridUnit * 10
    // looking at the phone or typing on the new keyboard must not close it
    hideOnWindowDeactivate: !s.pair
    onExpandedChanged: () => { if (!root.expanded) root.pairs = false }

    // Plasma gives every part of the taskbar a "Configure" entry. The settings of this one are KDE's page for Bluetooth
    function noSettings() {
        const a = Plasmoid.internalAction("configure")
        if (a) { a.visible = false; a.enabled = false }
    }
    Component.onCompleted: noSettings()
    Connections {
        target: Plasmoid
        function onContextualActionsAboutToShow() { root.noSettings() }
    }
    Plasmoid.contextualActions: [
        PlasmaCore.Action { text: root.on ? "Turn Bluetooth off" : "Turn Bluetooth on"; icon.name: "preferences-system-bluetooth"; visible: root.can; onTriggered: core.tell(["power", !root.on]) },
        PlasmaCore.Action { text: "Pair a device"; icon.name: "list-add"; visible: root.on; onTriggered: later.start() },
        PlasmaCore.Action { text: "Show how many are connected"; icon.name: "draw-number"; checkable: true; checked: Plasmoid.configuration.showNumberOfConnectedDevices; onTriggered: c => Plasmoid.configuration.showNumberOfConnectedDevices = c },
        PlasmaCore.Action { text: "Bluetooth settings"; icon.name: "configure"; onTriggered: core.settings() }
    ]
    // when the menu is gone: a window that closes takes the panel with it
    Timer { id: later; interval: 250; onTriggered: { root.pairs = true; root.expanded = true } }
    // the middle click, also from KDE's shortcuts
    Plasmoid.onSecondaryActivated: if (can) core.tell(["power", !on])

    compactRepresentation: MouseArea {
        id: icon
        property bool was: false
        Layout.minimumWidth: height
        Layout.minimumHeight: width
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton
        onPressed: m => { if (m.button === Qt.LeftButton) was = root.expanded; else Plasmoid.secondaryActivated() }
        onClicked: m => { if (m.button === Qt.LeftButton) root.expanded = !was }
        Kirigami.Icon { anchors.fill: parent; source: Plasmoid.icon; fallback: root.sign; active: icon.containsMouse }
    }

    fullRepresentation: Item {
        Layout.preferredWidth: panel.implicitWidth
        Layout.minimumWidth: Kirigami.Units.gridUnit * 16
        Layout.preferredHeight: panel.implicitHeight
        Layout.minimumHeight: Kirigami.Units.gridUnit * 20
        BluetoothPanel {
            id: panel
            anchors.fill: parent
            bluetooth: core
            open: root.expanded
            onPairsChanged: if (!pairs) root.pairs = false
            Connections {
                target: root
                function onPairsChanged() { if (root.pairs) panel.pairs = true }
            }
            Component.onCompleted: if (root.pairs) pairs = true
            look: Look {
                u: Kirigami.Units.gridUnit * 1.05
                accent: Kirigami.Theme.highlightColor
                ink: Kirigami.Theme.textColor
                dim: Kirigami.Theme.disabledTextColor
                hot: Kirigami.Theme.negativeTextColor
                picture: Component { Kirigami.Icon { fallback: "network-bluetooth" } }
            }
        }
    }
}
