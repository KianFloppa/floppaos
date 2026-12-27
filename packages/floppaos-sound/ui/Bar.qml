// SPDX-License-Identifier: GPL-3.0-or-later
// A slider for loudness. Over 100 % it gets red, and it holds on to 100 for a moment. Inside it shows how loud it is right now
import QtQuick

Item {
    id: bar
    required property Look look
    property real value: 0          // percent, from outside
    property real most: 100
    property real level: 0          // 0 to 1
    property bool off: false
    property string name
    signal moved(real to)
    // while somebody pulls it, and a moment after, only the hand counts: the answer of the sound system comes a little later
    readonly property real shown: hand >= 0 ? hand : value
    property real hand: -1

    implicitHeight: look.u * 1.3
    activeFocusOnTab: true
    Accessible.role: Accessible.Slider
    Accessible.name: name
    Accessible.description: Math.round(shown) + " %"

    function to(v) {
        v = Math.max(0, Math.min(most, Math.round(v)))
        if (v === hand) return
        hand = v
        moved(v)
        calm.restart()
    }
    onValueChanged: if (hand >= 0 && !area.pressed && Math.round(value) === Math.round(hand)) hand = -1
    Timer { id: calm; interval: 700; onTriggered: if (area.pressed) restart(); else bar.hand = -1 }
    Keys.onLeftPressed: to(shown - 5)
    Keys.onRightPressed: to(shown + 5)

    Rectangle {
        id: track
        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter }
        height: bar.look.u * 0.42
        radius: height / 2
        color: Qt.alpha(bar.look.ink, 0.13)
        readonly property real normal: width * Math.min(1, 100 / bar.most)
        Rectangle {
            width: Math.max(parent.height, Math.min(parent.width * bar.shown / bar.most, track.normal))
            height: parent.height
            radius: height / 2
            visible: bar.shown > 0
            color: bar.off ? Qt.alpha(bar.look.ink, 0.3) : bar.look.accent
        }
        Rectangle {     // what is over 100
            x: track.normal - (bar.most > 100 ? parent.height / 2 : 0)
            width: Math.max(0, track.width * bar.shown / bar.most - x)
            height: parent.height
            radius: height / 2
            visible: bar.shown > 100
            color: bar.off ? Qt.alpha(bar.look.ink, 0.3) : bar.look.hot
        }
        Rectangle {     // now
            width: track.width * Math.min(1, bar.shown / bar.most) * Math.min(1, Math.pow(bar.level, 0.4))
            height: parent.height
            radius: height / 2
            visible: !bar.off && bar.level > 0
            color: Qt.rgba(1, 1, 1, 0.38)
            Behavior on width { NumberAnimation { duration: 80 } }
        }
        Rectangle {     // here is 100
            visible: bar.most > 100
            x: track.normal - width / 2
            anchors.verticalCenter: parent.verticalCenter
            width: 2; height: parent.height * 2.1; radius: 1
            color: Qt.alpha(bar.look.ink, 0.45)
        }
    }
    Rectangle {
        x: Math.max(0, Math.min(track.width - width, track.width * bar.shown / bar.most - width / 2))
        anchors.verticalCenter: parent.verticalCenter
        width: bar.look.u * (area.pressed ? 1.05 : area.containsMouse ? 0.98 : 0.86); height: width; radius: width / 2
        color: "#ffffff"
        border.color: bar.activeFocus ? bar.look.accent : Qt.rgba(0, 0, 0, 0.35)
        border.width: bar.activeFocus ? 2 : 1
        Behavior on width { NumberAnimation { duration: 90 } }
    }
    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        preventStealing: true
        function at(x) {
            const edge = bar.look.u * 0.3    // the ends are easy to hit
            const v = (x - edge) / (width - 2 * edge) * bar.most
            return bar.most > 100 && Math.abs(v - 100) < 4 ? 100 : v
        }
        onPressed: m => { bar.forceActiveFocus(Qt.MouseFocusReason); bar.to(at(m.x)) }
        onPositionChanged: m => { if (pressed) bar.to(at(m.x)) }
        onDoubleClicked: bar.to(100)
        onWheel: w => bar.to(bar.shown + (w.angleDelta.y > 0 ? 1 : -1) * (w.modifiers & Qt.ShiftModifier ? 1 : 5))
    }
}
