// SPDX-License-Identifier: GPL-3.0-or-later
// All keyboard layouts, one click each
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

Item {
    id: panel
    required property var power
    required property Look look
    readonly property var s: power.state ?? ({})
    readonly property real u: look.u
    signal done()
    implicitWidth: u * 16
    implicitHeight: all.implicitHeight + u * 1.6
    ColumnLayout {
        id: all
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: panel.u * 0.8 }
        spacing: panel.u * 0.35
        QQC2.Label { text: "Keyboard layout"; color: panel.look.dim; font.pixelSize: panel.u * 0.72; font.weight: Font.DemiBold }
        Repeater {
            model: panel.s.layouts ?? []
            QQC2.AbstractButton {
                id: one
                required property int index
                required property var modelData
                readonly property bool on: panel.s.layout === index
                Layout.fillWidth: true
                implicitHeight: panel.u * 2
                text: modelData.name
                Accessible.checked: on
                onClicked: { panel.power.tell(["layout", index]); panel.done() }
                background: Rectangle { radius: panel.u * 0.4; color: one.on ? Qt.alpha(panel.look.accent, 0.2) : Qt.alpha(panel.look.ink, one.down ? 0.2 : one.hovered ? 0.13 : 0.06); border.width: one.on || one.visualFocus ? 1 : 0; border.color: panel.look.accent }
                contentItem: RowLayout {
                    spacing: panel.u * 0.5
                    QQC2.Label { Layout.leftMargin: panel.u * 0.55; Layout.preferredWidth: panel.u * 1.8; text: one.modelData.short; textFormat: Text.PlainText; color: panel.look.ink; font.pixelSize: panel.u * 0.78; font.weight: Font.DemiBold }
                    QQC2.Label { Layout.fillWidth: true; text: one.modelData.name; textFormat: Text.PlainText; elide: Text.ElideRight; color: panel.look.ink; font.pixelSize: panel.u * 0.78 }
                }
            }
        }
        Push { Layout.topMargin: panel.u * 0.3; look: panel.look; text: "Keyboard settings"; onClicked: { panel.power.settings("kcm_keyboard"); panel.done() } }
    }
}
