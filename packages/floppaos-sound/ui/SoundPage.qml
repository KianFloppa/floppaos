// SPDX-License-Identifier: GPL-3.0-or-later
// The page Sound in System Settings: every device and program with everything that can be set. Only Qt's own parts (test.py)
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

Item {
    id: page
    required property var sound
    required property Look look
    property bool open: true
    property real room: 0
    readonly property real u: look.u
    readonly property var m: model
    readonly property int across: width > u * 62 ? 3 : width > u * 42 ? 2 : 1
    // devices that are not plugged in, and made-up ones that programs bring along
    property bool everything: false
    implicitHeight: all.implicitHeight

    Model { id: model; sound: page.sound }
    Binding { target: page.sound; property: "watch"; value: page.open }
    function shown(l) { return (l ?? []).filter(d => page.everything || d.there && !d.virtual || d.chosen) }

    component Small: QQC2.Label { Layout.fillWidth: true; color: page.look.dim; font.pixelSize: page.u * 0.72; wrapMode: Text.Wrap; textFormat: Text.PlainText }
    component Box: Rectangle {
        id: box
        property string title
        property string say
        default property alias content: inside.data
        Layout.fillWidth: true
        Layout.fillHeight: true
        Layout.alignment: Qt.AlignTop
        Layout.preferredWidth: 1
        implicitHeight: inside.implicitHeight + page.u * 1.8
        radius: 10
        color: Qt.alpha(page.look.ink, 0.045)
        border.color: Qt.alpha(page.look.ink, 0.12)
        ColumnLayout {
            id: inside
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: page.u * 0.9 }
            spacing: page.u * 0.9
            RowLayout {
                Layout.fillWidth: true
                QQC2.Label { Layout.fillWidth: true; text: box.title; color: page.look.ink; font.pixelSize: page.u * 1.05; font.weight: Font.DemiBold }
                QQC2.Label { text: box.say; color: page.look.dim; font.pixelSize: page.u * 0.72 }
            }
        }
    }
    component Pick: QQC2.AbstractButton {
        id: pick
        property bool on: false
        implicitWidth: Math.ceil(implicitContentWidth) + leftPadding + rightPadding + 2
        leftPadding: page.u * 0.7; rightPadding: leftPadding; topPadding: page.u * 0.35; bottomPadding: topPadding
        background: Rectangle { radius: page.u * 0.4; color: pick.on ? Qt.alpha(page.look.accent, 0.2) : Qt.alpha(page.look.ink, pick.down ? 0.2 : pick.hovered ? 0.13 : 0.06); border.color: pick.on || pick.visualFocus ? page.look.accent : Qt.alpha(page.look.ink, 0.1) }
        contentItem: QQC2.Label { text: pick.text; color: pick.on ? page.look.ink : page.look.dim; font.pixelSize: page.u * 0.72; textFormat: Text.PlainText }
    }
    component Tick: QQC2.AbstractButton {
        id: tick
        property bool on: false
        Layout.fillWidth: true
        Accessible.role: Accessible.CheckBox
        Accessible.checked: on
        padding: 0
        background: null
        contentItem: RowLayout {
            spacing: page.u * 0.6
            Rectangle {
                implicitWidth: page.u * 1.7; implicitHeight: page.u * 0.95; radius: height / 2
                color: tick.on ? page.look.accent : Qt.alpha(page.look.ink, 0.18)
                border.width: tick.visualFocus ? 2 : 0; border.color: page.look.ink
                Rectangle { y: page.u * 0.12; x: tick.on ? parent.width - width - y : y; width: page.u * 0.71; height: width; radius: width / 2; color: "white"; Behavior on x { NumberAnimation { duration: 110 } } }
            }
            QQC2.Label { Layout.fillWidth: true; text: tick.text; color: page.look.ink; font.pixelSize: page.u * 0.76; wrapMode: Text.Wrap }
        }
    }
    // one device with all that belongs to it
    component Device: Strip {
        id: dev
        property var d: ({ name: "", id: 0, ports: [], speakers: [] })
        readonly property var card: (model.s.cards ?? []).find(c => c.id === d.card) ?? null
        look: page.look
        one: model.named(d)
        icon: model.icons[d.looks] ?? "audio-card"
        below: d.chosen ? "In use" : !d.there ? "Not plugged in" : ""
        most: Math.max(kind === "out" ? model.most : 100, d.volume ?? 0)
        opens: true
        big: !!d.chosen
        onTell: l => page.sound.tell(l)
        RowLayout {
            spacing: page.u * 0.35
            Pick { visible: !dev.d.chosen; text: dev.kind === "out" ? "Play everything here" : "Use this microphone"; onClicked: page.sound.tell(`default ${dev.kind} ${dev.d.id}`) }
            Pick { text: "Rename"; on: name.visible; onClicked: { name.visible = !name.visible; if (name.visible) { name.text = dev.d.name; name.forceActiveFocus(); name.selectAll() } } }
        }
        QQC2.TextField {
            id: name
            visible: false
            Layout.fillWidth: true
            maximumLength: 80
            color: page.look.ink
            font.pixelSize: page.u * 0.76
            background: Rectangle { radius: page.u * 0.3; color: Qt.alpha(page.look.ink, 0.07); border.color: name.activeFocus ? page.look.accent : Qt.alpha(page.look.ink, 0.15) }
            onAccepted: { visible = false; page.sound.tell(`rename ${dev.d.key} ${text.trim()}`) }
            Keys.onEscapePressed: visible = false
        }
        Small { visible: name.visible; text: "Enter saves. Empty gives it its own name back. The sound stops for a second." }
        Small { visible: (dev.d.ports ?? []).length > 1; text: "Plug" }
        Chips { visible: (dev.d.ports ?? []).length > 1; Layout.fillWidth: true; look: page.look; list: dev.d.ports ?? []; now: dev.d.port; onChosen: id => page.sound.tell(`port ${dev.kind} ${dev.d.id} ${id}`) }
        Small { visible: dev.kind === "out" && (dev.d.speakers ?? []).length > 1; text: "Test" }
        Flow {
            visible: dev.kind === "out" && (dev.d.speakers ?? []).length > 1
            Layout.fillWidth: true
            spacing: page.u * 0.35
            Repeater {
                model: dev.d.speakers ?? []
                Pick { required property var modelData; text: modelData.name; onClicked: page.sound.tell(`test ${dev.d.id} ${modelData.id}`) }
            }
        }
        RowLayout {
            visible: !!dev.d.can_balance && (dev.d.speakers ?? []).length > 1
            Layout.fillWidth: true
            spacing: page.u * 0.5
            Small { Layout.fillWidth: false; text: "Left" }
            QQC2.Slider {
                id: balance
                Layout.fillWidth: true
                from: -100; to: 100; stepSize: 5
                Accessible.name: "Balance"
                onMoved: page.sound.tell(`balance ${dev.kind} ${dev.d.id} ${Math.abs(value) < 8 ? 0 : value}`)
                Binding on value { when: !balance.pressed; value: dev.d.balance ?? 0 }
            }
            Small { Layout.fillWidth: false; text: "Right" }
        }
        Small { visible: usual.list.length > 1; text: "What the sound card does" }
        Chips { id: usual; visible: list.length > 1; Layout.fillWidth: true; look: page.look; list: dev.card ? dev.card.profiles.filter(p => p.there || p.id === dev.card.profile) : []; now: dev.card?.profile; onChosen: id => page.sound.tell(`profile ${dev.card.id} ${id}`) }
    }

    GridLayout {
        id: all
        width: page.width
        columns: page.across
        columnSpacing: page.u * 0.8
        rowSpacing: columnSpacing

        Box {
            title: "Speakers and headphones"
            say: model.out ? "" : page.sound.ready ? "None found" : "Waiting for the sound system"
            Repeater {
                model: page.shown(page.m.s.outs).length
                Device { required property int index; kind: "out"; d: page.shown(page.m.s.outs)[index] ?? ({ name: "", id: 0 }); level: d.chosen ? page.m.level("o", d.id) : 0 }
            }
        }
        Box {
            title: "Programs"
            say: model.apps.length ? "Up to 200 %" : "Nothing plays right now"
            Repeater {
                model: page.m.apps.length
                Strip {
                    id: line
                    required property int index
                    look: page.look
                    one: page.m.apps[index] ?? ({ name: "", id: 0 })
                    icon: one.icon ?? ""
                    kind: "app"
                    most: 200
                    below: one.what ?? ""
                    level: one.playing ? page.m.level("a", one.id) : 0
                    opens: page.m.outs.length > 1
                    onTell: l => page.sound.tell(l)
                    Small { text: "Play it on" }
                    Chips { Layout.fillWidth: true; look: page.look; list: page.m.choices(page.m.outs); now: line.one.device; onChosen: id => page.sound.tell(`move app ${line.one.id} ${id}`) }
                }
            }
            Strip {
                visible: !!model.s.event
                look: page.look
                kind: "event"
                icon: "preferences-desktop-notification-bell"
                one: Object.assign({ id: "x", name: "Messages and warnings", volume: 100, muted: false }, model.s.event ?? {})
                onTell: l => page.sound.tell(l)
            }
            Small { text: "Every program remembers how loud it was. Over 100 % very loud moments can crackle: then take a little less." }
        }
        Box {
            title: "Microphones"
            Repeater {
                model: page.shown(page.m.s.ins).length
                Device { required property int index; kind: "in"; d: page.shown(page.m.s.ins)[index] ?? ({ name: "", id: 0 }); level: d.chosen ? page.m.level("i", d.id) : 0 }
            }
            Repeater {
                model: page.m.recs.length
                Strip {
                    id: ear
                    required property int index
                    look: page.look
                    one: page.m.recs[index] ?? ({ name: "", id: 0 })
                    icon: one.icon ?? ""
                    kind: "rec"
                    below: "is listening"
                    opens: page.m.ins.length > 1
                    onTell: l => page.sound.tell(l)
                    Small { text: "Listens to" }
                    Chips { Layout.fillWidth: true; look: page.look; list: page.m.choices(page.m.ins); now: ear.one.device; onChosen: id => page.sound.tell(`move rec ${ear.one.id} ${id}`) }
                }
            }
            Pick { text: "Make the microphone louder"; onClicked: page.sound.open("kcm_floppaos_mic") }
        }
        Box {
            title: "Volume keys and mouse wheel"
            Small { text: "One step" }
            Flow {
                Layout.fillWidth: true
                spacing: page.u * 0.35
                Repeater { model: [1, 2, 5, 10]; Pick { required property int modelData; text: modelData + " %"; on: model.keys.VolumeStep === modelData; onClicked: page.sound.tell("set VolumeStep " + modelData) } }
            }
            Tick { text: "Up to 150 % for everything"; on: !!model.keys.RaiseMaximumVolume; onClicked: page.sound.tell(`set RaiseMaximumVolume ${!on}`) }
            Tick { text: "A sound at every step"; on: !!model.keys.AudioFeedback; onClicked: page.sound.tell(`set AudioFeedback ${!on}`) }
        }
        Box {
            title: "Shows a bar on the screen for"
            Repeater {
                model: [["Volume", "VolumeOsd"], ["Mute", "MuteOsd"], ["Microphone volume", "MicrophoneSensitivityOsd"], ["Push to talk", "PushToTalkOsd"], ["Another output", "DefaultOutputDeviceOsd"], ["A program that listens while the microphone is muted", "MutedMicrophoneReminderOsd"]]
                Tick { required property var modelData; text: modelData[0]; on: !!page.m.keys[modelData[1]]; onClicked: page.sound.tell(`set ${modelData[1]} ${!on}`) }
            }
        }
        Box {
            title: "Sound cards that are switched off"
            visible: page.across === 3 || sleeping.length > 0
            readonly property var sleeping: (model.s.cards ?? []).filter(c => { const p = c.profiles.find(p => p.id === c.profile); return !p || p.id === "off" || p.outs + p.ins === 0 })
            say: sleeping.length ? "" : "None"
            Repeater {
                model: parent.parent.sleeping
                ColumnLayout {
                    id: card
                    required property var modelData
                    Layout.fillWidth: true
                    spacing: page.u * 0.35
                    QQC2.Label { Layout.fillWidth: true; text: card.modelData.name; textFormat: Text.PlainText; elide: Text.ElideRight; color: page.look.ink; font.pixelSize: page.u * 0.8; font.weight: Font.DemiBold }
                    Chips { Layout.fillWidth: true; look: page.look; list: card.modelData.profiles.filter(p => p.there); now: card.modelData.profile; onChosen: id => page.sound.tell(`profile ${card.modelData.id} ${id}`) }
                }
            }
            Tick { text: "Also list what is not plugged in"; on: page.everything; onClicked: page.everything = !page.everything }
        }
    }
}
