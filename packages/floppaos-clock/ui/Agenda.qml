// SPDX-License-Identifier: GPL-3.0-or-later
// What is on the chosen day
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

ListView {
    id: list
    required property Look look
    property var events: []             // {title, text, color, from, to}
    property string nothing
    readonly property real u: look.u
    model: events
    clip: true
    spacing: u * 0.35
    boundsBehavior: Flickable.StopAtBounds
    activeFocusOnTab: count > 0
    keyNavigationEnabled: true
    QQC2.ScrollBar.vertical: QQC2.ScrollBar { width: Math.round(list.u * 0.5); policy: list.contentHeight > list.height + 1 ? QQC2.ScrollBar.AsNeeded : QQC2.ScrollBar.AlwaysOff }
    component Words: QQC2.Label { textFormat: Text.PlainText; color: list.look.ink; font.pixelSize: list.u * 0.78; wrapMode: Text.Wrap }
    delegate: Rectangle {
        id: one
        required property var modelData
        required property int index
        width: ListView.view.width - (list.contentHeight > list.height + 1 ? list.u * 0.6 : 0)
        implicitHeight: inside.implicitHeight + list.u * 0.7
        radius: list.u * 0.4
        color: Qt.alpha(list.look.ink, 0.05)
        border.width: list.activeFocus && list.currentIndex === index ? 2 : 0
        border.color: list.look.accent
        Accessible.role: Accessible.ListItem
        Accessible.name: modelData.title
        Accessible.description: [modelData.from, modelData.to, modelData.text].filter(t => t).join(" ")
        Rectangle { id: strip; x: list.u * 0.35; anchors.verticalCenter: parent.verticalCenter; width: Math.max(3, list.u * 0.18); height: parent.height - list.u * 0.7; radius: width / 2; color: one.modelData.color || list.look.accent }
        ColumnLayout {
            id: inside
            anchors { left: strip.right; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: list.u * 0.45; rightMargin: list.u * 0.4 }
            spacing: 0
            Words { visible: text !== ""; text: one.modelData.from + (one.modelData.to ? " \u2013 " + one.modelData.to : ""); color: list.look.dim; font.pixelSize: list.u * 0.68 }
            TextEdit { Layout.fillWidth: true; readOnly: true; selectByMouse: true; text: one.modelData.title ?? ""; textFormat: TextEdit.PlainText; wrapMode: TextEdit.Wrap; color: list.look.ink; selectionColor: list.look.accent; font.family: about.font.family; font.pixelSize: list.u * 0.8; font.weight: Font.DemiBold }
            // may have links in it
            Words { id: about; Layout.fillWidth: true; visible: text !== ""; text: one.modelData.text ?? ""; textFormat: Text.StyledText; color: list.look.dim; linkColor: list.look.accent; font.pixelSize: list.u * 0.7; onLinkActivated: l => { if (/^(https?|mailto):/i.test(l)) Qt.openUrlExternally(l) }
                HoverHandler { cursorShape: about.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor } }
        }
    }
    Words { visible: list.count === 0; width: parent.width - list.u; y: list.u * 0.3; text: list.nothing; color: list.look.dim }
}
