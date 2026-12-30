// SPDX-License-Identifier: GPL-3.0-or-later
// A button: an icon, words, or both
import QtQuick
import QtQuick.Controls as QQC2

QQC2.AbstractButton {
    id: push
    required property Look look
    property bool on: false             // switched on, or chosen
    property bool strong: false         // the one in the middle: play
    property string icon_
    property bool bare: false           // the words are only for the tooltip
    property real side: look.u * 1.7
    readonly property real u: look.u
    implicitWidth: bare ? side : Math.ceil(inside.implicitWidth) + leftPadding + rightPadding
    implicitHeight: side
    leftPadding: bare ? 0 : u * 0.55; rightPadding: leftPadding; topPadding: 0; bottomPadding: 0
    opacity: enabled ? 1 : 0.3
    Accessible.name: text
    background: Rectangle {
        radius: push.strong ? width / 2 : push.u * 0.4
        color: push.strong ? Qt.alpha(push.look.ink, push.down ? 0.75 : push.hovered ? 1 : 0.92) : push.on ? Qt.alpha(push.look.accent, push.down ? 0.4 : push.hovered ? 0.3 : 0.2) : Qt.alpha(push.look.ink, push.down ? 0.2 : push.hovered ? 0.13 : push.bare ? 0 : 0.06)
        border.width: push.visualFocus ? 2 : push.on ? 1 : 0
        border.color: push.look.accent
    }
    contentItem: Item {
        implicitWidth: inside.implicitWidth
        Row {
            id: inside
            anchors.centerIn: parent
            spacing: push.u * 0.4
            Loader {
                active: push.icon_ !== ""
                visible: active
                anchors.verticalCenter: parent.verticalCenter
                width: Math.round(push.bare ? push.side * 0.56 : push.u * 0.95); height: width
                sourceComponent: push.strong ? push.look.darkPicture : push.look.picture
                onLoaded: item.source = Qt.binding(() => push.icon_)
            }
            QQC2.Label { visible: !push.bare && text !== ""; anchors.verticalCenter: parent.verticalCenter; width: Math.min(implicitWidth, push.u * 9); text: push.text; textFormat: Text.PlainText; elide: Text.ElideRight; color: push.look.ink; font.pixelSize: push.u * 0.72 }
        }
    }
    QQC2.ToolTip.visible: bare && hovered; QQC2.ToolTip.delay: 600; QQC2.ToolTip.text: text
}
