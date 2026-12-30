// SPDX-License-Identifier: GPL-3.0-or-later
// The cover, never larger than it is good for. Without one: the small icon of the player in a quiet box, never a big one
import QtQuick

Item {
    id: cover
    required property Look look
    property var picture_: null         // {file, width, height}, made small by the core
    property string icon_
    property real room: look.u * 6      // as high as it may be
    property real wide: room            // a video may be wider
    property real least: look.u * 3     // the box without a cover
    readonly property bool there: picture_ !== null && image.status !== Image.Error
    readonly property real ratio: there ? picture_.width / Math.max(1, picture_.height) : 1
    readonly property real tall: Math.min(room, wide / ratio, there ? picture_.height * 1.3 : room)
    implicitWidth: Math.round(there ? tall * ratio : least)
    implicitHeight: Math.round(there ? tall : least)

    Rectangle {
        visible: !cover.there || image.status !== Image.Ready
        anchors.fill: parent
        radius: cover.look.u * 0.5
        color: Qt.alpha(cover.look.ink, 0.07)
        Loader {
            visible: !cover.there
            anchors.centerIn: parent
            width: Math.round(Math.min(parent.width * 0.55, cover.look.u * 1.8)); height: width
            sourceComponent: cover.look.picture
            onLoaded: item.source = Qt.binding(() => cover.icon_ || "folder-music-symbolic")
        }
    }
    Image {
        id: image
        anchors.fill: parent
        source: cover.picture_ ? "file://" + cover.picture_.file.split("/").map(encodeURIComponent).join("/") : ""
        asynchronous: true
        cache: false
        mipmap: true
        retainWhileLoading: true
    }
    Rectangle { visible: cover.there; anchors.fill: parent; color: "transparent"; border.color: Qt.alpha(cover.look.ink, 0.12) }
}
