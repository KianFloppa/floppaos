// SPDX-License-Identifier: GPL-3.0-or-later
// A line to pull on: where in the song it is, and how loud
import QtQuick
import QtQuick.Controls as QQC2

Item {
    id: line
    required property Look look
    property real value: 0              // from outside
    property real most: 1
    property real step: most / 20       // one press of an arrow key
    property bool can: true             // only to look at when not
    property bool late: false           // tell it only when the hand is off: a song that jumps with every pixel sounds awful
    property string name
    property var says: null             // the words for a value; shown over the mouse
    signal moved(real to)
    // while somebody pulls, and a moment after, only the hand counts: the answer comes a little later
    property real hand: -1
    readonly property real shown: hand >= 0 ? hand : Math.max(0, Math.min(most, value))
    readonly property bool pulled: area.pressed

    implicitHeight: look.u * 1.1
    activeFocusOnTab: can
    Accessible.role: can ? Accessible.Slider : Accessible.ProgressBar
    Accessible.name: name
    Accessible.description: says ? says(shown) : ""

    function to(v) {
        hand = Math.max(0, Math.min(most, v))
        calm.restart()
        if (!late || !area.pressed) moved(hand)
    }
    Timer { id: calm; interval: 600; onTriggered: if (area.pressed) restart(); else line.hand = -1 }
    Keys.onLeftPressed: if (can) to(shown - step)
    Keys.onRightPressed: if (can) to(shown + step)

    Rectangle {
        id: track
        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter }
        height: Math.max(3, Math.round(line.look.u * (line.can && (area.containsMouse || area.pressed) ? 0.32 : 0.22)))
        radius: height / 2
        color: Qt.alpha(line.look.ink, 0.15)
        Rectangle {
            width: parent.width * (line.most > 0 ? line.shown / line.most : 0)
            height: parent.height
            radius: height / 2
            visible: width >= 1
            color: line.can ? line.look.accent : Qt.alpha(line.look.ink, 0.5)
        }
    }
    Rectangle {
        visible: line.can
        x: Math.max(0, Math.min(track.width - width, track.width * (line.most > 0 ? line.shown / line.most : 0) - width / 2))
        anchors.verticalCenter: parent.verticalCenter
        width: Math.round(line.look.u * (area.pressed ? 0.8 : 0.66)); height: width; radius: width / 2
        color: "white"
        border.color: line.activeFocus ? line.look.accent : Qt.rgba(0, 0, 0, 0.35)
        border.width: line.activeFocus ? 2 : 1
    }
    MouseArea {
        id: area
        anchors.fill: parent
        enabled: line.can
        hoverEnabled: true
        preventStealing: true
        function at(x) { return x / width * line.most }
        onPressed: m => { line.forceActiveFocus(Qt.MouseFocusReason); line.to(at(m.x)) }
        onPositionChanged: m => { if (pressed) line.to(at(m.x)) }
        onReleased: if (line.late) line.to(line.hand)
        onCanceled: line.hand = -1
        onWheel: w => line.to(line.shown + (w.angleDelta.y > 0 ? 1 : -1) * line.step)
    }
    Rectangle {
        visible: line.can && line.says !== null && (area.containsMouse || area.pressed)
        readonly property real at: area.pressed ? line.shown : Math.max(0, Math.min(line.most, area.at(area.mouseX)))
        x: Math.max(0, Math.min(line.width - width, line.width * at / line.most - width / 2))
        y: -height + line.look.u * 0.1
        width: words.implicitWidth + line.look.u * 0.6; height: words.implicitHeight + line.look.u * 0.25; radius: line.look.u * 0.25
        color: "#26262a"
        QQC2.Label { id: words; anchors.centerIn: parent; text: parent.visible ? line.says(parent.at) : ""; textFormat: Text.PlainText; color: line.look.ink; font.pixelSize: line.look.u * 0.66 }
    }
}
