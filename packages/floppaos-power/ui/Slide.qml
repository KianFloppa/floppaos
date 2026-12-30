// SPDX-License-Identifier: GPL-3.0-or-later
// A slider with its number, from 0 to "most"
import QtQuick
import QtQuick.Controls as QQC2

QQC2.Slider {
    id: slide
    required property Look look
    property real now: 0                // from outside
    property int most: 100
    property int least: 0
    signal wanted(int to)
    readonly property real u: look.u
    // while it is held, and for a moment after it, the finger is right and not the monitor: that one answers late
    property bool mine: false
    onNowChanged: if (!pressed && !mine) value = now
    Component.onCompleted: value = now
    onMoved: { mine = true; calm.restart(); wanted(Math.round(value)) }
    Timer { id: calm; interval: 1500; onTriggered: if (slide.pressed) restart(); else { slide.mine = false; slide.value = slide.now } }
    from: least; to: most; stepSize: 1
    wheelEnabled: true
    implicitHeight: u * 1.4
    padding: 0
    background: Rectangle {
        y: (slide.height - height) / 2
        width: slide.width; height: Math.round(slide.u * 0.28); radius: height / 2
        color: Qt.alpha(slide.look.ink, 0.14)
        Rectangle { width: slide.handle.x + slide.handle.width / 2; height: parent.height; radius: parent.radius; color: slide.look.accent }
    }
    handle: Rectangle {
        x: slide.visualPosition * (slide.width - width); y: (slide.height - height) / 2
        width: Math.round(slide.u * 0.95); height: width; radius: width / 2
        color: slide.look.ink
        border.width: slide.visualFocus ? 3 : 0; border.color: slide.look.accent
        scale: slide.pressed ? 1.15 : slide.hovered ? 1.08 : 1
    }
}
