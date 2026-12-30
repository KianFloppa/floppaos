// SPDX-License-Identifier: GPL-3.0-or-later
// One place in the tray: the icon of an app, or a panel (which draws its own icon). In the taskbar only the icon, behind the arrow with its name
import QtQuick
import QtQuick.Controls as QQC2

Item {
    id: cell
    required property Look look
    property var tray
    property var one: ({})                  // from the core
    property real size: 22                  // of the icon
    property bool list: false               // behind the arrow
    property Item panel: null               // the panel, when it is one
    property bool on: false                 // its window is open
    readonly property bool hovered: hover.hovered
    signal pressed()
    signal menu()

    // the picture of a panel stays its own: here it only gets its place
    function put() {
        if (!panel) return
        panel.parent = room
        panel.anchors.fill = room
        panel.visible = true
    }
    onPanelChanged: put()
    Component.onCompleted: put()

    function press(what) {
        if (one.kind === "app") tray.act(what, one.key, room, list)
        else if (one.kind === "background") { if (what === "menu") menu(); else tray.bring(one.key) }
        else if (what === "menu") menu()
        else pressed()
    }

    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: one.title || one.tip?.[0] || ""
    Accessible.description: one.tip?.[1] ?? ""
    Accessible.onPressAction: press("activate")
    Keys.onPressed: e => {
        if ([Qt.Key_Space, Qt.Key_Return, Qt.Key_Enter, Qt.Key_Select].includes(e.key)) press("activate")
        else if (e.key === Qt.Key_Menu) press("menu")
        else return
        e.accepted = true
    }

    HoverHandler { id: hover }
    Rectangle {
        anchors { fill: parent; margins: cell.list ? 1 : 0; topMargin: cell.list ? 1 : Math.max(0, (cell.height - cell.size) / 2 - cell.look.u * 0.3); bottomMargin: anchors.topMargin }
        radius: cell.look.u * 0.35
        color: Qt.alpha(cell.look.ink, area.pressed ? 0.18 : cell.on ? 0.14 : hover.hovered ? 0.09 : 0)
        border.width: cell.activeFocus ? 2 : 0; border.color: cell.look.accent
        Behavior on color { ColorAnimation { duration: 80 } }
    }
    MouseArea {
        id: area
        property bool was: false
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        // below the panel's own icon, which knows itself what a click on it does
        onPressed: was = cell.on
        onClicked: m => {
            if (m.button === Qt.RightButton) cell.press("menu")
            else if (m.button === Qt.MiddleButton) { if (cell.one.kind === "app") cell.press("second") }
            else if (m.button === Qt.LeftButton && !(cell.panel && was)) cell.press("activate")
        }
        onPressAndHold: m => { if (m.button === Qt.LeftButton && m.source !== Qt.MouseEventNotSynthesized) cell.press("menu") }
        onWheel: w => { if (cell.one.kind === "app") cell.tray.scroll(cell.one.key, w.angleDelta.x, w.angleDelta.y); else w.accepted = false }
    }
    Item {
        id: room
        anchors { verticalCenter: parent.verticalCenter; horizontalCenter: cell.list ? undefined : parent.horizontalCenter; left: cell.list ? parent.left : undefined; leftMargin: cell.look.u * 0.5 }
        width: cell.size; height: cell.size
        scale: area.pressed ? 0.92 : 1
        Behavior on scale { NumberAnimation { duration: 80 } }
        Sign { anchors.fill: parent; visible: !cell.panel; look: cell.look; tray: cell.tray; one: cell.one }
    }
    QQC2.Label {
        visible: cell.list
        anchors { left: room.right; right: parent.right; verticalCenter: parent.verticalCenter; margins: cell.look.u * 0.5 }
        text: cell.one.title || cell.one.tip?.[0] || cell.one.id || ""
        textFormat: Text.PlainText
        wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight
        color: cell.look.ink; font.pixelSize: cell.look.u * 0.76
    }
}
