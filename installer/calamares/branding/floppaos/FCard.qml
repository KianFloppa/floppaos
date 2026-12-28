// SPDX-License-Identifier: GPL-3.0-or-later
// A box with a picture, a headline and a text
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Rectangle {
    id: card
    property string picture             // a file in icons/
    property string head
    property string say
    property color edge: "#2b2b31"
    property int format: Text.PlainText
    Layout.fillWidth: true
    implicitHeight: row.implicitHeight + 32
    radius: 12
    color: "#121215"
    border.color: edge

    RowLayout {
        id: row
        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: 18 }
        spacing: 18
        Image {
            visible: card.picture !== ""
            source: visible ? "icons/" + card.picture + ".svg" : ""
            sourceSize: Qt.size(34, 34)
            Layout.alignment: Qt.AlignVCenter
        }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 3
            FText { visible: text !== ""; text: card.head; font.pixelSize: 16; font.bold: true }
            FText { visible: text !== ""; text: card.say; color: "#b9b9c1"; textFormat: card.format; font.pixelSize: 14 }
        }
    }
}
