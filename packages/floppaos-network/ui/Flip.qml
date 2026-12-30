// SPDX-License-Identifier: GPL-3.0-or-later
// An icon and a switch
import QtQuick
import QtQuick.Controls as QQC2

QQC2.AbstractButton {
    id: flip
    required property Look look
    property bool on: false             // from outside
    property string icon_
    property string say                 // what a click does
    signal flipped(bool to)
    // turned at once; what the network says comes a little later
    property var want: undefined
    readonly property bool shown: want ?? on
    readonly property real u: look.u
    onOnChanged: want = undefined
    Timer { id: calm; interval: 6000; onTriggered: flip.want = undefined }
    onClicked: { const to = !shown; want = to; calm.restart(); flipped(to) }

    implicitWidth: u * 3.45; implicitHeight: u * 2
    opacity: enabled ? 1 : 0.4
    Accessible.role: Accessible.CheckBox
    Accessible.name: text
    Accessible.checked: shown
    background: Rectangle { radius: flip.u * 0.4; color: Qt.alpha(flip.look.ink, flip.down ? 0.2 : flip.hovered ? 0.13 : 0.06); border.width: flip.visualFocus ? 2 : 0; border.color: flip.look.accent }
    contentItem: Item {
        Loader {
            anchors { left: parent.left; leftMargin: flip.u * 0.4; verticalCenter: parent.verticalCenter }
            width: Math.round(flip.u * 0.95); height: width
            sourceComponent: flip.look.picture
            opacity: flip.shown ? 1 : 0.7
            onLoaded: item.source = Qt.binding(() => flip.icon_)
        }
        Rectangle {
            anchors { right: parent.right; rightMargin: flip.u * 0.4; verticalCenter: parent.verticalCenter }
            width: flip.u * 1.55; height: flip.u * 0.87; radius: height / 2
            color: flip.shown ? flip.look.accent : Qt.alpha(flip.look.ink, 0.18)
            Rectangle { y: flip.u * 0.11; x: flip.shown ? parent.width - width - y : y; width: flip.u * 0.65; height: width; radius: width / 2; color: "white"; Behavior on x { NumberAnimation { duration: 110 } } }
        }
    }
    QQC2.ToolTip.visible: hovered; QQC2.ToolTip.delay: 600; QQC2.ToolTip.text: say
}
