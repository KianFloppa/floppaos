// SPDX-License-Identifier: GPL-3.0-or-later
// What a phone plays, and its buttons
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

Rectangle {
    id: player
    required property Look look
    property var one: null
    signal pressed(string what)
    readonly property real u: look.u
    readonly property bool plays: one?.status === "playing"
    implicitHeight: line.implicitHeight + u * 0.7
    radius: u * 0.4
    color: Qt.alpha(look.ink, 0.05)
    RowLayout {
        id: line
        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: player.u * 0.6; rightMargin: player.u * 0.35 }
        spacing: player.u * 0.25
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 0
            QQC2.Label { Layout.fillWidth: true; text: player.one?.title || (player.plays ? "Playing" : "Nothing is playing"); textFormat: Text.PlainText; elide: Text.ElideRight; color: player.look.ink; font.pixelSize: player.u * 0.76 }
            QQC2.Label { Layout.fillWidth: true; visible: text !== ""; text: [player.one?.artist, player.one?.album].filter(t => t).join(", "); textFormat: Text.PlainText; elide: Text.ElideRight; color: player.look.dim; font.pixelSize: player.u * 0.68 }
        }
        Push { look: player.look; icon_: "media-skip-backward-symbolic"; text: "Previous"; onClicked: player.pressed("previous") }
        Push { look: player.look; icon_: player.plays ? "media-playback-pause-symbolic" : "media-playback-start-symbolic"; text: player.plays ? "Pause" : "Play"; onClicked: player.pressed(player.plays ? "pause" : "play") }
        Push { look: player.look; icon_: "media-playback-stop-symbolic"; text: "Stop"; enabled: player.one?.status !== "stopped"; onClicked: player.pressed("stop") }
        Push { look: player.look; icon_: "media-skip-forward-symbolic"; text: "Next"; onClicked: player.pressed("next") }
    }
}
