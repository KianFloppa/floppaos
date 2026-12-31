// SPDX-License-Identifier: GPL-3.0-or-later
// One thing that can be started: a tile (icon above its name) or a row (icon, name, what it is)
import QtQuick
import QtQuick.Controls as QQC2

Item {
    id: one
    required property Look look
    required property var what          // from the core: {kind, id, name, about, icon, ...}
    property bool tile: false
    property bool current: false        // the keys are here
    property bool moves: false          // it can be put somewhere else
    property bool lifted: false
    readonly property real u: look.u
    signal opened()
    signal menu()
    signal over(point at)              // the mouse, in the window: things also appear under a mouse that lies still
    signal dragged(real x, real y)
    signal dropped()

    Accessible.role: Accessible.Button
    Accessible.name: what.name
    Accessible.description: what.about ?? ""
    Accessible.onPressAction: opened()
    z: lifted ? 5 : 0

    Rectangle {
        id: ground
        anchors { fill: parent; margins: 1 }
        radius: one.u * 0.4
        color: Qt.alpha(one.look.ink, mouse.pressed ? 0.06 : one.current ? 0.14 : mouse.containsMouse ? 0.09 : 0)
        border.width: one.current ? 1 : 0
        border.color: Qt.alpha(one.look.accent, 0.8)
    }
    Loader {
        id: pic
        width: Math.round(one.u * (one.tile ? 2.1 : 1.6)); height: width
        x: one.tile ? Math.round((parent.width - width) / 2) : Math.round(one.u * 0.6)
        y: one.tile ? Math.round(one.u * 0.5) : Math.round((parent.height - height) / 2)
        scale: mouse.pressed && !one.lifted ? 0.92 : 1
        sourceComponent: one.look.picture
        onLoaded: item.source = Qt.binding(() => one.what.icon || "application-x-executable")
    }
    Rectangle { visible: !!one.what.new; x: pic.x + pic.width - width * 0.4; y: pic.y - height * 0.3; width: one.u * 0.5; height: width; radius: width / 2; color: one.look.accent; border.color: "black" }
    QQC2.Label {
        id: name
        x: one.tile ? 4 : pic.x + pic.width + Math.round(one.u * 0.6)
        width: parent.width - x - (one.tile ? 4 : one.u * 0.5)
        y: one.tile ? pic.y + pic.height + Math.round(one.u * 0.25) : Math.round((parent.height - height - (about.visible ? about.height : 0)) / 2)
        text: one.what.name
        textFormat: Text.PlainText
        horizontalAlignment: one.tile ? Text.AlignHCenter : Text.AlignLeft
        elide: one.what.kind === "file" ? Text.ElideMiddle : Text.ElideRight
        wrapMode: one.tile ? Text.Wrap : Text.NoWrap
        maximumLineCount: one.tile ? 2 : 1
        color: one.look.ink
        font.pixelSize: one.u * (one.tile ? 0.7 : 0.78)
    }
    QQC2.Label {
        id: about
        visible: !one.tile && text !== ""
        anchors { left: name.left; right: name.right; top: name.bottom }
        text: one.what.about ?? ""
        textFormat: Text.PlainText
        elide: Text.ElideRight
        maximumLineCount: 1
        color: one.look.dim
        font.pixelSize: one.u * 0.66
    }
    QQC2.ToolTip.visible: mouse.containsMouse && name.truncated && !one.lifted
    QQC2.ToolTip.delay: 700
    QQC2.ToolTip.text: one.what.name

    MouseArea {
        id: mouse
        property point hold
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        preventStealing: one.moves
        // the mouse that lies there when the menu opens chooses nothing
        onPositionChanged: m => {
            if (!pressed) { one.over(mapToItem(null, m.x, m.y)); return }
            if (one.moves && (m.buttons & Qt.LeftButton) && (one.lifted || Math.abs(m.x - hold.x) + Math.abs(m.y - hold.y) > one.u * 0.6)) { const p = mapToItem(one.parent, m.x, m.y); one.dragged(p.x - hold.x, p.y - hold.y) }
        }
        onPressed: m => { hold = Qt.point(m.x, m.y); if (m.button === Qt.RightButton) one.menu() }
        onPressAndHold: if (!one.lifted && !one.moves) one.menu()
        onReleased: m => { if (one.lifted) one.dropped(); else if (m.button === Qt.LeftButton && containsMouse) one.opened() }
        onCanceled: if (one.lifted) one.dropped()
    }
}
