// SPDX-License-Identifier: GPL-3.0-or-later
// The keyboard layout in the taskbar: a click takes the next one, the menu and the wheel any. No sign with only one layout
import QtQuick
import QtQuick.Layouts
import org.floppaos.power
import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

PlasmoidItem {
    id: root

    Power { id: core; part: "keyboard" }
    readonly property var all: core.state.layouts ?? []
    readonly property var one: all[core.state.layout ?? 0] ?? null
    readonly property int style: Plasmoid.configuration.displayStyle

    Plasmoid.icon: "input-keyboard-symbolic"
    Plasmoid.status: all.length > 1 ? PlasmaCore.Types.ActiveStatus : PlasmaCore.Types.HiddenStatus
    toolTipMainText: "Keyboard layout"
    toolTipTextFormat: Text.PlainText
    toolTipSubText: (one?.name ?? "") + "\nClick: the next one"
    preferredRepresentation: compactRepresentation
    function noSettings() {
        const a = Plasmoid.internalAction("configure")
        if (a) { a.visible = false; a.enabled = false }
    }
    Component.onCompleted: noSettings()
    Connections {
        target: Plasmoid
        function onContextualActionsAboutToShow() { root.noSettings() }
        // the shortcut of this part of the taskbar
        function onActivated() { core.tell(["next"]) }
    }
    Plasmoid.contextualActions: [
        PlasmaCore.Action { text: "All layouts"; icon.name: "input-keyboard"; onTriggered: later.start() },
        PlasmaCore.Action { text: "Show the flag"; icon.name: "flag"; checkable: true; checked: root.style > 0; onTriggered: c => Plasmoid.configuration.displayStyle = c ? 2 : 0 },
        PlasmaCore.Action { text: "Keyboard settings"; icon.name: "configure"; onTriggered: core.settings("kcm_keyboard") }
    ]
    // when the menu is gone: a window that closes takes the panel with it
    Timer { id: later; interval: 250; onTriggered: root.expanded = true }

    compactRepresentation: MouseArea {
        id: area
        property real turned: 0
        Layout.minimumWidth: Math.max(height, letters.implicitWidth)
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton
        onClicked: m => { if (m.button === Qt.MiddleButton) root.expanded = !root.expanded; else core.tell(["next"]) }
        onWheel: w => {
            turned += w.angleDelta.y * (w.inverted ? -1 : 1)
            for (; turned >= 120; turned -= 120) core.tell(["previous"])
            for (; turned <= -120; turned += 120) core.tell(["next"])
        }
        Loader {
            id: flag
            anchors.fill: parent
            active: root.style > 0
            source: "Flag.qml"
            onLoaded: item.code = Qt.binding(() => root.one?.code ?? "")
        }
        Letters { id: letters; anchors.fill: parent; text: root.one?.short ?? ""; style: root.style; flag: flag.item; ink: Kirigami.Theme.textColor }
    }
    fullRepresentation: LayoutPanel {
        Layout.preferredWidth: implicitWidth
        Layout.minimumWidth: Kirigami.Units.gridUnit * 14
        Layout.preferredHeight: implicitHeight
        Layout.minimumHeight: Math.min(implicitHeight, Kirigami.Units.gridUnit * 20)
        power: core
        onDone: root.expanded = false
        look: Look { u: Kirigami.Units.gridUnit * 1.05; accent: Kirigami.Theme.highlightColor; ink: Kirigami.Theme.textColor; dim: Kirigami.Theme.disabledTextColor; hot: Kirigami.Theme.negativeTextColor }
    }
}
