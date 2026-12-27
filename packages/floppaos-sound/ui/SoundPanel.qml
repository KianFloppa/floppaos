// SPDX-License-Identifier: GPL-3.0-or-later
// What opens over the taskbar. Only Qt's own parts, so it can be looked at without KDE (test.py)
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

Item {
    id: panel
    required property var sound         // sound.h
    required property Look look
    property bool open: true
    readonly property real u: look.u
    readonly property var m: model
    implicitWidth: u * 20
    implicitHeight: Math.min(all.implicitHeight + foot.implicitHeight + u * 2.4, u * 38)

    Model { id: model; sound: panel.sound }
    Binding { target: panel.sound; property: "watch"; value: panel.open }

    component Head: QQC2.Label { Layout.fillWidth: true; color: panel.look.dim; font.pixelSize: panel.u * 0.72; font.weight: Font.DemiBold; elide: Text.ElideRight }
    component Line: Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Qt.alpha(panel.look.ink, 0.1) }

    Flickable {
        id: flick
        anchors { left: parent.left; right: parent.right; top: parent.top; bottom: foot.top; margins: panel.u * 0.8 }
        contentHeight: all.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        QQC2.ScrollBar.vertical: QQC2.ScrollBar { policy: flick.contentHeight > flick.height + 1 ? QQC2.ScrollBar.AsNeeded : QQC2.ScrollBar.AlwaysOff }

        ColumnLayout {
            id: all
            width: flick.width
            spacing: panel.u * 0.7

            QQC2.Label {
                visible: !panel.sound.ready || !model.out && !model.input
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                color: panel.look.dim
                font.pixelSize: panel.u * 0.8
                text: panel.sound.ready ? "No speakers or headphones found. Plug some in, they show up here by themselves." : "Waiting for the sound system"
            }
            Strip {
                visible: !!model.out
                big: true
                look: panel.look
                one: model.out ? model.named(model.out) : ({ name: "", id: 0 })
                icon: model.icons[model.out?.looks] ?? "audio-speakers"
                kind: "out"
                most: Math.max(model.most, model.out?.volume ?? 0)
                level: model.level("o", one.id)
                opens: model.outs.length > 1
                onTell: l => panel.sound.tell(l)
                Head { text: "Play everything on" }
                Chips { Layout.fillWidth: true; look: panel.look; list: model.choices(model.outs); now: model.out?.id; onChosen: id => panel.sound.tell("default out " + id) }
            }
            Line { visible: !!model.out }
            Head { visible: !!model.out; text: model.apps.length ? "Programs" : "Nothing plays right now" }
            Repeater {
                model: model.apps.length
                Strip {
                    id: line
                    required property int index
                    look: panel.look
                    one: panel.m.apps[index] ?? ({ name: "", id: 0 })
                    icon: one.icon ?? ""
                    kind: "app"
                    most: 200
                    below: one.what ?? ""
                    level: one.playing ? panel.m.level("a", one.id) : 0
                    opens: panel.m.outs.length > 1
                    onTell: l => panel.sound.tell(l)
                    Head { text: "Play it on" }
                    Chips { Layout.fillWidth: true; look: panel.look; list: panel.m.choices(panel.m.outs); now: line.one.device; onChosen: id => panel.sound.tell(`move app ${line.one.id} ${id}`) }
                }
            }
            Line { visible: !!model.input }
            Strip {
                visible: !!model.input
                look: panel.look
                one: model.input ? model.named(model.input) : ({ name: "", id: 0 })
                icon: model.icons[model.input?.looks] ?? "audio-input-microphone"
                kind: "in"
                // louder than 100 is what the page Microphone is for; what is set there shows here
                most: Math.max(100, model.input?.volume ?? 0)
                level: model.level("i", one.id)
                below: model.recs.length ? (model.recs.length === 1 ? model.recs[0].name + " is listening" : model.recs.length + " programs are listening") : ""
                opens: model.ins.length > 1 || model.recs.length > 0
                onTell: l => panel.sound.tell(l)
                Head { visible: model.ins.length > 1; text: "Microphone" }
                Chips { visible: model.ins.length > 1; Layout.fillWidth: true; look: panel.look; list: model.choices(model.ins); now: model.input?.id; onChosen: id => panel.sound.tell("default in " + id) }
                Repeater {
                    model: panel.m.recs.length
                    Strip { required property int index; look: panel.look; kind: "rec"; one: panel.m.recs[index] ?? ({ name: "", id: 0 }); icon: one.icon ?? ""; onTell: l => panel.sound.tell(l) }
                }
            }
        }
    }
    RowLayout {
        id: foot
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: panel.u * 0.8 }
        spacing: panel.u * 0.4
        Repeater {
            model: [["Sound settings", "kcm_floppaos_sound"], ["Microphone", "kcm_floppaos_mic"]]
            QQC2.AbstractButton {
                id: link
                required property var modelData
                text: modelData[0]
                Layout.fillWidth: true
                implicitHeight: panel.u * 1.7
                onClicked: panel.sound.open(modelData[1])
                background: Rectangle { radius: panel.u * 0.4; color: Qt.alpha(panel.look.ink, link.down ? 0.2 : link.hovered ? 0.13 : 0.06); border.width: link.visualFocus ? 2 : 0; border.color: panel.look.accent }
                contentItem: QQC2.Label { text: link.text; color: panel.look.ink; font.pixelSize: panel.u * 0.74; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
            }
        }
    }
}
