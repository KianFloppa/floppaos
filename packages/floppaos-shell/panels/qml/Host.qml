// SPDX-License-Identifier: GPL-3.0-or-later
// The frame of every panel: black, a thin edge, round corners. The colors are those the user chose
import QtQuick
import org.kde.kirigami as Kirigami

FocusScope {
    id: host
    default property Item panel
    property bool open: true
    property var conf: ({})
    signal done()
    readonly property real room: Math.round(Kirigami.Units.gridUnit * 0.5)
    readonly property real u: Kirigami.Units.gridUnit * 1.05
    readonly property color accent: Kirigami.Theme.highlightColor
    readonly property color ink: Kirigami.Theme.textColor
    readonly property color dim: Kirigami.Theme.disabledTextColor
    readonly property color hot: Kirigami.Theme.negativeTextColor
    readonly property Component picture: Component { Kirigami.Icon { fallback: "application-x-executable" } }
    Kirigami.Theme.inherit: false
    Kirigami.Theme.colorSet: Kirigami.Theme.Window
    implicitWidth: panel.implicitWidth + 2 * room
    implicitHeight: panel.implicitHeight + 2 * room
    Rectangle { anchors.fill: parent; radius: 10; color: "#0c0c0c"; border { width: 1; color: "#3a3a3a" } }
    Item { id: inside; anchors { fill: parent; margins: host.room } children: [host.panel] }
    Component.onCompleted: { panel.anchors.fill = inside; panel.focus = true }
}
