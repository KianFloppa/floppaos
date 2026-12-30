// SPDX-License-Identifier: GPL-3.0-or-later
// The microphone in the taskbar, only while a program listens to it. In the tray it is the small sign; the wide one stands next to the
// tray (taskbar-look --set mic wide), because every sign in the tray gets the same room
import QtQuick
import QtQuick.Layouts
import org.floppaos.sound
import org.kde.kirigami as Kirigami
import org.kde.ksvg as KSvg
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

PlasmoidItem {
    id: root

    readonly property var core: TaskbarSound
    readonly property bool tray: /systemtray|floppaos\.tray/.test(String(Plasmoid.containment?.pluginName))
    readonly property var ins: core.state.ins ?? []
    // programs that listen to a microphone. What the speakers play can be recorded too: those have no device here
    readonly property var recs: (core.state.recs ?? []).filter(r => ins.some(d => d.id === r.device))
    readonly property var mics: ins.filter(d => recs.some(r => r.device === d.id))
    readonly property bool used: recs.length > 0
    readonly property bool muted: used ? mics.every(d => d.muted) : ins.length > 0 && ins.every(d => d.muted)
    readonly property bool here: used && (tray ? !core.micWide : core.micSign === "wide")
    readonly property bool measures: here && !muted && core.micSign !== "off"
    onMeasuresChanged: core.hear(root, measures)

    Plasmoid.icon: "audio-input-microphone"
    Plasmoid.status: here ? PlasmaCore.Types.ActiveStatus : PlasmaCore.Types.HiddenStatus
    toolTipMainText: muted ? "Microphone muted" : "Microphone"
    toolTipSubText: {
        const names = [...new Set(recs.map(r => r.name))]
        const who = !names.length ? "No program is using the microphone"
            : (names.length > 1 ? names.slice(0, -1).join(", ") + " and " + names[names.length - 1] + " are" : names[0] + " is") + " using the microphone" + (ins.length > 1 && mics.length === 1 ? " (" + mics[0].name + ")" : "")
        const loud = measures ? "\nYour voice: " + ["nothing comes in", "very quiet", "good", "loud", "too loud, it gets cut off"][core.voiceWord] : ""
        return who + loud + "\nClick: " + (muted ? "on again" : "mute") + ". Mouse wheel: louder and quieter"
    }
    toolTipTextFormat: Text.PlainText
    preferredRepresentation: fullRepresentation

    // like KDE's sign: all microphones at once, and back only those that were on
    property var hushed: []
    function mute() {
        const on = muted
        const which = ins.filter(d => on ? d.muted && (!hushed.length || hushed.includes(d.id) || recs.some(r => r.device === d.id)) : !d.muted).map(d => d.id)
        hushed = on ? [] : which
        for (const id of which) core.tell(`mute in ${id} ${on ? 0 : 1}`)
        if (core.state.keys?.MicrophoneSensitivityOsd !== false) core.showMic(on ? Math.min(100, Math.round((mics[0] ?? ins[0])?.volume ?? 0)) : 0)
    }

    function noSettings() {
        const a = Plasmoid.internalAction("configure")
        if (a) { a.visible = false; a.enabled = false }
    }
    Component.onCompleted: {
        noSettings()
        if (!tray) core.wideSign(root)
        core.hear(root, measures)
    }
    Connections {
        target: Plasmoid
        function onContextualActionsAboutToShow() { root.noSettings() }
    }
    Plasmoid.contextualActions: [
        PlasmaCore.Action { text: root.muted ? "Microphone on" : "Mute"; icon.name: "microphone-sensitivity-muted"; onTriggered: root.mute() },
        PlasmaCore.Action { text: "Show the level: small"; checkable: true; checked: core.micSign === "small"; onTriggered: { core.setMicSign("small"); checked = Qt.binding(() => core.micSign === "small") } },
        PlasmaCore.Action { text: "Show the level: wide"; checkable: true; checked: core.micSign === "wide"; onTriggered: { core.setMicSign("wide"); checked = Qt.binding(() => core.micSign === "wide") } },
        PlasmaCore.Action { text: "Do not show the level"; checkable: true; checked: core.micSign === "off"; onTriggered: { core.setMicSign("off"); checked = Qt.binding(() => core.micSign === "off") } },
        PlasmaCore.Action { text: "Microphone settings"; icon.name: "configure"; onTriggered: core.open("kcm_floppaos_mic") }
    ]

    // around it: in the tray KDE shows the words and the box, next to the tray we do
    fullRepresentation: PlasmaCore.ToolTipArea {
        id: place
        readonly property bool vertical: Plasmoid.formFactor === PlasmaCore.Types.Vertical
        // as large as the signs in the tray
        readonly property real size: root.tray ? Math.min(width, height) : Math.min(Kirigami.Units.iconSizes.smallMedium, vertical ? width : height)
        Layout.minimumWidth: root.tray || vertical ? 0 : size * 1.4
        Layout.preferredWidth: root.tray || vertical ? -1 : sign.implicitWidth + size * 0.4
        Layout.maximumWidth: root.tray || vertical ? -1 : Layout.preferredWidth
        Layout.minimumHeight: vertical && !root.tray ? size * 1.4 : 0
        Layout.maximumHeight: vertical && !root.tray ? size * 1.4 : -1
        active: !root.tray
        mainText: root.toolTipMainText
        subText: root.toolTipSubText
        textFormat: root.toolTipTextFormat

        KSvg.FrameSvgItem {
            readonly property var edges: {
                let i = place.parent
                while (i && !i.isAppletContainer) i = i.parent
                return i ? ["left", "top", "right", "bottom"].map(e => (place.vertical === (e === "left" || e === "right")) ? i.getMargins(e, true) : 0) : [0, 0, 0, 0]
            }
            anchors { fill: parent; leftMargin: -edges[0]; topMargin: -edges[1]; rightMargin: -edges[2]; bottomMargin: -edges[3] }
            imagePath: "widgets/tabbar"
            prefix: Plasmoid.location === PlasmaCore.Types.LeftEdge ? "west-active-tab" : Plasmoid.location === PlasmaCore.Types.RightEdge ? "east-active-tab" : "south-active-tab"
            opacity: area.containsMouse && !root.tray ? 0.6 : 0
            visible: opacity > 0
            Behavior on opacity { NumberAnimation { duration: Kirigami.Units.shortDuration } }
        }
        MouseArea {
            id: area
            property int wheel: 0
            anchors.fill: parent
            hoverEnabled: true
            acceptedButtons: Qt.LeftButton | Qt.MiddleButton
            onClicked: root.mute()
            // the same as KDE's keys for it: their step, their bar on the screen
            onWheel: w => {
                const d = (w.inverted ? -1 : 1) * (w.angleDelta.y || -w.angleDelta.x)
                if (wheel * d < 0) wheel = 0
                wheel += d
                for (; wheel >= 120; wheel -= 120) root.core.key("increase_microphone_volume")
                for (; wheel <= -120; wheel += 120) root.core.key("decrease_microphone_volume")
            }
        }
        MicSign {
            id: sign
            anchors.fill: parent
            size: place.size
            mode: root.core.micSign === "wide" && (root.tray || place.vertical) ? "small" : root.core.micSign
            voice: root.core.voice
            word: root.core.voiceWord
            muted: root.muted
            look: Look { ink: Kirigami.Theme.textColor; hot: Kirigami.Theme.negativeTextColor }
        }
    }
}
