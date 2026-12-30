// SPDX-License-Identifier: GPL-3.0-or-later
// What can be done with a widget while the desktop is changed: its size at the edges, its settings, take it away
import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.plasma.components as Components
import org.kde.plasma.private.containmentlayoutmanager as Widgets

Widgets.ConfigOverlayWithHandles {
    id: edit
    readonly property var applet: itemContainer.applet
    Rectangle {
        anchors.verticalCenter: parent.verticalCenter
        x: edit.rightAvailableSpace > width + 8 ? parent.width + 6 : edit.leftAvailableSpace > width + 8 ? -width - 6 : parent.width - width - 6
        width: all.implicitWidth + 8; height: all.implicitHeight + 8; radius: 8
        color: "#101010"; border.width: 1; border.color: "#3a3a3a"
        ColumnLayout {
            id: all
            anchors.centerIn: parent
            spacing: 2
            component Tool: Components.ToolButton {
                property var act: null
                visible: !!act && act.enabled
                display: Components.AbstractButton.IconOnly
                text: act?.text.replace("&", "") ?? ""
                onClicked: act.trigger()
                Components.ToolTip { text: parent.text }
            }
            Tool { icon.name: "configure"; act: edit.applet?.plasmoid.hasConfigurationInterface ? edit.applet.plasmoid.internalAction("configure") : null }
            Tool { icon.name: "edit-delete-remove"; act: edit.applet?.plasmoid.internalAction("remove") ?? null }
        }
    }
}
