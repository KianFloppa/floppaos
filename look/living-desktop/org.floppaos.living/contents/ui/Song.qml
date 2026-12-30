// SPDX-License-Identifier: GPL-3.0-or-later
// What plays right now, on the living desktop: a small cover, title, artist and a thin line. Only to look at
import QtQuick

Row {
    id: song
    property var now: null              // {title, artist, name, cover: {file, width, height}, length, playing}. null: nothing plays
    property real at: 0                 // where in it, in milliseconds
    property real unit: 14
    property real most: unit * 24       // as wide as it may get
    property color accent
    property color ink
    property color dim
    property string family
    property real light: 1              // the cover is as soft as everything around it
    property bool still: false
    // the last one stays in it while it fades away
    property var last: null
    onNowChanged: if (now) last = now
    Component.onCompleted: if (now) last = now
    readonly property var it: now ?? last ?? ({})
    readonly property var cover: it.cover ?? null
    spacing: unit * 0.8
    opacity: now ? 1 : 0
    visible: opacity > 0
    Behavior on opacity { enabled: !song.still; NumberAnimation { duration: 900; easing.type: Easing.OutCubic } }

    Image {
        id: picture
        readonly property real ratio: song.cover ? song.cover.width / Math.max(1, song.cover.height) : 1
        visible: song.cover !== null && status !== Image.Error
        height: Math.round(song.unit * 3.4)
        width: Math.round(height * Math.min(1.8, ratio))
        fillMode: Image.PreserveAspectCrop
        source: song.cover ? "file://" + song.cover.file.split("/").map(encodeURIComponent).join("/") : ""
        sourceSize.height: height * 2
        asynchronous: !song.still
        cache: false
        mipmap: true
        opacity: song.light
    }
    Column {
        anchors.verticalCenter: parent.verticalCenter
        width: Math.min(song.most - (picture.visible ? picture.width + song.spacing : 0), Math.max(song.unit * 11, title.implicitWidth, artist.implicitWidth))
        spacing: Math.round(song.unit * 0.2)
        component Words: Text { width: parent.width; textFormat: Text.PlainText; elide: Text.ElideRight; maximumLineCount: 1; font.family: song.family; font.pixelSize: song.unit }
        Words { id: title; text: song.it.title || song.it.name || ""; color: song.ink; opacity: song.it.playing === false ? 0.7 : 1 }
        Words { id: artist; visible: text !== ""; text: song.it.artist ?? ""; color: song.dim; font.pixelSize: song.unit * 0.86 }
        Item { width: 1; height: Math.round(song.unit * 0.25); visible: line.visible }
        Rectangle {
            id: line
            visible: (song.it.length ?? 0) > 0
            width: parent.width
            height: Math.max(1, Math.round(song.unit / 14))
            color: Qt.alpha(song.dim, 0.3)
            Rectangle { height: parent.height; width: Math.round(parent.width * Math.max(0, Math.min(1, song.at / (song.it.length || 1)))); color: song.accent }
        }
    }
}
