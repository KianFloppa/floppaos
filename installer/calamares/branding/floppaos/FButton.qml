// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Controls

AbstractButton {
    id: button
    property bool main: false
    property bool quiet: false          // only words
    implicitWidth: Math.max(quiet ? 0 : 104, words.implicitWidth + 40)
    implicitHeight: 40
    opacity: enabled ? 1 : 0.35
    Accessible.role: Accessible.Button
    Accessible.name: text
    background: Rectangle {
        radius: 10
        color: button.main ? (button.down ? "#d96f16" : button.hovered ? "#ff9438" : "#f58220") : button.quiet && !button.hovered ? "transparent" : button.down ? "#35353c" : button.hovered ? "#2a2a30" : "#1b1b1f"
        border.color: button.visualFocus ? "#ffffff" : button.main || button.quiet ? "transparent" : "#36363d"
        border.width: button.visualFocus ? 2 : 1
    }
    contentItem: Label {
        id: words
        text: button.text
        color: button.main ? "#000000" : button.quiet ? "#a8a8b0" : "#ffffff"
        font.pixelSize: 15
        font.bold: button.main
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
    }
}
