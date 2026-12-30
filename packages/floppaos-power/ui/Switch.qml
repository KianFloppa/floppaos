// SPDX-License-Identifier: GPL-3.0-or-later
// Words and a switch
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

QQC2.AbstractButton {
    id: flip
    required property Look look
    property bool on: false             // from outside
    property string below
    signal flipped(bool to)
    // turned at once; the answer comes a little later
    property var want: undefined
    readonly property bool shown: want ?? on
    readonly property real u: look.u
    onOnChanged: want = undefined
    Timer { id: calm; interval: 4000; onTriggered: flip.want = undefined }
    onClicked: { const to = !shown; want = to; calm.restart(); flipped(to) }
    Layout.fillWidth: true
    implicitHeight: Math.max(u * 2.1, words.implicitHeight + u * 0.5)
    leftPadding: u * 0.55; rightPadding: leftPadding
    Accessible.role: Accessible.CheckBox
    Accessible.name: text
    Accessible.checked: shown
    background: Rectangle { radius: flip.u * 0.4; color: Qt.alpha(flip.look.ink, flip.down ? 0.2 : flip.hovered ? 0.13 : 0.06); border.width: flip.visualFocus ? 2 : 0; border.color: flip.look.accent }
    contentItem: RowLayout {
        spacing: flip.u * 0.5
        ColumnLayout {
            id: words
            Layout.fillWidth: true
            spacing: 0
            QQC2.Label { Layout.fillWidth: true; text: flip.text; textFormat: Text.PlainText; elide: Text.ElideRight; color: flip.look.ink; font.pixelSize: flip.u * 0.78 }
            QQC2.Label { Layout.fillWidth: true; visible: text !== ""; text: flip.below; textFormat: Text.PlainText; wrapMode: Text.Wrap; color: flip.look.dim; font.pixelSize: flip.u * 0.66 }
        }
        Rectangle {
            implicitWidth: flip.u * 1.75; implicitHeight: flip.u * 0.98; radius: height / 2
            color: flip.shown ? flip.look.accent : Qt.alpha(flip.look.ink, 0.18)
            Rectangle { y: flip.u * 0.12; x: flip.shown ? parent.width - width - y : y; width: flip.u * 0.74; height: width; radius: width / 2; color: "white"; Behavior on x { NumberAnimation { duration: 110 } } }
        }
    }
}
