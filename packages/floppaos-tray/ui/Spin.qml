// SPDX-License-Identifier: GPL-3.0-or-later
// Something is going on: a part of a circle that turns
import QtQuick

Canvas {
    id: spin
    property color color: "white"
    implicitWidth: 16; implicitHeight: implicitWidth
    onColorChanged: requestPaint()
    onPaint: {
        const c = getContext("2d"), w = Math.max(1.5, width * 0.13)
        c.reset(); c.lineWidth = w; c.lineCap = "round"
        c.strokeStyle = Qt.alpha(color, 0.2); c.beginPath(); c.arc(width / 2, height / 2, width / 2 - w, 0, Math.PI * 2); c.stroke()
        c.strokeStyle = color; c.beginPath(); c.arc(width / 2, height / 2, width / 2 - w, 0, Math.PI * 0.6); c.stroke()
    }
    RotationAnimator on rotation { running: spin.visible; from: 0; to: 360; duration: 900; loops: Animation.Infinite }
}
