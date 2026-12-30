// SPDX-License-Identifier: GPL-3.0-or-later
// What stands over the clock under the mouse: the day, the time here and at the other places
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

ColumnLayout {
    id: tip
    required property Look look
    property var all: ({})              // {title, zones: [{name, time, later, now}]}
    property var more: []               // lines below: what day it is in another calendar, what a click does
    readonly property var zones: all.zones ?? []
    readonly property real u: look.u
    spacing: u * 0.25
    component Words: QQC2.Label { textFormat: Text.PlainText; color: tip.look.ink; font.pixelSize: tip.u * 0.78 }
    Words { text: tip.all.title ?? ""; font.pixelSize: tip.u * 0.95; font.weight: Font.DemiBold; Layout.maximumWidth: tip.u * 24; wrapMode: Text.Wrap }
    GridLayout {
        columns: 3
        columnSpacing: tip.u * 0.6; rowSpacing: tip.u * 0.1
        Repeater {
            model: tip.zones.length * 3
            Words {
                required property int index
                readonly property var one: tip.zones[Math.floor(index / 3)] ?? ({})
                readonly property int part: index % 3
                text: (part === 0 ? one.name : part === 1 ? one.time : one.later) ?? ""
                color: part === 1 || one.now ? tip.look.ink : tip.look.dim
                font.weight: one.now && tip.zones.length > 1 && part < 2 ? Font.DemiBold : Font.Normal
                font.features: ({ "tnum": 1 })
            }
        }
    }
    Repeater {
        model: tip.more.filter(t => t)
        Words { required property string modelData; text: modelData; color: tip.look.dim; Layout.maximumWidth: tip.u * 24; wrapMode: Text.Wrap }
    }
}
