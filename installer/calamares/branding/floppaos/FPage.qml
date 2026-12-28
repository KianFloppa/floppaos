// SPDX-License-Identifier: GPL-3.0-or-later
// The frame of every page of ours in the installer: black, a large title, one line under it. Always paints its background: in Qt 6
// each page is a window of its own, which is white without it
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Rectangle {
    id: page
    property string title
    property string say
    default property alias content: body.data
    readonly property color ink: "#ffffff"
    readonly property color dim: "#a8a8b0"
    readonly property color accent: "#f58220"
    color: "#000000"

    ColumnLayout {
        anchors { fill: parent; leftMargin: 30; rightMargin: 34; topMargin: 26; bottomMargin: 14 }
        spacing: 6
        FText { visible: text !== ""; text: page.title; font.pixelSize: 28; font.bold: true }
        FText { visible: text !== ""; text: page.say; color: page.dim; font.pixelSize: 15 }
        ColumnLayout {
            id: body
            Layout.topMargin: page.title !== "" ? 18 : 0
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 12
        }
    }
}
