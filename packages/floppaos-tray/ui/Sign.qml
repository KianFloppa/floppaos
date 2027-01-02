// SPDX-License-Identifier: GPL-3.0-or-later
// The icon of an app, with the small one that it may put over it, and a dot while it wants to be seen
import QtQuick

Item {
    id: sign
    required property Look look
    property var tray                       // tray.h
    property var one: ({})                  // from the core
    readonly property string main: one?.icon && tray ? tray.icon(one.icon) : ""
    readonly property string over: one?.over && tray ? tray.icon(one.over) : ""

    property bool fresh: true
    Connections { target: sign.tray; ignoreUnknownSignals: true; function onIconsNew() { sign.fresh = false; sign.fresh = true } }

    Loader {
        anchors.fill: parent
        active: sign.fresh && sign.main !== ""
        sourceComponent: sign.look.picture
        onLoaded: item.source = Qt.binding(() => sign.main)
    }
    // no icon at all: the first letter of its name
    Rectangle {
        visible: sign.main === "" && !!sign.one?.icon
        anchors.fill: parent
        radius: width * 0.2
        color: Qt.alpha(sign.look.ink, 0.15)
        Text { anchors.centerIn: parent; text: String(sign.one?.title || "?").charAt(0).toUpperCase(); textFormat: Text.PlainText; color: sign.look.ink; font.pixelSize: parent.height * 0.6; font.weight: Font.DemiBold }
    }
    Loader {
        anchors { right: parent.right; bottom: parent.bottom }
        width: Math.round(sign.width * 0.5); height: width
        active: sign.over !== ""
        sourceComponent: sign.look.picture
        onLoaded: item.source = Qt.binding(() => sign.over)
    }
    // our own apps: something unread, live, paused
    Rectangle {
        visible: !!sign.one?.sign && sign.one?.alarm !== true
        anchors { right: parent.right; top: parent.top; margins: -width * 0.2 }
        width: Math.max(6, Math.round(sign.width * 0.4)); height: width; radius: width / 2
        color: sign.one?.sign ?? "transparent"
        border.width: 1; border.color: "black"
    }
    Rectangle {
        visible: sign.one?.alarm === true
        anchors { right: parent.right; top: parent.top; margins: -width * 0.25 }
        width: Math.max(5, Math.round(sign.width * 0.32)); height: width; radius: width / 2
        color: sign.look.accent
        border.width: 1; border.color: "black"
    }
    // A few times, not for ever: something that moves all the time keeps the graphics card awake
    SequentialAnimation {
        id: jump
        loops: 4
        NumberAnimation { target: sign; property: "scale"; to: 1.2; duration: 160; easing.type: Easing.OutQuad }
        NumberAnimation { target: sign; property: "scale"; to: 1; duration: 160; easing.type: Easing.InQuad }
        PauseAnimation { duration: 700 }
    }
    readonly property bool alarm: one?.alarm === true
    onAlarmChanged: if (alarm) jump.restart(); else { jump.stop(); scale = 1 }
    Component.onCompleted: if (alarm) jump.restart()
}
