// SPDX-License-Identifier: GPL-3.0-or-later
// One app on the taskbar: icon (and name), the marks below it, number, progress, sound
import QtQuick
import QtQuick.Controls as QQC2

Item {
    id: tile
    required property Bar bar
    readonly property Look look: bar.look
    // from the list
    required property int index
    required property string key
    required property string app
    required property string name
    required property string icon
    required property bool pinned
    required property var windows
    required property int open
    required property bool active
    required property bool minimized
    required property bool attention
    required property int badge
    required property real progress
    required property int sound
    required property string title
    required property bool starting

    readonly property bool named: bar.names && open > 0
    readonly property bool lit: mouse.containsMouse || drop.containsDrag || activeFocus && bar.byKey || bar.previewed === tile
    property bool placed: false         // it does not fly in from the corner
    property bool dragged: false
    property bool spent: false          // given back: what the mouse does until all its buttons are up means nothing
    readonly property bool held: mouse.pressed
    property point hold                 // where it was taken
    property point off                  // how far it is from its place meanwhile

    Accessible.role: Accessible.Button
    Accessible.name: name
    Accessible.description: open === 0 ? "Pinned, not open" : open === 1 ? title : open + " windows"
    Accessible.onPressAction: bar.press(tile, Qt.LeftButton, 0)
    activeFocusOnTab: true
    z: dragged ? 2 : 0

    Behavior on x { enabled: tile.placed && !tile.dragged && !tile.bar.still; NumberAnimation { duration: 130; easing.type: Easing.OutCubic } }
    Behavior on y { enabled: tile.placed && !tile.dragged && !tile.bar.still; NumberAnimation { duration: 130; easing.type: Easing.OutCubic } }

    Keys.onPressed: e => bar.keyOn(tile, e)

    Item {
        id: body
        x: tile.off.x; y: tile.off.y
        width: tile.width; height: tile.height

        // Side of the screen's edge: "foot" of the icon, there the marks are
        Rectangle {
            id: ground
            anchors.fill: parent
            anchors.leftMargin: tile.bar.upright ? tile.bar.inset : 1
            anchors.rightMargin: anchors.leftMargin
            anchors.topMargin: tile.bar.upright ? 1 : tile.bar.inset
            anchors.bottomMargin: anchors.topMargin
            radius: tile.look.u * 0.28
            color: tile.attention && !tile.active ? Qt.alpha(tile.look.hot, tile.lit ? 0.42 : 0.3)
                : Qt.alpha(tile.look.ink, mouse.pressed ? 0.07 : tile.active ? (tile.lit && tile.bar.hoverLight ? 0.19 : 0.13) : tile.lit && tile.bar.hoverLight || tile.dragged ? 0.1 : tile.named ? 0.045 : 0)
            border.width: tile.activeFocus && tile.bar.byKey ? 2 : 0
            border.color: tile.look.accent
        }

        Item {
            id: pic
            readonly property real side: Math.min(tile.bar.iconSize, tile.width - 2, tile.height - 2)
            width: side; height: side
            x: tile.named ? tile.bar.inset + Math.round(tile.look.u * 0.4) : Math.round((parent.width - width) / 2)
            y: Math.round((parent.height - height) / 2)
            Loader {
                id: face
                anchors.fill: parent
                sourceComponent: tile.look.picture
                scale: mouse.pressed && !tile.dragged ? 0.9 : 1
                onLoaded: item.source = Qt.binding(() => tile.icon)
                SequentialAnimation {
                    running: tile.starting && !tile.bar.still
                    loops: Animation.Infinite
                    onRunningChanged: if (!running) face.opacity = 1
                    OpacityAnimator { target: face; from: 1; to: 0.35; duration: 450; easing.type: Easing.InOutQuad }
                    OpacityAnimator { target: face; from: 0.35; to: 1; duration: 450; easing.type: Easing.InOutQuad }
                }
            }
            // new messages
            Rectangle {
                visible: tile.badge > 0
                height: Math.max(12, Math.round(pic.side * 0.46)); width: Math.max(height, number.implicitWidth + height * 0.5)
                radius: height / 2
                x: Math.min(pic.side - width * 0.6, body.width - pic.x - width); y: Math.max(-height * 0.35, -pic.y)
                color: tile.look.accent
                border.width: 1; border.color: tile.look.back
                QQC2.Label { id: number; anchors.centerIn: parent; text: tile.badge > 99 ? "99+" : tile.badge; color: "#000000"; font.pixelSize: Math.round(parent.height * 0.72); font.weight: Font.Bold }
            }
        }

        QQC2.Label {
            visible: tile.named
            anchors { left: pic.right; leftMargin: tile.look.u * 0.4; right: ear.visible ? ear.left : parent.right; rightMargin: ear.visible ? 2 : tile.look.u * 0.5; verticalCenter: parent.verticalCenter }
            text: tile.title
            textFormat: Text.PlainText
            elide: Text.ElideRight
            wrapMode: maximumLineCount > 1 ? Text.Wrap : Text.NoWrap
            maximumLineCount: Math.max(1, Math.min(tile.bar.lines || 2, Math.floor(tile.height / (font.pixelSize * 1.5))))
            color: tile.minimized ? tile.look.dim : tile.look.ink
            font.pixelSize: tile.look.u * 0.74
        }

        // it can be heard: a round sign like the number, on the other corner. A click turns the sound of this app off and on
        MouseArea {
            id: ear
            readonly property bool quiet: tile.sound === 2
            visible: tile.sound > 0 && tile.bar.showSound
            enabled: visible && tile.bar.earWorks
            width: Math.max(14, Math.round(tile.named ? tile.look.u * 1.1 : pic.side * 0.54)); height: width
            x: tile.named ? parent.width - width - tile.bar.inset - 2 : Math.max(-pic.x, -Math.round(width * 0.4)) + pic.x
            y: tile.named ? Math.round((parent.height - height) / 2) : pic.y + Math.max(-Math.round(height * 0.3), -pic.y)
            hoverEnabled: true
            onClicked: tile.bar.mute(tile)
            Accessible.role: Accessible.Button
            Accessible.name: quiet ? "Turn the sound of this app on" : "Turn the sound of this app off"
            Rectangle {
                anchors.fill: parent; radius: width / 2
                color: ear.quiet ? Qt.tint("#45454c", Qt.alpha(tile.look.hot, ear.containsMouse ? 0.75 : 0.55)) : ear.containsMouse ? "#6a6a72" : "#45454c"
                border.width: 1; border.color: tile.look.back
            }
            // our own small speaker: the icons of a theme are drawn for 16 dots and more
            Image {
                anchors { fill: parent; margins: Math.round(parent.width * 0.14) }
                sourceSize: Qt.size(width * Screen.devicePixelRatio, height * Screen.devicePixelRatio)
                source: "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 10'><path d='M0.6 3.4H2.4L5.2 1V9L2.4 6.6H0.6Z' fill='%23fff'/><path d='" + (ear.quiet ? "M6.6 3.6L9.4 6.4M9.4 3.6L6.6 6.4" : "M6.8 3.2Q8.4 5 6.8 6.8") + "' fill='none' stroke='%23fff' stroke-width='1.2' stroke-linecap='round'/></svg>"
            }
        }

        // The marks: long for the app in front, short for an open one, a second one for more windows. A download fills the whole length
        Item {
            id: marks
            visible: tile.open > 0 || tile.progress >= 0
            readonly property bool up: tile.bar.upright
            readonly property real thick: Math.max(2, Math.round(tile.look.u * 0.16))
            readonly property real length: up ? ground.height : ground.width
            readonly property real first: tile.progress >= 0 ? length - 8 : Math.min(length - 8, tile.active || tile.attention ? (tile.named ? length * 0.5 : tile.look.u) : tile.look.u * 0.36)
            readonly property bool two: tile.open > 1 && tile.progress < 0
            readonly property real all: first + (two ? thick + tile.look.u * 0.36 : 0)
            x: up ? (tile.bar.edge === "right" ? ground.x + ground.width - thick - 1 : ground.x + 1) : ground.x + Math.round((ground.width - all) / 2)
            y: up ? ground.y + Math.round((ground.height - all) / 2) : tile.bar.edge === "top" ? ground.y + 1 : ground.y + ground.height - thick - 1
            width: up ? thick : all; height: up ? all : thick
            Rectangle {
                width: marks.up ? marks.thick : marks.first; height: marks.up ? marks.first : marks.thick; radius: marks.thick / 2
                color: tile.progress >= 0 ? Qt.alpha(tile.look.ink, 0.25) : tile.attention ? tile.look.hot : tile.active ? tile.look.accent : tile.look.dim
                Rectangle {
                    visible: tile.progress >= 0
                    readonly property real part: Math.max(0, Math.min(1, tile.progress))
                    width: marks.up ? parent.width : parent.width * part; height: marks.up ? parent.height * part : parent.height
                    y: parent.height - height
                    radius: parent.radius; color: tile.look.accent
                }
            }
            Rectangle {
                visible: marks.two
                x: marks.up ? 0 : marks.first + marks.thick; y: marks.up ? marks.first + marks.thick : 0
                width: marks.up ? marks.thick : tile.look.u * 0.36; height: marks.up ? tile.look.u * 0.36 : marks.thick; radius: marks.thick / 2
                color: tile.look.dim
            }
        }
    }

    MouseArea {
        id: mouse
        anchors.fill: parent
        z: -1       // the sign for the sound is above it
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton | Qt.BackButton | Qt.ForwardButton
        preventStealing: true
        onContainsMouseChanged: containsMouse ? tile.bar.entered(tile) : tile.bar.exited(tile)
        onPressed: m => {
            if (m.buttons === m.button) tile.spent = false
            if (tile.dragged) tile.bar.giveBack(tile)
            if (tile.spent) return
            tile.hold = Qt.point(m.x, m.y)
            if (m.button === Qt.RightButton) tile.bar.menuWanted(tile, "")
            else tile.bar.touched(tile)
        }
        onPressAndHold: m => { if (m.source !== Qt.MouseEventNotSynthesized && !tile.dragged && !tile.spent) tile.bar.menuWanted(tile, "") }
        onPositionChanged: m => {
            if (!(m.buttons & Qt.LeftButton) || tile.spent) return
            if (!tile.dragged && Math.abs(m.x - tile.hold.x) + Math.abs(m.y - tile.hold.y) < tile.look.u * 0.7) return
            tile.bar.drag(tile, m.x, m.y)
        }
        onReleased: m => { if (tile.spent) return; if (tile.dragged) tile.bar.dropped(tile); else if (m.button !== Qt.RightButton && containsMouse) tile.bar.press(tile, m.button, m.modifiers) }
        onCanceled: if (tile.dragged) tile.bar.dropped(tile)
        onWheel: w => w.accepted = tile.bar.wheel(tile, w.angleDelta.y || -w.angleDelta.x)
    }

    // files: open them with this app. Apps: pin them here. Held over it for a moment: its window comes, to drop it there
    DropArea {
        id: drop
        anchors.fill: parent
        onEntered: d => { if (tile.bar.carried !== "") return; if (!d.hasUrls && !tile.open) d.accepted = false; else hover.restart() }
        onExited: hover.stop()
        onDropped: d => { hover.stop(); if (tile.bar.carried !== "") { tile.bar.cameBack(tile); d.accept(Qt.CopyAction) } else if (d.hasUrls && tile.bar.dropFiles(tile, d.urls)) d.accept(Qt.CopyAction) }
        Timer { id: hover; interval: 450; onTriggered: tile.bar.dragHeld(tile) }
    }

    // out of the taskbar: the app itself, for the desktop or a folder
    Drag.dragType: Drag.Automatic
    Drag.supportedActions: Qt.CopyAction | Qt.LinkAction
    Drag.onDragFinished: bar.carried = ""
}
