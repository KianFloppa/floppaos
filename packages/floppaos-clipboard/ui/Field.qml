// SPDX-License-Identifier: GPL-3.0-or-later
// A place to type, with an icon in front or a button at the end
import QtQuick
import QtQuick.Controls as QQC2

QQC2.TextField {
    id: field
    required property Look look
    property real before: look.u * 0.6
    property real after: look.u * 0.6
    implicitHeight: look.u * 2
    leftPadding: before; rightPadding: after; topPadding: 0; bottomPadding: 0
    verticalAlignment: TextInput.AlignVCenter
    color: look.ink
    placeholderTextColor: look.dim
    selectionColor: look.accent
    selectedTextColor: "white"
    font.pixelSize: look.u * 0.76
    background: Rectangle { radius: field.look.u * 0.4; color: Qt.alpha(field.look.ink, field.hovered ? 0.1 : 0.06); border.color: field.activeFocus ? field.look.accent : Qt.alpha(field.look.ink, 0.12) }
}
