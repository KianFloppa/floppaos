// SPDX-License-Identifier: GPL-3.0-or-later
// The clipboard in the taskbar and what opens over it. The core is a small program of its own (../core), the panel is ../ui
import QtQuick
import QtQuick.Layouts
import org.floppaos.clipboard
import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

PlasmoidItem {
    id: root
    readonly property var items: Clipboard.state.items ?? []
    readonly property var now: items.find(i => i.now) ?? null

    Plasmoid.icon: "klipper-symbolic"
    // as KDE's: next to the clock as long as there is something in it
    Plasmoid.status: items.length ? PlasmaCore.Types.ActiveStatus : PlasmaCore.Types.PassiveStatus
    toolTipMainText: "Clipboard"
    toolTipTextFormat: Text.PlainText
    toolTipSubText: !now ? "Nothing to paste" : now.kind === "picture" ? "A picture" : String(now.text).slice(0, 120)
    switchWidth: Kirigami.Units.gridUnit * 10
    switchHeight: Kirigami.Units.gridUnit * 10
    hideOnWindowDeactivate: true
    Component.onCompleted: Clipboard.listen()
    Connections { target: Clipboard; function onAsked() { root.expanded = !root.expanded } }
    Plasmoid.contextualActions: [
        PlasmaCore.Action { text: "Clear"; icon.name: "edit-clear-history"; enabled: root.items.some(i => !i.pin); onTriggered: Clipboard.tell(["clear"]) }
    ]

    compactRepresentation: MouseArea {
        id: icon
        property bool was: false
        Layout.minimumWidth: height
        Layout.minimumHeight: width
        hoverEnabled: true
        onPressed: was = root.expanded
        onClicked: root.expanded = !was
        Kirigami.Icon { anchors.fill: parent; source: Plasmoid.icon; fallback: "edit-paste-symbolic"; active: icon.containsMouse }
    }

    fullRepresentation: Item {
        Layout.preferredWidth: panel.implicitWidth
        Layout.minimumWidth: Kirigami.Units.gridUnit * 16
        Layout.preferredHeight: panel.implicitHeight
        Layout.minimumHeight: Kirigami.Units.gridUnit * 16
        ClipboardPanel {
            id: panel
            anchors.fill: parent
            focus: true
            clipboard: Clipboard
            open: root.expanded
            onUsed: root.expanded = false
            look: Look {
                u: Kirigami.Units.gridUnit * 1.05
                accent: Kirigami.Theme.highlightColor
                ink: Kirigami.Theme.textColor
                dim: Kirigami.Theme.disabledTextColor
                hot: Kirigami.Theme.negativeTextColor
                picture: Component { Kirigami.Icon { fallback: "edit-paste" } }
            }
        }
    }
}
