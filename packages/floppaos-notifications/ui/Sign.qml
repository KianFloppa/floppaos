// SPDX-License-Identifier: GPL-3.0-or-later
// The bell in the taskbar: how many are unread, how far the jobs are, silence
import QtQuick
import QtQuick.Controls as QQC2

Item {
    id: sign
    required property Look look
    property var s: ({})                // the state of the core
    property bool lit: false
    readonly property real size: Math.min(width, height)
    readonly property bool jobs: (s.jobs ?? 0) > 0
    readonly property bool quiet: s.valid === false || !!s.dnd?.on
    readonly property int unread: s.unread ?? 0

    Loader {
        id: bell
        anchors.centerIn: parent
        width: sign.size; height: width
        visible: !sign.jobs
        opacity: sign.lit ? 1 : 0.92
        sourceComponent: sign.look.picture
        onLoaded: item.source = Qt.binding(() => sign.quiet ? "notifications-disabled-symbolic" : sign.unread > 0 ? "notification-active-symbolic" : "notification-inactive-symbolic")
        rotation: 0
        transformOrigin: Item.Top
        SequentialAnimation {
            id: rings
            NumberAnimation { target: bell; property: "rotation"; to: 16; duration: 90 }
            NumberAnimation { target: bell; property: "rotation"; to: -16; duration: 160 }
            NumberAnimation { target: bell; property: "rotation"; to: 0; duration: 90 }
        }
    }
    onUnreadChanged: if (unread > 0 && !quiet && !jobs && visible) rings.restart()
    Canvas {
        id: ring
        anchors.centerIn: parent
        width: sign.size; height: width
        visible: sign.jobs
        readonly property int percent: sign.s.percent ?? 0
        onPercentChanged: requestPaint()
        onVisibleChanged: requestPaint()
        onPaint: {
            const c = getContext("2d"), w = Math.max(2, width * 0.12), r = width / 2 - w / 2
            c.reset(); c.lineWidth = w
            c.strokeStyle = Qt.alpha(sign.look.ink, 0.25); c.beginPath(); c.arc(width / 2, height / 2, r, 0, Math.PI * 2); c.stroke()
            c.strokeStyle = sign.look.accent; c.beginPath(); c.arc(width / 2, height / 2, r, -Math.PI / 2, Math.PI * (percent / 50 - 0.5)); c.stroke()
        }
    }
    QQC2.Label { anchors.centerIn: parent; visible: sign.jobs; text: Math.min(99, sign.s.jobs ?? 0); textFormat: Text.PlainText; color: sign.look.ink; font.pixelSize: sign.size * 0.5; font.weight: Font.DemiBold }
    Rectangle {
        visible: sign.unread > 0 && !sign.quiet && !sign.jobs
        anchors { right: bell.right; top: bell.top; rightMargin: -width * 0.25; topMargin: -height * 0.2 }
        height: Math.round(sign.size * 0.56); width: Math.max(height, number.implicitWidth + height * 0.5); radius: height / 2
        color: sign.look.accent
        QQC2.Label { id: number; anchors.centerIn: parent; text: Math.min(99, sign.unread); textFormat: Text.PlainText; color: "white"; font.pixelSize: parent.height * 0.74; font.weight: Font.Bold }
    }
}
