// SPDX-License-Identifier: GPL-3.0-or-later
// The time and the date in the taskbar. It never gets wider or narrower while time passes: the room is for the widest digits
import QtQuick
import QtQuick.Controls as QQC2

Item {
    id: sign
    property string time                // from the core
    property var now: ({})              // the rest from there: changes with the day
    property var conf: ({})
    property color ink: "#f2f2f2"
    property font plain                 // the system's
    property real small: plain.pixelSize * 0.8  // the system's small one, in pixels
    property real dot: 96 / 72          // pixels in a point
    property int kind: 0                // 0: a taskbar at the bottom or top, 1: at the side, 2: on the desktop
    readonly property bool dated: conf.showDate !== false
    readonly property bool placed: (now.zone ?? "") !== ""
    // date and time in one line
    readonly property bool line: kind === 0 && (conf.dateDisplayFormat === 1 || conf.dateDisplayFormat !== 2 && height <= 2 * small && (dated || placed))

    readonly property bool auto: conf.autoFontAndSize !== false
    readonly property string family: auto || !conf.fontFamily ? plain.family : conf.fontFamily
    readonly property int weight: auto ? plain.weight : conf.fontWeight ?? 400
    readonly property bool italic: auto ? plain.italic : conf.italicText === true
    readonly property real most: auto ? 3 * plain.pixelSize : Math.round((conf.fontSize ?? 10) * dot)

    // how wide the time is for each pixel of its height
    readonly property string digit: {
        let best = "0", w = 0
        for (let i = 0; i < 10; i++) { const a = scale.advanceWidth(String(i)); if (a > w) { w = a; best = String(i) } }
        return best
    }
    readonly property real wide: Math.max(...(now.wide ?? ["00:00"]).map(t => scale.advanceWidth(t.replace(/0/g, digit)))) / 100
    readonly property real tall: scale.height / 100
    FontMetrics { id: scale; font { family: sign.family; weight: sign.weight; italic: sign.italic; pixelSize: 100 } }

    // sizes in pixels. The numbers are those of KDE's clock, so that a taskbar looks the same with this one
    readonly property real size: Math.max(4, Math.floor(
        kind === 1 ? Math.min(most, width / wide)
        : kind === 2 ? Math.min(height / (tall * (1 + (dated ? 0.7 : 0) + (placed ? 0.7 : 0))), width / wide)
        : line ? Math.min(most, height / tall)
        : Math.min(most, height * (dated || placed ? 0.56 : 0.71))))
    readonly property real dateSize: Math.max(4, Math.round(kind === 0 ? (line ? size : size * 0.8) : kind === 1 ? Math.min(size * 0.7, plain.pixelSize * 1.4) : size * 0.7))
    readonly property real timeWide: Math.ceil(wide * size)
    // the zone stands beside the time, or below it when there is no date
    readonly property bool beside: kind === 0 && (line || dated)
    readonly property real gap: beside && placed ? Math.round(size * 0.25) : 0
    readonly property real space: Math.ceil(scale.advanceWidth(" ") / 100 * size)
    implicitWidth: kind !== 0 ? 0 : line ? timeWide + gap + (placed ? place.implicitWidth : 0) + (dated ? date.implicitWidth + space : 0)
        : Math.max(timeWide + (beside && placed ? gap + place.implicitWidth : 0), !beside && placed ? place.implicitWidth : 0, dated ? date.implicitWidth : 0) + 8
    implicitHeight: kind === 1 ? hours.height + (placed ? place.height : 0) + (dated ? date.height : 0) : 0

    component Words: QQC2.Label {
        color: sign.ink
        textFormat: Text.PlainText
        font { family: sign.family; weight: sign.weight; italic: sign.italic }
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        Accessible.ignored: true
    }
    // the lines of a taskbar stand close together
    readonly property real tight: kind === 0 && !line ? 1 : tall
    readonly property real above: line ? 0 : (height - hours.height - (dated ? date.height : 0) - (placed && !beside ? place.height : 0)) / 2
    Words {
        id: hours
        text: sign.time
        font.pixelSize: sign.size
        font.features: ({ "tnum": 1 })
        width: sign.timeWide
        height: Math.round(sign.size * sign.tight)
        x: sign.line ? sign.width - width - (sign.placed ? sign.gap + place.implicitWidth : 0) : Math.round((sign.width - width - (sign.beside && sign.placed ? sign.gap + place.implicitWidth : 0)) / 2)
        y: sign.line ? Math.round((sign.height - height) / 2) : Math.round(sign.above)
    }
    Words {
        id: place
        visible: sign.placed
        text: sign.kind === 0 && (sign.dated || sign.line) ? `(${sign.now.zone})` : sign.now.zone ?? ""
        font.pixelSize: Math.max(4, Math.round(sign.size * (sign.kind === 0 && !sign.beside ? 0.8 : 0.7)))
        width: sign.beside ? implicitWidth : sign.width
        height: sign.beside ? hours.height : Math.round(font.pixelSize * sign.tight)
        elide: Text.ElideRight
        x: sign.beside ? hours.x + hours.width + sign.gap : 0
        y: sign.beside ? hours.y : hours.y + hours.height
    }
    Words {
        id: date
        visible: sign.dated
        text: sign.now.date ?? ""
        font.pixelSize: sign.dateSize
        width: sign.line ? implicitWidth : sign.width
        height: sign.kind === 1 ? implicitHeight : Math.round(sign.dateSize * sign.tight)
        wrapMode: sign.kind === 1 ? Text.WordWrap : Text.NoWrap
        fontSizeMode: sign.kind === 2 ? Text.HorizontalFit : Text.FixedSize
        elide: sign.kind === 0 ? Text.ElideNone : Text.ElideRight
        x: sign.line ? hours.x - sign.space - width : 0
        y: sign.line ? hours.y : hours.y + hours.height + (sign.placed && !sign.beside ? place.height : 0)
    }
}
