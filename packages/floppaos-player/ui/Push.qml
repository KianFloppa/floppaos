// SPDX-License-Identifier: GPL-3.0-or-later
// A button: an icon, words, or both
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Shapes

QQC2.AbstractButton {
    id: push
    required property Look look
    property bool on: false             // switched on, or chosen
    property string strong              // the one in the middle: "play" or "pause", dark on light. Drawn here: icons do not get dark everywhere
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
        radius: push.strong !== "" ? width / 2 : push.u * 0.4
        color: push.strong !== "" ? Qt.alpha(push.look.ink, push.down ? 0.75 : push.hovered ? 1 : 0.92) : push.on ? Qt.alpha(push.look.accent, push.down ? 0.4 : push.hovered ? 0.3 : 0.2) : Qt.alpha(push.look.ink, push.down ? 0.2 : push.hovered ? 0.13 : push.bare ? 0 : 0.06)
        border.width: push.visualFocus ? 2 : push.on ? 1 : 0
        border.color: push.look.accent
    }
    contentItem: Item {
        id: middle
        implicitWidth: inside.implicitWidth
        readonly property real k: push.side * 0.36
        readonly property color dark: push.look.ink.hslLightness > 0.5 ? "#0b0b0b" : "white"
        Repeater {
            model: push.strong === "pause" ? 2 : 0
            Rectangle { required property int index; width: Math.round(middle.k * 0.3); height: Math.round(middle.k); radius: width * 0.2; color: middle.dark; x: Math.round(middle.width / 2 + middle.k * (index ? 0.13 : -0.43)); y: Math.round((middle.height - height) / 2) }
        }
        Shape {
            visible: push.strong === "play"
            x: middle.width / 2 - middle.k * 0.36; y: (middle.height - middle.k) / 2
            preferredRendererType: Shape.CurveRenderer
            ShapePath { strokeColor: middle.dark; strokeWidth: middle.k * 0.1; joinStyle: ShapePath.RoundJoin; fillColor: middle.dark; startX: 0; startY: 0; PathLine { x: middle.k * 0.86; y: middle.k / 2 } PathLine { x: 0; y: middle.k } PathLine { x: 0; y: 0 } }
        }
        Row {
            id: inside
            anchors.centerIn: parent
            spacing: push.u * 0.4
            Loader {
                active: push.icon_ !== ""
                visible: active
                anchors.verticalCenter: parent.verticalCenter
                width: Math.round(push.bare ? push.side * 0.56 : push.u * 0.95); height: width
                sourceComponent: push.look.picture
                onLoaded: item.source = Qt.binding(() => push.icon_)
            }
            QQC2.Label { visible: !push.bare && text !== ""; anchors.verticalCenter: parent.verticalCenter; width: Math.min(implicitWidth, push.u * 9); text: push.text; textFormat: Text.PlainText; elide: Text.ElideRight; color: push.look.ink; font.pixelSize: push.u * 0.72 }
        }
    }
    QQC2.ToolTip.visible: bare && hovered; QQC2.ToolTip.delay: 600; QQC2.ToolTip.text: text
}
