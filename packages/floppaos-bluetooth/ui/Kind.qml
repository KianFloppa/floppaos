// SPDX-License-Identifier: GPL-3.0-or-later
// The plain picture of what a device is, in one color
import QtQuick

Loader {
    id: sign
    required property Look look
    property string kind
    readonly property var pictures: ({ headset: "audio-headset", headphones: "audio-headphones", audio: "audio-speakers", keyboard: "input-keyboard", mouse: "input-mouse", gamepad: "input-gaming", tablet: "input-tablet", phone: "smartphone", computer: "computer", camera: "camera-photo", printer: "printer", network: "network-wireless" })
    sourceComponent: look.picture
    onLoaded: item.source = Qt.binding(() => (sign.pictures[sign.kind] ?? "network-bluetooth") + "-symbolic")
}
