// SPDX-License-Identifier: GPL-3.0-or-later
// The settings of the tray: what is shown where. The same choices, under the same names in the file, as in KDE's tray
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

ColumnLayout {
    id: page
    required property Look look
    property var tray
    property var entries: []        // {id, title, kind: "applet" or "app", icon}
    property var shown: []
    property var hidden: []
    property var off: []            // apps that never get an icon
    property var on: []             // panels that are switched on
    property bool everything: false // nothing behind the arrow
    signal changed()
    readonly property real u: look.u
    spacing: u * 0.15

    readonly property var words: [["auto", "When it matters"], ["shown", "Always in the taskbar"], ["hidden", "Always behind the arrow"], ["off", "Off"]]
    function state(e) { return (e.kind === "applet" ? !on.includes(e.id) : off.includes(e.id) && !shown.includes(e.id)) ? "off" : shown.includes(e.id) ? "shown" : hidden.includes(e.id) ? "hidden" : "auto" }
    function put(l, id, yes) { return yes ? (l.includes(id) ? l : [...l, id]) : l.filter(x => x !== id) }
    function choose(e, to) {
        shown = put(shown, e.id, to === "shown")
        hidden = put(hidden, e.id, to === "hidden")
        if (e.kind === "applet") on = put(on, e.id, to !== "off")
        else off = put(off, e.id, to === "off")
        changed()
    }

    Repeater {
        model: page.entries
        RowLayout {
            id: row
            required property var modelData
            objectName: "entry"
            Layout.fillWidth: true
            spacing: page.u * 0.6
            Sign { Layout.preferredWidth: Math.round(page.u * 1.25); Layout.preferredHeight: Layout.preferredWidth; look: page.look; tray: page.tray; one: row.modelData }
            QQC2.Label { Layout.fillWidth: true; text: row.modelData.title || row.modelData.id; textFormat: Text.PlainText; elide: Text.ElideRight; color: page.look.ink; font.pixelSize: page.u * 0.78 }
            QQC2.ComboBox {
                id: box
                Layout.preferredWidth: page.u * 11
                implicitHeight: page.u * 1.7
                enabled: !page.everything || page.state(row.modelData) === "off" || row.modelData.kind === "applet"
                Accessible.name: row.modelData.title || row.modelData.id
                model: page.words.map(w => w[1])
                currentIndex: page.words.findIndex(w => w[0] === page.state(row.modelData))
                onActivated: i => page.choose(row.modelData, page.words[i][0])
            }
        }
    }
}
