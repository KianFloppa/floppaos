// SPDX-License-Identifier: GPL-3.0-or-later
// The microphone in the taskbar: its body fills with the voice ("small"), or a bar next to it does ("wide"). Made of plain boxes that
// stay; only one of them changes its size, and only when that is a whole pixel
import QtQuick
import QtQuick.Window

Item {
    id: sign
    required property Look look
    property string mode: "small"   // "small", "wide", "off"
    property int voice: 0           // 0 to 100
    property int word: 0            // 4: too loud
    property bool muted: false
    property real size: 22          // of the microphone
    // the bar needs this much; with less room it is the small one
    readonly property real wideWidth: size * 2.9
    readonly property bool wide: mode === "wide" && width >= wideWidth - 1
    readonly property bool hot: word === 4 && !muted && mode !== "off"
    readonly property color line: hot ? look.hot : look.ink
    readonly property color full: hot ? look.hot : Qt.alpha(look.ink, 0.9)
    implicitWidth: mode === "wide" ? wideWidth : size
    implicitHeight: size

    // sharp edges, also at 125 % and 150 %
    readonly property real dots: Screen.devicePixelRatio || 1
    function px(v) { return Math.round(v * dots) / dots }
    readonly property real pen: Math.max(1, Math.round(size * dots / 20)) / dots

    Item {
        id: mic
        width: sign.px(sign.size); height: width
        x: sign.px(sign.wide ? sign.size * 0.12 : (sign.width - width) / 2)
        y: sign.px((sign.height - height) / 2)
        opacity: sign.muted ? 0.45 : 1
        readonly property real mid: sign.px(width / 2 - sign.pen / 2) + sign.pen / 2
        readonly property real half: sign.px(width * 0.2)

        Rectangle {         // the body
            id: body
            x: mic.mid - sign.pen / 2 - mic.half; y: sign.px(mic.height * 0.05)
            width: 2 * mic.half + sign.pen; height: sign.px(mic.height * 0.58)
            radius: width / 2
            color: "transparent"
            border { width: sign.pen; color: sign.line }
        }
        Item {              // what is in it: the lower part of a full one
            id: inside
            readonly property real gap: sign.pen + 1 / sign.dots
            readonly property real most: body.height - 2 * gap
            visible: sign.mode === "small" && !sign.muted && height > 0
            clip: true
            x: body.x + gap; width: body.width - 2 * gap
            height: sign.voice > 0 ? Math.max(sign.pen, sign.px(most * sign.voice / 100)) : 0
            y: body.y + body.height - gap - height
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: inside.most; radius: width / 2; color: sign.full }
        }
        Item {              // the holder: the lower half of a ring
            id: holder
            clip: true
            x: mic.mid - width / 2; y: sign.px(mic.height * 0.42)
            width: 2 * sign.px(mic.width * 0.35) + sign.pen; height: sign.px(mic.height * 0.39)
            Rectangle {
                anchors.bottom: parent.bottom
                width: parent.width; height: parent.height * 2
                radius: width / 2
                color: "transparent"
                border { width: sign.pen; color: sign.line }
            }
        }
        Rectangle { x: mic.mid - width / 2; y: holder.y + holder.height; width: sign.pen; height: foot.y - y; color: sign.line }
        Rectangle { id: foot; x: mic.mid - width / 2; y: sign.px(mic.height * 0.92); width: 2 * sign.px(mic.width * 0.17) + sign.pen; height: sign.pen; radius: height / 2; color: sign.line }
    }
    Rectangle {             // crossed out
        visible: sign.muted
        x: mic.x + (mic.width - width) / 2; y: mic.y + (mic.height - height) / 2
        width: mic.width * 1.12; height: sign.pen * 1.25
        radius: height / 2
        rotation: 45
        antialiasing: true
        color: sign.look.ink
    }

    Rectangle {
        id: track
        visible: sign.wide
        x: sign.px(sign.size * 1.24)
        anchors.verticalCenter: mic.verticalCenter
        width: sign.px(sign.size * 1.5); height: sign.px(sign.size * 0.22)
        radius: height / 2
        color: Qt.alpha(sign.look.ink, sign.muted ? 0.1 : 0.2)
        Rectangle {
            visible: sign.voice > 0 && !sign.muted
            width: Math.max(parent.height, sign.px(parent.width * sign.voice / 100)); height: parent.height
            radius: height / 2
            color: sign.full
        }
    }
}
