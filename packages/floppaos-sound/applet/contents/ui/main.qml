// SPDX-License-Identifier: GPL-3.0-or-later
// The loudspeaker in the taskbar and what opens over it. The core is a small program of its own (../core), the panel is ../ui
import QtQuick
import QtQuick.Layouts
import org.floppaos.sound
import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

PlasmoidItem {
    id: root

    readonly property var core: TaskbarSound
    readonly property var out: (core.state.outs ?? []).find(d => d.chosen) ?? null
    readonly property int loud: out ? Math.round(out.volume) : 0
    readonly property bool off: !out || out.muted || loud === 0

    Plasmoid.icon: off ? "audio-volume-muted" : loud <= 25 ? "audio-volume-low" : loud <= 75 ? "audio-volume-medium" : "audio-volume-high"
    Plasmoid.status: PlasmaCore.Types.ActiveStatus
    toolTipMainText: !out ? "No speakers or headphones" : out.muted ? "Muted" : `Volume ${loud} %`
    toolTipSubText: out ? out.name + "\nMouse wheel: louder and quieter. Middle click: mute" : ""
    switchWidth: Kirigami.Units.gridUnit * 10
    switchHeight: Kirigami.Units.gridUnit * 6
    hideOnWindowDeactivate: true

    // the light box behind the sign under the mouse, for the whole tray
    TrayHover { sign: root }

    // Plasma gives every part of the taskbar a "Configure" entry. The settings of this one are the page Sound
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
        PlasmaCore.Action { text: root.out?.muted ? "Sound on" : "Mute"; icon.name: "audio-volume-muted"; onTriggered: core.key("mute") },
        PlasmaCore.Action { text: "Sound settings"; icon.name: "configure"; onTriggered: core.open("kcm_floppaos_sound") }
    ]

    compactRepresentation: MouseArea {
        id: icon
        property int wheel: 0
        property bool was: false
        Layout.minimumWidth: height
        Layout.minimumHeight: width
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton
        onPressed: m => { if (m.button === Qt.LeftButton) was = root.expanded; else core.key("mute") }
        onClicked: m => { if (m.button === Qt.LeftButton) root.expanded = !was }
        // the same as the volume keys: their step, their sound, their bar on the screen
        onWheel: w => {
            const d = (w.inverted ? -1 : 1) * (w.angleDelta.y || -w.angleDelta.x)
            if (wheel * d < 0) wheel = 0
            wheel += d
            const small = w.modifiers & Qt.ShiftModifier ? "_small" : ""
            for (; wheel >= 120; wheel -= 120) core.key("increase_volume" + small)
            for (; wheel <= -120; wheel += 120) core.key("decrease_volume" + small)
        }
        Kirigami.Icon { anchors.fill: parent; source: Plasmoid.icon; active: icon.containsMouse }
    }

    fullRepresentation: Item {
        id: full
        Layout.preferredWidth: panel.implicitWidth
        Layout.minimumWidth: Kirigami.Units.gridUnit * 16
        Layout.preferredHeight: panel.implicitHeight
        Layout.minimumHeight: Math.min(panel.implicitHeight, Kirigami.Units.gridUnit * 24)
        Layout.maximumHeight: panel.implicitHeight
        SoundPanel {
            id: panel
            anchors.fill: parent
            sound: core
            open: root.expanded
            look: Look {
                u: Kirigami.Units.gridUnit * 1.05
                accent: Kirigami.Theme.highlightColor
                ink: Kirigami.Theme.textColor
                dim: Kirigami.Theme.disabledTextColor
                hot: Kirigami.Theme.negativeTextColor
                picture: Component { Kirigami.Icon { fallback: "audio-volume-high" } }
            }
        }
    }
}
