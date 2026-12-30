// SPDX-License-Identifier: GPL-3.0-or-later
// What time it is at the other places
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

ListView {
    id: list
    required property Look look
    readonly property real u: look.u
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    implicitHeight: contentHeight
    QQC2.ScrollBar.vertical: QQC2.ScrollBar { width: Math.round(list.u * 0.5); policy: list.contentHeight > list.height + 1 ? QQC2.ScrollBar.AsNeeded : QQC2.ScrollBar.AlwaysOff }
    component Words: QQC2.Label { textFormat: Text.PlainText; color: list.look.ink; font.pixelSize: list.u * 0.8; elide: Text.ElideRight }
    delegate: RowLayout {
        id: one
        required property var modelData
        width: ListView.view.width - (list.contentHeight > list.height + 1 ? list.u * 0.6 : 0)
        height: Math.round(list.u * 1.75)
        spacing: list.u * 0.5
        Accessible.role: Accessible.ListItem
        Accessible.name: `${modelData.name}: ${modelData.time}`
        Words { Layout.fillWidth: true; text: one.modelData.name; font.weight: one.modelData.now ? Font.DemiBold : Font.Normal }
        Words { text: one.modelData.later; color: list.look.dim; font.pixelSize: list.u * 0.68 }
        Words { text: one.modelData.time; font.weight: one.modelData.now ? Font.DemiBold : Font.Normal; font.features: ({ "tnum": 1 }) }
    }
}
