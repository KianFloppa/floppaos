// SPDX-License-Identifier: GPL-3.0-or-later
// What Plasma puts around the icon of a panel in the tray. Elsewhere this opens a window of its own; here the tray has one for all of them, so
// it only holds the icon
import QtQuick

Item {
    id: around
    objectName: "org.kde.desktop-CompactApplet"
    anchors.fill: parent
    property Item compactRepresentation
    property Item fullRepresentation
    property Item plasmoidItem
    onCompactRepresentationChanged: {
        if (!compactRepresentation) return
        compactRepresentation.parent = around
        compactRepresentation.anchors.fill = around
        compactRepresentation.visible = true
    }
}
