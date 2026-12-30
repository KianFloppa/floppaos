// SPDX-License-Identifier: GPL-3.0-or-later
// What is behind the arrow
import QtQuick
import QtQuick.Controls as QQC2

Item {
    id: behind
    required property Look look
    property alias model: grid.model
    property alias delegate: grid.delegate      // a Cell in it
    readonly property int count: grid.count
    readonly property int columns: Math.max(1, Math.floor(width / (look.u * 9)))

    GridView {
        id: grid
        anchors { fill: parent; margins: behind.look.u * 0.5; rightMargin: behind.look.u * 0.15 }
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        cellWidth: Math.floor((width - behind.look.u * 0.4) / behind.columns)
        cellHeight: Math.round(behind.look.u * 2.6)
        keyNavigationEnabled: true
        QQC2.ScrollBar.vertical: QQC2.ScrollBar { policy: grid.contentHeight > grid.height ? QQC2.ScrollBar.AsNeeded : QQC2.ScrollBar.AlwaysOff }
    }
    QQC2.Label {
        visible: grid.count === 0
        anchors.centerIn: parent
        text: "Nothing is hidden"
        color: behind.look.dim; font.pixelSize: behind.look.u * 0.76
    }
}
