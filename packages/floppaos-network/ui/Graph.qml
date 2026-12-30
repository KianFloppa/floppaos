// SPDX-License-Identifier: GPL-3.0-or-later
// The speed of the last minute. Drawn once a second, and only while it can be seen
import QtQuick
import QtQuick.Controls as QQC2

Item {
    id: graph
    required property Look look
    property var points: []             // [[down, up], ...], the newest last
    property var words: v => v
    readonly property real u: look.u
    // the lines at round numbers: 1, 2 or 5 and zeros
    readonly property real highest: {
        const most = Math.max(10000, ...points.map(p => Math.max(p[0], p[1])))
        const ten = Math.pow(10, Math.floor(Math.log10(most)))
        return [1, 2, 5, 10].find(n => n * ten >= most) * ten
    }
    implicitHeight: u * 6.6
    onPointsChanged: if (visible) paper.requestPaint()
    onVisibleChanged: if (visible) paper.requestPaint()

    Repeater {
        model: 3
        Item {
            required property int index
            y: paper.y + paper.height * index / 2
            width: graph.width
            Rectangle { x: paper.x; width: paper.width; height: 1; color: Qt.alpha(graph.look.ink, index === 2 ? 0.3 : 0.12) }
            QQC2.Label { width: paper.x - graph.u * 0.4; anchors.verticalCenter: parent.top; horizontalAlignment: Text.AlignRight; text: index === 2 ? "0" : graph.words(graph.highest * (2 - index) / 2); color: graph.look.dim; font.pixelSize: graph.u * 0.62 }
        }
    }
    Canvas {
        id: paper
        x: graph.u * 3.9; y: graph.u * 0.5
        width: graph.width - x; height: graph.height - y - graph.u * 1.5
        readonly property color accent: graph.look.accent
        onAccentChanged: requestPaint()
        onPaint: {
            const c = getContext("2d"), l = graph.points, step = width / 59
            c.reset()
            if (l.length < 2) return
            const line = n => { c.beginPath(); l.forEach((p, i) => { const x = width - (l.length - 1 - i) * step, y = height - 1 - (height - 2) * Math.min(1, p[n] / graph.highest); if (i) c.lineTo(x, y); else c.moveTo(x, y) }) }
            c.lineJoin = "round"
            line(0); c.lineTo(width, height); c.lineTo(width - (l.length - 1) * step, height); c.closePath(); c.fillStyle = Qt.alpha(accent, 0.25); c.fill()
            line(0); c.lineWidth = 2; c.strokeStyle = accent; c.stroke()
            line(1); c.lineWidth = 1.5; c.strokeStyle = graph.look.ink; c.stroke()
        }
    }
    Row {
        x: paper.x; anchors.bottom: parent.bottom
        spacing: graph.u
        Repeater {
            model: [["Download", graph.look.accent], ["Upload", graph.look.ink]]
            Row {
                required property var modelData
                spacing: graph.u * 0.3
                Rectangle { anchors.verticalCenter: parent.verticalCenter; width: graph.u * 0.6; height: 3; radius: 1.5; color: parent.modelData[1] }
                QQC2.Label { text: parent.modelData[0]; color: graph.look.dim; font.pixelSize: graph.u * 0.66 }
            }
        }
    }
}
