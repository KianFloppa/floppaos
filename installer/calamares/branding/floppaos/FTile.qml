// SPDX-License-Identifier: GPL-3.0-or-later
// A large tile to tick. Several can be on at once
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

AbstractButton {
    id: tile
    property string picture
    property string say
    checkable: true
    Layout.fillWidth: true
    implicitHeight: inside.implicitHeight + 34
    Accessible.role: Accessible.CheckBox
    Accessible.name: text + ": " + say
    Accessible.checked: checked

    background: Rectangle {
        radius: 12
        color: tile.checked ? "#2a1a0c" : tile.hovered ? "#1a1a1e" : "#121215"
        border.width: tile.checked || tile.visualFocus ? 2 : 1
        border.color: tile.checked ? "#f58220" : tile.visualFocus ? "#ffffff" : "#2b2b31"
    }
    contentItem: Item {
        implicitHeight: inside.implicitHeight
        RowLayout {
            id: inside
            anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: 18 }
            spacing: 16
            Image { visible: tile.picture !== ""; source: visible ? "icons/" + tile.picture + ".svg" : ""; sourceSize: Qt.size(34, 34) }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2
                FText { text: tile.text; font.pixelSize: 16; font.bold: true }
                FText { visible: text !== ""; text: tile.say; color: "#b9b9c1"; font.pixelSize: 13 }
            }
            Rectangle {
                implicitWidth: 24; implicitHeight: 24; radius: 7
                color: tile.checked ? "#f58220" : "transparent"
                border.color: tile.checked ? "#f58220" : "#5a5a63"
                border.width: 2
                Label { anchors.centerIn: parent; visible: tile.checked; text: "\u2713"; color: "#000000"; font.pixelSize: 16; font.bold: true }
            }
        }
    }
}
