// SPDX-License-Identifier: GPL-3.0-or-later
// A few choices next to each other, one is chosen
import QtQuick
import QtQuick.Controls as QQC2

Flow {
    id: chips
    required property Look look
    property var list: []               // [{id, name, there}]
    property var now
    signal chosen(var id)
    spacing: look.u * 0.35
    Repeater {
        model: chips.list.length
        QQC2.AbstractButton {
            id: one
            required property int index
            readonly property var c: chips.list[index] ?? ({})
            readonly property bool on: c.id === chips.now
            visible: c.there !== false || on
            text: c.name ?? ""
            width: Math.min(implicitWidth, chips.width)
            leftPadding: chips.look.u * 0.65; rightPadding: leftPadding; topPadding: chips.look.u * 0.3; bottomPadding: topPadding
            Accessible.role: Accessible.RadioButton
            Accessible.checked: on
            onClicked: if (!on) chips.chosen(c.id)
            background: Rectangle {
                radius: chips.look.u * 0.4
                color: one.on ? Qt.alpha(chips.look.accent, 0.2) : Qt.alpha(chips.look.ink, one.down ? 0.18 : one.hovered ? 0.12 : 0.06)
                border.color: one.on || one.visualFocus ? chips.look.accent : Qt.alpha(chips.look.ink, 0.1)
            }
            contentItem: QQC2.Label { text: one.text; textFormat: Text.PlainText; elide: Text.ElideRight; color: one.on ? chips.look.ink : chips.look.dim; font.pixelSize: chips.look.u * 0.7 }
        }
    }
}
