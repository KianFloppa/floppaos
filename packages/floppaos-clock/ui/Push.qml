// SPDX-License-Identifier: GPL-3.0-or-later
// A button: words, or an icon
import QtQuick
import QtQuick.Controls as QQC2

QQC2.AbstractButton {
    id: push
    focusPolicy: Qt.TabFocus            // a click leaves the keyboard with the calendar
    required property Look look
    property bool main: false           // the one that is meant
    property string icon_
    readonly property real u: look.u
    readonly property bool bare: icon_ !== ""
    implicitWidth: bare ? implicitHeight : Math.ceil(words.implicitWidth) + leftPadding + rightPadding
    implicitHeight: u * 1.6
    leftPadding: bare ? 0 : u * 0.65; rightPadding: leftPadding; topPadding: 0; bottomPadding: 0
    opacity: enabled ? 1 : 0.4
    Accessible.name: text
    background: Rectangle { radius: push.u * 0.4; color: push.main ? Qt.alpha(push.look.accent, push.down ? 0.4 : push.hovered ? 0.3 : 0.2) : Qt.alpha(push.look.ink, push.down ? 0.2 : push.hovered ? 0.13 : 0.06); border.width: push.visualFocus ? 2 : push.main ? 1 : 0; border.color: push.look.accent }
    contentItem: Item {
        QQC2.Label { id: words; visible: !push.bare; anchors.centerIn: parent; width: Math.min(implicitWidth, parent.width); text: push.text; textFormat: Text.PlainText; elide: Text.ElideRight; color: push.look.ink; font.pixelSize: push.u * 0.74 }
        Loader { active: push.bare; anchors.centerIn: parent; width: Math.round(push.u * 0.95); height: width; sourceComponent: push.look.picture; onLoaded: item.source = Qt.binding(() => push.icon_) }
    }
    QQC2.ToolTip.visible: bare && hovered; QQC2.ToolTip.delay: 600; QQC2.ToolTip.text: text
}
