// SPDX-License-Identifier: GPL-3.0-or-later
// What plays, in the taskbar and what opens over it. The core is a small program of its own (../core), the panel is ../ui.
// Plasma only loads this while there is a player at all (metadata.json: DBusActivationService). The media keys on the keyboard are not
// from here: a part of KDE's in the background has them (mprisservice)
import QtQuick
import QtQuick.Layouts
import org.floppaos.player
import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

PlasmoidItem {
    id: root

    Player { id: core; watch: root.expanded || root.wordy }
    readonly property var now: core.state.now ?? ({})
    readonly property var can: now.can ?? ({})
    readonly property bool there: now.there === true
    readonly property bool playing: now.status === "playing"
    readonly property bool tray: String(Plasmoid.containment?.pluginName).includes("systemtray")
    // next to the tray or on the desktop there is room for the song itself
    readonly property bool wordy: !tray && there && !!now.title

    Plasmoid.icon: playing ? "media-playback-playing-symbolic" : there ? "media-playback-paused-symbolic" : "media-playback-stopped-symbolic"
    Plasmoid.status: PlasmaCore.Types.PassiveStatus
    // between two songs some players stop for a moment: the sign stays
    onThereChanged: if (there) Plasmoid.status = PlasmaCore.Types.ActiveStatus; else leave.restart()
    Timer { id: leave; interval: 2000; onTriggered: if (!root.there) Plasmoid.status = PlasmaCore.Types.PassiveStatus }

    toolTipMainText: there ? now.title || now.name : "Nothing is playing"
    toolTipSubText: !there ? "" : [now.title ? [now.artist, now.name].filter(x => x).join(", ") : "", `Middle click: ${playing ? "pause" : "play"}. Mouse wheel: louder and quieter`].filter(x => x).join("\n")
    toolTipTextFormat: Text.PlainText
    switchWidth: Kirigami.Units.gridUnit * 12
    switchHeight: Kirigami.Units.gridUnit * 9
    hideOnWindowDeactivate: true

    // Plasma gives every part of the taskbar a "Configure" entry. There is nothing to set here
    function noSettings() {
        const a = Plasmoid.internalAction("configure")
        if (a) { a.visible = false; a.enabled = false }
    }
    Component.onCompleted: { noSettings(); if (there) Plasmoid.status = PlasmaCore.Types.ActiveStatus }
    Connections {
        target: Plasmoid
        function onContextualActionsAboutToShow() { root.noSettings() }
    }
    component Entry: PlasmaCore.Action { property string does; onTriggered: core.tell([does]) }
    Plasmoid.contextualActions: [
        Entry { does: "raise"; text: `Open ${root.now.name ?? ""}`; icon.name: "go-up-symbolic"; visible: root.can.raise === true },
        Entry { does: "previous"; text: "Previous"; icon.name: "media-skip-backward"; visible: root.there; enabled: root.can.previous === true },
        Entry { does: "toggle"; text: root.playing ? "Pause" : "Play"; icon.name: root.playing ? "media-playback-pause" : "media-playback-start"; visible: root.there; enabled: root.playing ? root.can.pause === true || root.can.stop === true : root.can.play === true },
        Entry { does: "next"; text: "Next"; icon.name: "media-skip-forward"; visible: root.there; enabled: root.can.next === true },
        Entry { does: "stop"; text: "Stop"; icon.name: "media-playback-stop"; visible: root.there; enabled: root.can.stop === true },
        PlasmaCore.Action { isSeparator: true; visible: root.can.quit === true },
        Entry { does: "quit"; text: `Quit ${root.now.name ?? ""}`; icon.name: "application-exit"; visible: root.can.quit === true }
    ]

    Look {
        id: colors
        u: Kirigami.Units.gridUnit * 1.05
        accent: Kirigami.Theme.highlightColor
        ink: Kirigami.Theme.textColor
        dim: Kirigami.Theme.disabledTextColor
        hot: Kirigami.Theme.negativeTextColor
        picture: Component { Kirigami.Icon { fallback: "folder-music-symbolic" } }
        darkPicture: Component { Kirigami.Icon { isMask: true; color: Kirigami.Theme.backgroundColor } }
    }

    compactRepresentation: MouseArea {
        id: icon
        property int wheel: 0
        property bool was: false
        readonly property bool upright: Plasmoid.formFactor === PlasmaCore.Types.Vertical
        Layout.minimumWidth: upright ? 0 : root.wordy ? song.implicitWidth + Kirigami.Units.smallSpacing * 2 : height
        Layout.minimumHeight: upright ? width : 0
        Layout.maximumWidth: upright ? -1 : Layout.minimumWidth
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.BackButton | Qt.ForwardButton
        onPressed: m => { if (m.button === Qt.LeftButton) was = root.expanded; else core.tell([m.button === Qt.MiddleButton ? "toggle" : m.button === Qt.BackButton ? "previous" : "next"]) }
        onClicked: m => { if (m.button === Qt.LeftButton) root.expanded = !was }
        // the player's own loudness, with KDE's step and KDE's bar on the screen
        onWheel: w => {
            const d = (w.inverted ? -1 : 1) * (w.angleDelta.y || -w.angleDelta.x)
            if (wheel * d < 0) wheel = 0
            wheel += d
            const steps = Math.trunc(wheel / 120)
            wheel -= steps * 120
            if (steps) core.tell(["wheel", steps])
        }
        Kirigami.Icon { visible: !root.wordy; anchors.fill: parent; source: Plasmoid.icon; active: icon.containsMouse }
        RowLayout {
            id: song
            visible: root.wordy
            anchors { fill: parent; leftMargin: icon.upright ? 0 : Kirigami.Units.smallSpacing; rightMargin: anchors.leftMargin }
            spacing: Kirigami.Units.smallSpacing * 2
            Cover { Layout.alignment: Qt.AlignCenter; look: colors; picture_: root.now.cover ?? null; icon_: root.now.icon ?? ""; room: Math.min(icon.width, icon.height) - (icon.upright ? 4 : 10); wide: icon.upright ? icon.width - 4 : room * 1.8; least: room }
            ColumnLayout {
                visible: !icon.upright
                spacing: 0
                component Line: Text { Layout.fillWidth: true; Layout.maximumWidth: Kirigami.Units.gridUnit * 10; textFormat: Text.PlainText; elide: Text.ElideRight; font: Kirigami.Theme.smallFont; color: Kirigami.Theme.textColor }
                Line { text: root.now.title ?? ""; opacity: root.playing ? 1 : 0.7 }
                Line { visible: text !== "" && icon.height > implicitHeight * 2.2; text: root.now.artist ?? ""; opacity: 0.7 }
            }
        }
    }

    fullRepresentation: Item {
        Layout.preferredWidth: panel.implicitWidth
        Layout.minimumWidth: Kirigami.Units.gridUnit * 14
        Layout.preferredHeight: panel.implicitHeight
        Layout.minimumHeight: Kirigami.Units.gridUnit * 10
        PlayerPanel { id: panel; anchors.fill: parent; player: core; open: root.expanded; look: colors }
    }
}
