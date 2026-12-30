// SPDX-License-Identifier: GPL-3.0-or-later
// One window in the preview: its name, a button that closes it, and what is in it now
import QtQuick
import QtQuick.Controls as QQC2

Item {
    id: card
    required property Look look
    property var one: ({})              // the window, from the core
    property string icon
    property bool films: true           // a picture of it, or only the name
    property real side: look.u * 12
    signal chosen()
    signal unwanted()                   // close it
    signal menuWanted()
    signal over(bool on)

    readonly property bool hovered: mouse.containsMouse || shut.hovered
    onHoveredChanged: over(hovered)
    width: side
    height: head.height + (films ? frame.height + look.u * 0.3 : 0)
    Accessible.role: Accessible.Button
    Accessible.name: one.title ?? ""
    Accessible.onPressAction: chosen()

    Rectangle {
        anchors.fill: parent
        radius: card.look.u * 0.35
        color: Qt.alpha(card.look.ink, mouse.pressed ? 0.06 : card.hovered || drop.containsDrag ? 0.14 : card.one.active ? 0.08 : 0)
        border.width: card.one.attention ? 1 : 0
        border.color: card.look.hot
    }
    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
        onClicked: m => { if (m.button === Qt.LeftButton) card.chosen(); else if (m.button === Qt.MiddleButton) card.unwanted(); else card.menuWanted() }
    }
    // something that is carried: the window comes to the front, to drop it there
    DropArea {
        id: drop
        anchors.fill: parent
        onEntered: held.restart()
        onExited: held.stop()
        onDropped: d => { held.stop(); d.accepted = false }
        Timer { id: held; interval: 350; onTriggered: card.chosen() }
    }
    Item {
        id: head
        width: parent.width; height: card.look.u * 1.9
        Loader { id: face; x: card.look.u * 0.5; anchors.verticalCenter: parent.verticalCenter; width: Math.round(card.look.u * 0.95); height: width; sourceComponent: card.look.picture; onLoaded: item.source = Qt.binding(() => card.icon) }
        QQC2.Label {
            anchors { left: face.right; leftMargin: card.look.u * 0.45; right: shut.left; rightMargin: 2; verticalCenter: parent.verticalCenter }
            text: card.one.title ?? ""; textFormat: Text.PlainText; elide: Text.ElideRight
            color: card.one.minimized ? card.look.dim : card.look.ink; font.pixelSize: card.look.u * 0.72
        }
        Button { id: shut; look: card.look; sign: "window-close-symbolic"; text: "Close this window"; visible: card.one.canClose !== false; anchors { right: parent.right; rightMargin: card.look.u * 0.2; verticalCenter: parent.verticalCenter } onClicked: card.unwanted() }
    }
    Item {
        id: frame
        visible: card.films
        anchors { top: head.bottom; left: parent.left; right: parent.right; leftMargin: card.look.u * 0.4; rightMargin: anchors.leftMargin }
        height: Math.round(width * 0.5625)
        clip: true
        // until there is a picture, and for windows KWin does not show: the icon
        Loader { visible: !(film.item?.there ?? false); anchors.centerIn: parent; width: card.look.u * 2.4; height: width; sourceComponent: card.look.picture; onLoaded: item.source = Qt.binding(() => card.icon) }
        Loader { id: film; active: card.films && !!card.one.id; anchors.fill: parent; sourceComponent: card.look.film; onLoaded: item.window = Qt.binding(() => card.one.id ?? "") }
    }
}
