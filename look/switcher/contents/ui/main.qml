// SPDX-FileCopyrightText: 2020 Chris Holland <zrenfire@gmail.com>, 2023 Nate Graham <nate@kde.org>, 2026 KianFloppa
// SPDX-License-Identifier: GPL-2.0-or-later
// Alt+Tab of FloppaOS, made after KWin's thumbnail_grid. Like Windows 11: big pictures, icon and title above each, all of
// them on the screen at once however many are open. Plain rectangles instead of pictures from the theme, so there is less to load when it opens.
import QtQuick
import org.kde.plasma.core as PlasmaCore
import org.kde.kwin as KWin
import org.kde.kirigami as Kirigami

KWin.TabBoxSwitcher {
    id: tabBox

    Instantiator {
        active: tabBox.visible
        delegate: PlasmaCore.Dialog {
            location: PlasmaCore.Types.Floating
            backgroundHints: PlasmaCore.Dialog.NoBackground
            visible: true
            flags: Qt.ToolTip | Qt.X11BypassWindowManagerHint
            x: tabBox.screenGeometry.x + (tabBox.screenGeometry.width - box.width) / 2
            y: tabBox.screenGeometry.y + (tabBox.screenGeometry.height - box.height) / 2

            mainItem: Rectangle {
                id: box
                readonly property real u: Kirigami.Units.gridUnit
                readonly property real most: tabBox.screenGeometry.width * 0.86
                readonly property real highest: tabBox.screenGeometry.height * 0.8
                readonly property int count: list.count
                // smaller pictures for many windows: until all of them fit on the screen
                readonly property real pictureHeight: {
                    const shape = tabBox.screenGeometry.width / tabBox.screenGeometry.height
                    let h = tabBox.screenGeometry.height * 0.2
                    for (; h > u * 4; h *= 0.9) {
                        const row = Math.max(1, Math.floor((most - 2 * u) / (h * shape + u * 1.6)))
                        if (Math.ceil(count / row) * (h + u * 3.6) + 2 * u <= highest) break
                    }
                    return Math.round(h)
                }
                readonly property real pictureWidth: Math.round(pictureHeight * tabBox.screenGeometry.width / tabBox.screenGeometry.height)
                readonly property real cellWidth: Math.ceil(pictureWidth + u * 1.6)
                readonly property real cellHeight: Math.ceil(pictureHeight + u * 3.6)
                readonly property int columns: Math.max(1, Math.min(count, Math.floor((most - 2 * u) / cellWidth)))

                width: Math.ceil(Math.max(columns * cellWidth, u * 16) + u * 1.6) + 1      // 1: rounding must not cost a column
                height: Math.max(1, Math.ceil(count / columns)) * cellHeight + Math.ceil(u * 1.6) + 1
                radius: u * 0.8
                color: "#121214"
                border.color: "#33ffffff"
                border.width: 1
                focus: true

                GridView {
                    id: list
                    anchors.fill: parent
                    anchors.margins: box.u * 0.8
                    focus: true
                    interactive: false
                    model: tabBox.model
                    currentIndex: tabBox.currentIndex
                    cellWidth: box.cellWidth
                    cellHeight: box.cellHeight
                    keyNavigationWraps: true
                    highlightFollowsCurrentItem: false
                    onCurrentIndexChanged: tabBox.currentIndex = currentIndex

                    delegate: MouseArea {
                        id: one
                        required property int index
                        required property var model
                        readonly property bool now: GridView.isCurrentItem
                        width: list.cellWidth
                        height: list.cellHeight
                        hoverEnabled: true
                        acceptedButtons: Qt.LeftButton | Qt.MiddleButton
                        Accessible.name: model.caption
                        Accessible.role: Accessible.ListItem
                        onClicked: e => { if (e.button === Qt.MiddleButton) { if (model.closeable) tabBox.model.close(index) } else tabBox.model.activate(index) }

                        Rectangle {
                            anchors.fill: parent
                            anchors.margins: box.u * 0.2
                            radius: box.u * 0.5
                            color: one.now ? "#2affffff" : one.containsMouse || shut.containsMouse ? "#14ffffff" : "transparent"
                            border.color: one.now ? "#ff9a2e" : "transparent"
                            border.width: 2
                        }
                        Kirigami.Icon {
                            id: icon
                            x: box.u * 0.8; y: box.u * 0.75
                            width: box.u * 1.3; height: width
                            source: one.model.icon
                        }
                        Text {
                            anchors { left: icon.right; leftMargin: box.u * 0.5; right: shut.left; rightMargin: box.u * 0.3; verticalCenter: icon.verticalCenter }
                            text: one.model.caption
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: "#f2f2f5"
                            font: Kirigami.Theme.defaultFont
                        }
                        MouseArea {
                            id: shut
                            anchors { right: parent.right; rightMargin: box.u * 0.6; verticalCenter: icon.verticalCenter }
                            width: box.u * 1.5; height: width
                            hoverEnabled: true
                            visible: one.model.closeable && (one.now || one.containsMouse || containsMouse)
                            onClicked: tabBox.model.close(one.index)
                            Rectangle { anchors.fill: parent; radius: box.u * 0.3; color: shut.containsMouse ? "#c42b1c" : "transparent" }
                            Kirigami.Icon { anchors.centerIn: parent; width: box.u * 0.9; height: width; source: "window-close-symbolic"; color: "#f2f2f5"; isMask: true }
                        }
                        Item {
                            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: box.u * 0.8 }
                            height: box.pictureHeight
                            KWin.WindowThumbnail { anchors.fill: parent; wId: one.model.windowId }
                        }
                    }
                }
                Text {
                    anchors.centerIn: parent
                    visible: list.count === 0
                    text: "No open windows"
                    color: "#b8b8c0"
                    font: Kirigami.Theme.defaultFont
                }
                Keys.onPressed: e => {
                    if (e.key === Qt.Key_Left) list.moveCurrentIndexLeft()
                    else if (e.key === Qt.Key_Right) list.moveCurrentIndexRight()
                    else if (e.key === Qt.Key_Up) list.moveCurrentIndexUp()
                    else if (e.key === Qt.Key_Down) list.moveCurrentIndexDown()
                    else if (e.key === Qt.Key_Delete && list.currentIndex >= 0) tabBox.model.close(list.currentIndex)
                    else return
                    e.accepted = true
                }
            }
            onSceneGraphError: () => {}     // Qt may end the program otherwise when the graphics card was reset
        }
    }
}
