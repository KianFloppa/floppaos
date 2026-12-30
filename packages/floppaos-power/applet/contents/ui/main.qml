// SPDX-License-Identifier: GPL-3.0-or-later
// The power sign in the taskbar and what opens over it. The core is a small program of its own (../core), the panel is ../ui
import QtQuick
import QtQuick.Layouts
import org.floppaos.power
import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

PlasmoidItem {
    id: root

    Power { id: core; part: "power" }
    readonly property var s: core.state
    readonly property bool mine: s.awake?.mine === true
    readonly property bool lights: (s.monitors ?? []).length > 0

    readonly property string sign: s.icon || "battery-missing"
    Plasmoid.icon: sign + "-symbolic"
    // nothing in the PC has a battery, no monitor can be set, no profile to choose: no sign
    Plasmoid.status: s.show !== true ? PlasmaCore.Types.HiddenStatus : s.low === true ? PlasmaCore.Types.RequiresAttentionStatus : PlasmaCore.Types.ActiveStatus
    toolTipMainText: "Power and brightness"
    // names of devices and apps are in it
    toolTipTextFormat: Text.PlainText
    toolTipSubText: (s.tip ?? "") + (lights ? "\nWheel: brightness" : "") + `\nMiddle click: ${mine ? "let the PC sleep again" : "keep the PC awake"}`
    badgeText: Plasmoid.configuration.showPercentage && typeof s.percent === "number" ? s.percent : ""
    switchWidth: Kirigami.Units.gridUnit * 10
    switchHeight: Kirigami.Units.gridUnit * 10

    // Plasma gives every part of the taskbar a "Configure" entry. There is nothing in it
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
        PlasmaCore.Action { text: "Keep the PC awake"; icon.name: "system-suspend-inhibited"; checkable: true; checked: root.mine; onTriggered: c => core.tell(["awake", c]) },
        PlasmaCore.Action { text: "Show the percentage"; icon.name: "draw-number"; checkable: true; visible: typeof root.s.percent === "number"; checked: Plasmoid.configuration.showPercentage; onTriggered: c => Plasmoid.configuration.showPercentage = c },
        PlasmaCore.Action { text: "Power settings"; icon.name: "configure"; onTriggered: core.settings("kcm_floppaos_power") }
    ]
    Plasmoid.onSecondaryActivated: core.tell(["awake", !mine])

    compactRepresentation: MouseArea {
        id: icon
        property bool was: false
        property real turned: 0
        Layout.minimumWidth: height
        Layout.minimumHeight: width
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton
        onPressed: m => { if (m.button === Qt.LeftButton) was = root.expanded; else Plasmoid.secondaryActivated() }
        onClicked: m => { if (m.button === Qt.LeftButton) root.expanded = !was }
        onWheel: w => {
            // touchpads and fine wheels send small parts of a step
            turned += w.angleDelta.y * (w.inverted ? -1 : 1)
            for (; turned >= 120; turned -= 120) core.tell(["step", true])
            for (; turned <= -120; turned += 120) core.tell(["step", false])
        }
        Kirigami.Icon { anchors.fill: parent; source: Plasmoid.icon; fallback: root.sign; active: icon.containsMouse; color: root.s.low === true ? Kirigami.Theme.negativeTextColor : Kirigami.Theme.textColor; isMask: root.s.low === true }
        // the PC is kept awake from here
        Rectangle { visible: root.mine; anchors { right: parent.right; top: parent.top } width: Math.max(5, Math.round(parent.width * 0.28)); height: width; radius: width / 2; color: Kirigami.Theme.highlightColor }
    }

    fullRepresentation: Item {
        Layout.preferredWidth: panel.implicitWidth
        Layout.minimumWidth: Kirigami.Units.gridUnit * 16
        Layout.preferredHeight: panel.implicitHeight
        Layout.minimumHeight: Math.min(panel.implicitHeight, Kirigami.Units.gridUnit * 20)
        PowerPanel {
            id: panel
            anchors.fill: parent
            power: core
            open: root.expanded
            look: Look {
                u: Kirigami.Units.gridUnit * 1.05
                accent: Kirigami.Theme.highlightColor
                ink: Kirigami.Theme.textColor
                dim: Kirigami.Theme.disabledTextColor
                hot: Kirigami.Theme.negativeTextColor
                picture: Component { Kirigami.Icon { fallback: "battery" } }
            }
        }
    }
}
