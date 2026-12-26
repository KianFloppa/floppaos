// The PC's numbers, as a list with thin bars or as one row. SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick

Flow {
    id: numbers
    property var list: []           // [{label, text, part, color, arrow: "up" | "down", busy}]
    property bool bars: true
    property real unit: 14          // size of the letters
    property real columnWidth: unit * 10
    property color accent
    property color ink
    property color dim
    property bool still: false
    property string family
    // everything next to each other
    readonly property real rowWidth: {
        let all = 0
        for (const c of children) all += c.width > 0 ? c.width + spacing : 0
        return Math.max(1, all - spacing + 1)
    }

    Repeater {
        model: numbers.list.length
        Item {
            id: number
            required property int index
            readonly property var it: numbers.list[index] ?? ({ label: "", text: "", part: 0 })
            width: numbers.bars ? numbers.columnWidth : label.width + value.width + numbers.unit * (number.it.arrow ? 1.7 : 0.5)
            height: Math.round(label.height + (numbers.bars ? numbers.unit * 0.65 : 0))
            Text {
                id: label
                text: number.it.label
                color: numbers.dim
                font.family: numbers.family
                font.pixelSize: numbers.unit
            }
            Loader {
                active: !!number.it.arrow
                anchors { left: label.right; leftMargin: numbers.unit * 0.35; verticalCenter: label.verticalCenter }
                sourceComponent: Arrow {
                    up: number.it.arrow === "up"
                    unit: numbers.unit
                    color: number.it.color ?? numbers.accent
                    busy: number.it.busy === true
                    text: number.it.text
                    still: numbers.still
                }
            }
            Digits {
                id: value
                anchors.right: parent.right
                text: number.it.text
                color: numbers.ink
                font.family: numbers.family
                font.pixelSize: numbers.unit
                font.features: ({ "tnum": 1 })
                still: numbers.still
            }
            Rectangle {
                visible: numbers.bars
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                height: Math.max(1, Math.round(numbers.unit / 14))
                color: Qt.alpha(numbers.dim, 0.3)
                Rectangle {
                    height: parent.height
                    width: parent.width * Math.max(0, Math.min(1, number.it.part || 0))
                    color: number.it.color ?? numbers.accent
                    Behavior on width {
                        enabled: !numbers.still
                        NumberAnimation { duration: 1200; easing.type: Easing.OutCubic }
                    }
                }
            }
        }
    }
}
