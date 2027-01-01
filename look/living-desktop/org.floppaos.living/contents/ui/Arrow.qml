// An arrow for Down and Up: as long as something comes through, one follows the other in its direction. It only moves for half a
// second after a new number, so it costs next to nothing. SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick

Item {
    id: arrow
    property bool up: false
    property real unit: 14
    property color color
    property bool busy: false           // something comes through
    property string text: ""            // the number next to it: a new one starts the movement
    property bool still: false
    width: unit * 0.8
    height: unit * 1.1
    clip: true
    opacity: busy || still ? 1 : 0.35
    Behavior on opacity { enabled: !arrow.still; NumberAnimation { duration: 400 } }
    onTextChanged: if (busy && !still) go.restart()

    component Shape: Item {
        width: arrow.width
        height: arrow.height
        rotation: arrow.up ? 180 : 0
        readonly property real thick: Math.max(1.5, arrow.unit / 8)
        Rectangle { x: (parent.width - width) / 2; y: parent.height * 0.12; width: parent.thick; height: parent.height * 0.7; radius: width / 2; color: arrow.color }
        Repeater {
            model: [-1, 1]
            Rectangle {
                required property int modelData
                width: parent.thick
                height: arrow.unit * 0.48
                radius: width / 2
                color: arrow.color
                x: (parent.width - width) / 2
                y: parent.height * 0.86 - height
                transformOrigin: Item.Bottom
                rotation: modelData * 45
            }
        }
    }
    property real at: 0                 // 0: in its place, 1: gone, and the next one is in its place
    Shape { y: (arrow.up ? -1 : 1) * arrow.at * arrow.height }
    Shape { y: (arrow.up ? -1 : 1) * (arrow.at - 1) * arrow.height; visible: arrow.at > 0 }
    NumberAnimation { id: go; target: arrow; property: "at"; from: 0; to: 1; duration: 520; easing.type: Easing.InOutCubic; onStopped: arrow.at = 0 }
}
