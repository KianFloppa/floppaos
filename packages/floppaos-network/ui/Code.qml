// SPDX-License-Identifier: GPL-3.0-or-later
// A QR code from lines of 0 and 1, black on white with the empty edge that cameras need
import QtQuick

Rectangle {
    id: code
    property var lines: []
    property real most: 200
    readonly property int count: lines.length + 8
    readonly property int dot: Math.max(2, Math.floor(most / count))
    implicitWidth: dot * count; implicitHeight: implicitWidth
    radius: dot * 1.5
    color: "white"
    Accessible.role: Accessible.Graphic
    Accessible.name: "QR code"
    Canvas {
        anchors.centerIn: parent
        width: code.dot * code.lines.length; height: width
        antialiasing: false
        readonly property var state_: [code.lines, code.dot]
        onState_Changed: requestPaint()
        onPaint: {
            const c = getContext("2d"), d = code.dot
            c.reset(); c.fillStyle = "black"
            code.lines.forEach((l, y) => { for (let x = 0; x < l.length; x++) if (l[x] === "1") c.fillRect(x * d, y * d, d, d) })
        }
    }
}
