// SPDX-License-Identifier: GPL-3.0-or-later
// A small button with an icon
import QtQuick
import QtQuick.Controls as QQC2

QQC2.AbstractButton {
    id: button
    required property Look look
    property string sign
    property bool on: false
    implicitWidth: look.u * 1.5
    implicitHeight: look.u * 1.5
    padding: 0
    opacity: enabled ? 1 : 0.35
    Accessible.name: text
    background: Rectangle { radius: button.look.u * 0.3; color: Qt.alpha(button.look.ink, button.down ? 0.24 : button.hovered ? 0.16 : 0); border.width: button.visualFocus ? 2 : 0; border.color: button.look.accent }
    contentItem: Item {
        Loader { anchors.centerIn: parent; width: Math.round(button.look.u * 0.9); height: width; sourceComponent: button.look.picture; onLoaded: item.source = Qt.binding(() => button.sign) }
    }
}
