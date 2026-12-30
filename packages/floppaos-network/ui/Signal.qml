// SPDX-License-Identifier: GPL-3.0-or-later
// What kind of network, how strong, and a lock when it has a password
import QtQuick

Item {
    id: sign
    required property Look look
    property string kind: "wifi"
    property var strength: null         // 0 to 100
    property bool secured: false
    readonly property int bars: strength === null || strength === undefined ? 4 : strength >= 75 ? 4 : strength >= 50 ? 3 : strength >= 25 ? 2 : 1

    Canvas {
        id: waves
        visible: sign.kind === "wifi"
        anchors.fill: parent
        readonly property var state_: [sign.bars, sign.secured, sign.look.ink, width]
        onState_Changed: requestPaint()
        onPaint: {
            const c = getContext("2d"), s = Math.min(width, height), x = width / 2, y = height / 2 + s * 0.3
            c.reset(); c.lineCap = "round"; c.lineWidth = s * 0.075
            const tone = on => Qt.alpha(sign.look.ink, on ? 1 : 0.25)
            c.fillStyle = tone(true); c.beginPath(); c.arc(x, y, s * 0.07, 0, Math.PI * 2); c.fill()
            for (let i = 1; i < 4; i++) { c.strokeStyle = tone(sign.bars > i); c.beginPath(); c.arc(x, y, s * 0.21 * i, -Math.PI * 0.75, -Math.PI * 0.25); c.stroke() }
            if (sign.secured) c.clearRect(lock.x - s * 0.06, lock.y - s * 0.03, width, height)   // room for the lock
        }
    }
    Loader {
        active: sign.kind !== "wifi"
        anchors.centerIn: parent
        width: parent.width * 0.8; height: width
        sourceComponent: sign.look.picture
        onLoaded: item.source = Qt.binding(() => sign.kind === "vpn" ? "network-vpn-symbolic" : sign.kind === "cable" ? "network-wired-symbolic" : "network-workgroup-symbolic")
    }
    Canvas {
        id: lock
        visible: sign.secured && sign.kind === "wifi"
        anchors { right: parent.right; bottom: parent.bottom; rightMargin: parent.width * 0.04; bottomMargin: parent.height * 0.14 }
        width: parent.width * 0.3; height: parent.height * 0.36
        readonly property color ink: sign.look.ink
        onInkChanged: requestPaint()
        onPaint: {
            const c = getContext("2d"), w = width, h = height
            c.reset(); c.fillStyle = ink; c.strokeStyle = ink; c.lineWidth = w * 0.17
            c.beginPath(); c.arc(w / 2, h * 0.36, w * 0.25, Math.PI, 0); c.lineTo(w * 0.75, h * 0.5); c.moveTo(w * 0.25, h * 0.36); c.lineTo(w * 0.25, h * 0.5); c.stroke()
            c.fillRect(w * 0.06, h * 0.45, w * 0.88, h * 0.53)
        }
    }
}
