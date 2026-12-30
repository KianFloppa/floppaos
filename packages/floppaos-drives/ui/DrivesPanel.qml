// SPDX-License-Identifier: GPL-3.0-or-later
// What opens over the taskbar. Only Qt's own parts, so it can be looked at without KDE (test-panel.py)
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

Item {
    id: panel
    required property var drives        // drives.h
    required property Look look
    property bool open: true
    readonly property real u: look.u
    readonly property var s: drives.state ?? ({})
    implicitWidth: u * 23
    implicitHeight: u * 20

    Binding { target: panel.drives; property: "watch"; value: panel.open }
    Rows { id: rows }
    Connections { target: panel.drives; function onStateChanged() { rows.take(panel.s.items) } }
    Component.onCompleted: rows.take(s.items)

    QQC2.Label {
        visible: rows.list.count === 0
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: panel.u * 0.8 }
        wrapMode: Text.Wrap; color: panel.look.dim; font.pixelSize: panel.u * 0.76
        text: panel.s.ready === true ? "Nothing is plugged in. USB sticks, memory cards, discs and drives show up here." : "Waiting for the drive service"
    }
    Flickable {
        id: flick
        anchors { fill: parent; margins: panel.u * 0.8; rightMargin: panel.u * 0.15; topMargin: panel.u * 0.6; bottomMargin: panel.u * 0.3 }
        contentWidth: width; contentHeight: all.implicitHeight + panel.u * 0.4
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        QQC2.ScrollBar.vertical: QQC2.ScrollBar { policy: flick.contentHeight > flick.height ? QQC2.ScrollBar.AsNeeded : QQC2.ScrollBar.AlwaysOff }
        ColumnLayout {
            id: all
            width: flick.width - panel.u * 0.65
            spacing: panel.u * 0.4
            Repeater {
                model: rows.list
                Drive { required property string key; look: panel.look; one: rows.by[key] ?? ({}); onTold: what => panel.drives.tell(what) }
            }
        }
    }
}
