// SPDX-License-Identifier: GPL-3.0-or-later
// One network: icon, name, what is with it, buttons. A click on it opens what is below
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

Item {
    id: row
    required property Look look
    property var one: ({})              // from the core
    property string below
    property bool bad: false            // "below" is about something that is wrong
    property bool busy: false
    property bool opens: false
    property bool open: false
    property bool asks: false           // for its password
    property string wrong
    property string does                // the button
    property bool can: true
    default property alias more: inside.data
    signal pressed()
    signal given(string password)
    signal cancelled()
    signal grown()                      // something opened below it
    readonly property real u: look.u

    implicitHeight: all.implicitHeight
    Layout.fillWidth: true
    onAsksChanged: if (asks) { secret.begin(); grown() }
    onOpenChanged: if (open) grown()
    Component.onCompleted: if (asks) secret.begin()

    ColumnLayout {
        id: all
        width: parent.width
        spacing: 0
        RowLayout {
            Layout.fillWidth: true
            spacing: row.u * 0.45
            opacity: row.one.gone ? 0.45 : 1
            QQC2.AbstractButton {
                id: title
                Layout.fillWidth: true
                implicitHeight: row.u * 2.2
                padding: 0
                Accessible.name: row.one.name ?? ""
                Accessible.description: row.below
                onClicked: if (row.opens) row.open = !row.open; else if (row.can && row.does === "Connect") row.pressed()
                background: Rectangle { radius: row.u * 0.4; color: Qt.alpha(row.look.ink, title.down ? 0.12 : title.hovered ? 0.07 : 0); border.width: title.visualFocus ? 2 : 0; border.color: row.look.accent }
                contentItem: RowLayout {
                    spacing: row.u * 0.55
                    Item {
                        Layout.leftMargin: row.u * 0.2
                        Layout.preferredWidth: Math.round(row.u * 1.6); Layout.preferredHeight: Layout.preferredWidth
                        Signal { anchors.fill: parent; visible: !row.busy; look: row.look; kind: row.one.kind ?? "wifi"; strength: row.one.signal; secured: !!row.one.secured }
                        Spin { anchors.centerIn: parent; visible: row.busy; width: Math.round(row.u * 1.15); height: width; color: row.look.accent }
                    }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 0
                        QQC2.Label { Layout.fillWidth: true; text: row.one.name ?? ""; textFormat: Text.PlainText; elide: Text.ElideRight; color: row.look.ink; font.pixelSize: row.u * 0.8; font.weight: Font.DemiBold }
                        QQC2.Label { Layout.fillWidth: true; visible: text !== ""; text: row.below; textFormat: Text.PlainText; elide: Text.ElideRight; color: row.bad ? row.look.hot : row.look.dim; font.pixelSize: row.u * 0.68 }
                    }
                    Canvas {
                        visible: row.opens
                        Layout.rightMargin: row.u * 0.45
                        implicitWidth: row.u * 0.6; implicitHeight: row.u * 0.38
                        rotation: row.open ? 180 : 0
                        Behavior on rotation { NumberAnimation { duration: 120 } }
                        onPaint: { const c = getContext("2d"); c.reset(); c.strokeStyle = row.look.dim; c.lineWidth = Math.max(1.5, row.u * 0.09); c.beginPath(); c.moveTo(1, 1); c.lineTo(width / 2, height - 1.5); c.lineTo(width - 1, 1); c.stroke() }
                    }
                }
            }
            Push { visible: row.does !== "" && !row.asks; look: row.look; text: row.does; Accessible.name: `${row.does}: ${row.one.name ?? ""}`; enabled: row.can; onClicked: row.pressed() }
        }
        Item {
            Layout.fillWidth: true
            implicitHeight: row.asks ? secret.implicitHeight + row.u * 0.6 : 0
            visible: implicitHeight > 0
            clip: true
            Behavior on implicitHeight { NumberAnimation { duration: 130; easing.type: Easing.OutCubic } }
            Secret { id: secret; anchors { left: parent.left; right: parent.right; top: parent.top; topMargin: row.u * 0.2; leftMargin: row.u * 0.2 } visible: row.asks; look: row.look; wrong: row.wrong; onGiven: p => row.given(p); onCancelled: row.cancelled() }
        }
        Item {
            Layout.fillWidth: true
            implicitHeight: row.open && row.opens ? inside.implicitHeight + row.u * 0.6 : 0
            visible: implicitHeight > 0
            clip: true
            Behavior on implicitHeight { NumberAnimation { duration: 130; easing.type: Easing.OutCubic } }
            ColumnLayout { id: inside; anchors { left: parent.left; right: parent.right; top: parent.top; topMargin: row.u * 0.2; leftMargin: row.u * 0.2 } spacing: row.u * 0.5 }
        }
    }
}
