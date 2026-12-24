// Text whose digits roll to the next number, like on an old counter. SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Shapes

Row {
    id: digits
    property string text
    property color color: "white"
    property font font
    property real outline: 0        // over 0: only the outline of the digits, this wide
    property bool still: false      // no rolling (previews)

    Accessible.role: Accessible.StaticText
    Accessible.name: text

    TextMetrics {
        id: zero
        font: digits.font
        text: "0"
    }
    FontMetrics {
        id: line
        font: digits.font
    }

    component Glyph: Item {
        property string sign
        width: plain.implicitWidth
        height: line.height
        TextMetrics {
            id: exact
            font: digits.font
            text: digits.outline > 0 ? sign : ""
        }
        // Qt places the drawing itself, without the space around the sign
        Shape {
            visible: digits.outline > 0
            anchors.fill: parent
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                strokeColor: digits.color
                strokeWidth: digits.outline * 2
                fillColor: "transparent"
                joinStyle: ShapePath.RoundJoin
                PathText {
                    x: exact.tightBoundingRect.x
                    y: plain.baselineOffset + exact.tightBoundingRect.y
                    font: digits.font
                    text: exact.text
                }
            }
            ShapePath {     // covers the inner half and the lines inside the sign
                strokeColor: "transparent"
                strokeWidth: -1
                fillColor: "black"
                fillRule: ShapePath.WindingFill
                PathText {
                    x: exact.tightBoundingRect.x
                    y: plain.baselineOffset + exact.tightBoundingRect.y
                    font: digits.font
                    text: exact.text
                }
            }
        }
        Text {
            id: plain
            visible: digits.outline <= 0
            text: parent.sign
            font: digits.font
            color: digits.color
        }
    }

    Repeater {
        model: digits.text.length
        Item {
            id: cell
            required property int index
            readonly property string sign: digits.text.charAt(index)
            readonly property bool rolls: sign >= "0" && sign <= "9"
            width: rolls ? zero.advanceWidth : other.width
            height: line.height
            clip: rolls && roll.running

            Glyph {
                id: other
                visible: !cell.rolls
                sign: cell.rolls ? "" : cell.sign
            }
            Item {   // 0 to 9 below each other
                visible: cell.rolls
                y: cell.rolls ? -Number(cell.sign) * line.height : 0
                Behavior on y {
                    enabled: !digits.still
                    NumberAnimation {
                        id: roll
                        duration: 900
                        easing.type: Easing.OutBack
                        easing.overshoot: 0.8
                    }
                }
                Repeater {
                    model: cell.rolls ? 10 : 0
                    Glyph {
                        required property int index
                        y: index * line.height
                        sign: index
                        visible: roll.running || String(index) === cell.sign
                    }
                }
            }
        }
    }
}
