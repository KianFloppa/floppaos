// SPDX-License-Identifier: GPL-3.0-or-later
// One drive: what it is, how much room is left, what can be done with it
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

Rectangle {
    id: row
    required property Look look
    property var one: ({})              // from the core
    signal told(var what)
    readonly property real u: look.u
    readonly property bool works: !!one.busy
    readonly property string says: one.busy === "eject" ? "Still writing. Do not pull it out yet" : one.busy === "mount" ? "Opening" : one.busy === "repair" ? "Repairing. This can take some minutes" : one.busy === "format" ? "Being formatted" : one.busy ? "Busy"
        : one.done ? "You can take it out now" : one.locked ? `${one.size}, locked with a password` : one.free ? `${one.free} free of ${one.size}` : `${one.size}${one.readonly ? ", can only be read" : ""}`
    property bool asks: false           // for the password
    onOneChanged: if (!one.locked) asks = false
    implicitHeight: all.implicitHeight + u * 1.1
    Layout.fillWidth: true
    radius: u * 0.4
    color: Qt.alpha(look.ink, 0.05)

    ColumnLayout {
        id: all
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: row.u * 0.55 }
        spacing: row.u * 0.45
        RowLayout {
            Layout.fillWidth: true
            spacing: row.u * 0.6
            Item {
                Layout.preferredWidth: Math.round(row.u * 1.7); Layout.preferredHeight: Layout.preferredWidth
                Loader { anchors.fill: parent; visible: !row.works; sourceComponent: row.look.picture; onLoaded: item.source = Qt.binding(() => ({ usb: "drive-removable-media-usb-pendrive", card: "media-flash-sd-mmc", disc: "media-optical", disk: "drive-harddisk" })[row.one.kind] ?? "drive-removable-media") }
                Spin { anchors.centerIn: parent; visible: row.works; width: Math.round(row.u * 1.3); height: width; color: row.look.accent }
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 0
                QQC2.Label { Layout.fillWidth: true; text: row.one.name ?? ""; textFormat: Text.PlainText; elide: Text.ElideRight; color: row.look.ink; font.pixelSize: row.u * 0.82; font.weight: Font.DemiBold }
                QQC2.Label { Layout.fillWidth: true; text: row.says; textFormat: Text.PlainText; elide: Text.ElideRight; color: row.one.busy === "eject" || row.one.done ? row.look.ink : row.look.dim; font.pixelSize: row.u * 0.7 }
            }
            Push { visible: !row.one.gone && !row.asks; look: row.look; main: true; enabled: !row.works; text: row.one.locked ? "Unlock" : "Open"; Accessible.name: `${text}: ${row.one.name}`; onClicked: if (row.one.locked) { row.asks = true; word.forceActiveFocus() } else row.told(["use", row.one.key]) }
            Push { visible: !row.one.gone; look: row.look; icon_: "media-eject-symbolic"; enabled: !row.works && !row.one.done; text: "Remove safely"; Accessible.name: `${text}: ${row.one.name}`; onClicked: row.told(["eject", row.one.key]) }
        }
        // how full it is
        Rectangle {
            visible: typeof row.one.used === "number"
            Layout.fillWidth: true
            implicitHeight: Math.max(3, Math.round(row.u * 0.2)); radius: height / 2
            color: Qt.alpha(row.look.ink, 0.12)
            Rectangle { width: Math.max(height, parent.width * (row.one.used ?? 0)); height: parent.height; radius: height / 2; color: row.one.used > 0.95 ? row.look.hot : Qt.alpha(row.look.ink, 0.55) }
        }
        RowLayout {
            visible: row.asks
            Layout.fillWidth: true
            spacing: row.u * 0.35
            Field { id: word; Layout.fillWidth: true; look: row.look; placeholderText: "Password"; echoMode: TextInput.Password; onAccepted: ok.clicked(); Keys.onEscapePressed: { clear(); row.asks = false } }
            Push { id: ok; look: row.look; main: true; implicitHeight: row.u * 2; text: "Unlock"; enabled: word.text !== "" && !row.works; onClicked: { row.told(["unlock", row.one.key, word.text]); word.clear() } }
        }
        RowLayout {
            visible: !!row.one.error
            Layout.fillWidth: true
            QQC2.Label { Layout.fillWidth: true; text: row.one.error ?? ""; textFormat: Text.PlainText; wrapMode: Text.Wrap; color: row.look.hot; font.pixelSize: row.u * 0.72 }
            Push { visible: row.one.repair === true; look: row.look; text: "Repair"; enabled: !row.works; onClicked: row.told(["repair", row.one.key]) }
        }
    }
}
