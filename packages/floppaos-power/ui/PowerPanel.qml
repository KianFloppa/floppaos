// SPDX-License-Identifier: GPL-3.0-or-later
// What opens over the power sign. Only Qt's own parts, so it can be looked at without KDE (test-panel.py)
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

Item {
    id: panel
    required property var power         // power.h
    required property Look look
    property bool open: true
    readonly property real u: look.u
    readonly property var s: power.state ?? ({})
    readonly property var others: s.awake?.all ?? []
    implicitWidth: u * 21
    implicitHeight: Math.min(all.implicitHeight + u * 1.6, u * 40)
    onOpenChanged: { flick.contentY = 0; if (!open && s.error) power.tell(["seen"]) }

    component Head: RowLayout {
        property string text
        Layout.fillWidth: true
        Layout.topMargin: panel.u * 0.35
        spacing: panel.u * 0.5
        QQC2.Label { text: parent.text; color: panel.look.dim; font.pixelSize: panel.u * 0.72; font.weight: Font.DemiBold }
        Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Qt.alpha(panel.look.ink, 0.1) }
    }
    component Say: QQC2.Label { Layout.fillWidth: true; wrapMode: Text.Wrap; textFormat: Text.PlainText; color: panel.look.dim; font.pixelSize: panel.u * 0.7 }
    component Bright: ColumnLayout {
        id: bright
        property string name
        property string sign
        property real now
        property int most: 100
        property string unit: " %"
        signal wanted(int to)
        Layout.fillWidth: true
        spacing: 0
        RowLayout {
            QQC2.Label { Layout.fillWidth: true; text: bright.name; textFormat: Text.PlainText; elide: Text.ElideRight; color: panel.look.ink; font.pixelSize: panel.u * 0.76 }
            QQC2.Label { text: Math.round(slide.value) + bright.unit; color: panel.look.dim; font.pixelSize: panel.u * 0.76 }
        }
        RowLayout {
            spacing: panel.u * 0.5
            Loader { Layout.preferredWidth: Math.round(panel.u); Layout.preferredHeight: Layout.preferredWidth; sourceComponent: panel.look.picture; onLoaded: item.source = Qt.binding(() => bright.sign) }
            Slide { id: slide; Layout.fillWidth: true; look: panel.look; now: bright.now; most: bright.most; Accessible.name: "Brightness: " + bright.name; onWanted: to => bright.wanted(to) }
        }
    }

    Flickable {
        id: flick
        anchors { fill: parent; margins: panel.u * 0.8; rightMargin: 0 }
        contentHeight: all.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        QQC2.ScrollBar.vertical: QQC2.ScrollBar { policy: flick.contentHeight > flick.height ? QQC2.ScrollBar.AlwaysOn : QQC2.ScrollBar.AlwaysOff }

        ColumnLayout {
            id: all
            width: flick.width - panel.u * 0.8
            spacing: panel.u * 0.4

            Say { visible: text !== ""; text: panel.s.error ?? ""; color: panel.look.hot }

            // the lists only count: a new number must not build a slider again while a finger is on it
            Head { visible: batteries.count > 0; text: "Batteries" }
            Repeater { id: batteries; model: (panel.s.batteries ?? []).length; Cell { required property int index; look: panel.look; one: panel.s.batteries?.[index] ?? ({ name: "" }) } }

            Head { visible: monitors.count > 0 || !!panel.s.keys; text: "Brightness" }
            Repeater {
                id: monitors
                model: (panel.s.monitors ?? []).length
                Bright {
                    required property int index
                    readonly property var one: panel.s.monitors?.[index] ?? ({ name: "", now: 0 })
                    name: one.name; now: one.now; sign: "brightness-high-symbolic"
                    onWanted: to => panel.power.tell(["bright", one.key, to])
                }
            }
            Bright { visible: !!panel.s.keys; name: "Keyboard light"; sign: "input-keyboard-symbolic"; unit: ` of ${most}`; now: panel.s.keys?.now ?? 0; most: panel.s.keys?.max ?? 1; onWanted: to => panel.power.tell(["keys", to]) }
            Switch { visible: !!panel.s.night; look: panel.look; text: "Night Light"; below: panel.s.night?.mine ? "Paused until you turn it on again" : panel.s.night?.paused ? "An app pauses it" : panel.s.night?.on ? "The screen is warmer now" : "It starts by itself in the evening"; on: !!panel.s.night && !panel.s.night.paused; onFlipped: to => panel.power.tell(["night", to]) }

            Head { visible: !!panel.s.profile; text: "Power profile" }
            RowLayout {
                visible: !!panel.s.profile
                Layout.fillWidth: true
                spacing: panel.u * 0.35
                Repeater {
                    model: panel.s.profile?.all ?? []
                    Push { required property var modelData; Layout.fillWidth: true; Layout.preferredWidth: 1; implicitHeight: panel.u * 1.9; look: panel.look; text: modelData[1]; main: panel.s.profile?.now === modelData[0]; Accessible.checked: main; onClicked: panel.power.tell(["profile", modelData[0]]) }
                }
            }
            Say { visible: text !== ""; text: [panel.s.profile?.slow ?? ""].concat(panel.s.profile?.holds ?? []).filter(t => t).join("\n") }

            Head { text: "Sleep" }
            Switch { look: panel.look; text: "Keep the PC awake"; below: on ? "No sleep and the screen stays on" : ""; on: panel.s.awake?.mine === true; onFlipped: to => panel.power.tell(["awake", to]) }
            Repeater {
                model: panel.others
                RowLayout {
                    id: other
                    required property var modelData
                    Layout.fillWidth: true
                    spacing: panel.u * 0.5
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 0
                        Say { color: panel.look.ink; font.pixelSize: panel.u * 0.76; text: other.modelData.who + (other.modelData.allowed ? " keeps the PC awake" : " may not keep the PC awake") }
                        Say { visible: text !== ""; text: other.modelData.why }
                    }
                    Push { look: panel.look; text: other.modelData.allowed ? "Do not let it" : "Let it"; onClicked: panel.power.tell(["allow", other.modelData.who, other.modelData.why, !other.modelData.allowed]) }
                }
            }
            Push { Layout.topMargin: panel.u * 0.3; look: panel.look; text: "Power settings"; onClicked: panel.power.settings("kcm_floppaos_power") }
        }
    }
}
