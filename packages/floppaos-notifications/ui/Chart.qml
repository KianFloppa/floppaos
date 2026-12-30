// SPDX-License-Identifier: GPL-3.0-or-later
// How fast a job was from its start until now. Drawn only when a new number comes
import QtQuick
import QtQuick.Controls as QQC2

Item {
    id: chart
    required property Look look
    property var points: []
    property var words: v => v
    readonly property real most: Math.max(1, ...points)
    implicitHeight: look.u * 4.2
    onPointsChanged: if (visible) paper.requestPaint()
    onVisibleChanged: if (visible) paper.requestPaint()
    QQC2.Label { text: chart.words(chart.most); color: chart.look.dim; font.pixelSize: chart.look.u * 0.62 }
    Canvas {
        id: paper
        anchors { fill: parent; topMargin: chart.look.u * 0.95; bottomMargin: chart.look.u * 0.2 }
        onPaint: {
            const c = getContext("2d"), l = chart.points
            c.reset()
            if (l.length < 2) return
            const line = () => { c.beginPath(); l.forEach((v, i) => { const x = i * width / (l.length - 1), y = height - 1 - (height - 3) * v / chart.most; if (i) c.lineTo(x, y); else c.moveTo(x, y) }) }
            c.lineJoin = "round"
            line(); c.lineTo(width, height); c.lineTo(0, height); c.closePath(); c.fillStyle = Qt.alpha(chart.look.accent, 0.2); c.fill()
            line(); c.lineWidth = 2; c.strokeStyle = chart.look.accent; c.stroke()
        }
    }
}
