// SPDX-License-Identifier: GPL-3.0-or-later
// The network in the taskbar and what opens over it. The core is a small program of its own (../core), the panel is ../ui
import QtQuick
import QtQuick.Layouts
import org.floppaos.network
import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

PlasmoidItem {
    id: root

    Network { id: core }
    readonly property var s: core.state
    readonly property bool wifi: typeof s.wifi === "boolean"
    readonly property bool plane: s.airplane === true

    // the plain kind in one color, as KDE's own in the taskbar
    readonly property string sign: s.icon || "network-wireless-disconnected"
    Plasmoid.icon: sign.endsWith("-symbolic") ? sign : sign + "-symbolic"
    Plasmoid.status: PlasmaCore.Types.ActiveStatus
    Plasmoid.busy: (s.active ?? []).some(a => a.state === "connecting")
    toolTipMainText: "Networks"
    toolTipSubText: (s.tip || (core.ready ? "Not connected" : "Waiting for the network service")) + (wifi || plane ? `\nMiddle click: airplane mode ${plane ? "off" : "on"}` : "")
    switchWidth: Kirigami.Units.gridUnit * 10
    switchHeight: Kirigami.Units.gridUnit * 10
    hideOnWindowDeactivate: true

    // Plasma gives every part of the taskbar a "Configure" entry. The settings of this one are the page Wi-Fi & Internet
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
        PlasmaCore.Action { text: root.s.wifi ? "Turn Wi-Fi off" : "Turn Wi-Fi on"; icon.name: "network-wireless"; visible: root.wifi && !root.plane; onTriggered: core.tell(["wifi", !root.s.wifi]) },
        PlasmaCore.Action { text: root.plane ? "Turn airplane mode off" : "Turn airplane mode on"; icon.name: "network-flightmode-on"; visible: root.wifi || root.plane; onTriggered: core.tell(["airplane", !root.plane]) },
        PlasmaCore.Action { text: "Sign in to this network"; icon.name: "internet-web-browser"; visible: root.s.online === "portal"; onTriggered: core.signIn() },
        PlasmaCore.Action { text: "VPN and special settings"; icon.name: "network-vpn"; onTriggered: core.special() },
        PlasmaCore.Action { text: "Network settings"; icon.name: "configure"; onTriggered: core.settings() }
    ]

    compactRepresentation: MouseArea {
        id: icon
        property bool was: false
        Layout.minimumWidth: height
        Layout.minimumHeight: width
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton
        onPressed: m => { if (m.button === Qt.LeftButton) was = root.expanded; else if (root.wifi || root.plane) core.tell(["airplane", !root.plane]) }
        onClicked: m => { if (m.button === Qt.LeftButton) root.expanded = !was }
        Kirigami.Icon { anchors.fill: parent; source: Plasmoid.icon; fallback: root.sign; active: icon.containsMouse }
    }

    fullRepresentation: Item {
        Layout.preferredWidth: panel.implicitWidth
        Layout.minimumWidth: Kirigami.Units.gridUnit * 16
        Layout.preferredHeight: panel.implicitHeight
        Layout.minimumHeight: Kirigami.Units.gridUnit * 20
        NetworkPanel {
            id: panel
            anchors.fill: parent
            network: core
            open: root.expanded
            look: Look {
                u: Kirigami.Units.gridUnit * 1.05
                accent: Kirigami.Theme.highlightColor
                ink: Kirigami.Theme.textColor
                dim: Kirigami.Theme.disabledTextColor
                hot: Kirigami.Theme.negativeTextColor
                picture: Component { Kirigami.Icon { fallback: "network-wireless" } }
            }
        }
    }
}
