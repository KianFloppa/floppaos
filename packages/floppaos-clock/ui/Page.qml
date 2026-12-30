// SPDX-License-Identifier: GPL-3.0-or-later
// One page of the calendar: the days of a month, the months of a year or the years of ten. Two of them slide past each other
import QtQuick
import QtQuick.Controls as QQC2

Item {
    id: page
    required property Look look
    property var what: ({})             // from the core: {kind, cells: [{id, text, here}], heads, weeks}
    property var marks: ({})            // day: {dots, count, small, tip}
    property string today               // "2026-12-30"
    property string chosen
    property bool numbers: false        // of the weeks
    property bool keys: false           // the keyboard is here: the chosen one is easy to see
    signal picked(string id)
    readonly property real u: look.u
    readonly property bool days: what.kind === "days"
    readonly property var cells: what.cells ?? []
    readonly property int columns: days ? 7 : 3
    readonly property int rows: days ? 6 : 4
    readonly property real side: days && numbers ? Math.round(u * 1.9) : 0
    readonly property real above: days ? Math.round(u * 1.6) : 0
    readonly property real wide: (width - side) / columns
    readonly property real high: (height - above) / rows
    function same(id, day) { return id === day.slice(0, id.length) }
    // white or black, whatever can be read on the accent color
    readonly property color onAccent: { const a = look.accent; return 0.299 * a.r + 0.587 * a.g + 0.114 * a.b > 0.6 ? "#101010" : "#ffffff" }

    component Words: QQC2.Label { textFormat: Text.PlainText; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight }

    Repeater {
        model: page.days ? 7 : 0
        Words { required property int index; x: page.side + index * page.wide; width: page.wide; height: page.above; text: page.what.heads?.[index] ?? ""; color: page.look.dim; font.pixelSize: page.u * 0.74; font.weight: Font.DemiBold }
    }
    Repeater {
        model: page.side > 0 ? 6 : 0
        Words { required property int index; y: page.above + index * page.high; width: page.side; height: page.high; text: page.what.weeks?.[index] ?? ""; color: page.look.dim; opacity: 0.75; font.pixelSize: page.u * 0.68; Accessible.name: "Week " + text }
    }
    Rectangle { visible: page.side > 0; x: page.side - 1; y: page.above + page.u * 0.3; width: 1; height: page.height - y - page.u * 0.3; color: Qt.alpha(page.look.ink, 0.1) }

    Repeater {
        model: page.cells.length
        MouseArea {
            id: cell
            required property int index
            readonly property var one: page.cells[index] ?? ({ id: "" })
            readonly property bool today: page.same(one.id, page.today)
            readonly property bool chosen: page.same(one.id, page.chosen)
            readonly property var mark: page.days ? page.marks[one.id] : undefined
            readonly property string small: mark?.small ?? ""
            x: page.side + index % page.columns * page.wide
            y: page.above + Math.floor(index / page.columns) * page.high
            width: page.wide; height: page.high
            hoverEnabled: true
            onClicked: page.picked(one.id)
            Accessible.role: Accessible.Button
            Accessible.name: one.id
            Accessible.description: [today ? "Today" : "", mark?.count ? mark.count + (mark.count === 1 ? " event" : " events") : "", mark?.tip || small].filter(t => t).join(", ")
            Accessible.onPressAction: page.picked(one.id)

            Rectangle {
                id: box
                anchors.centerIn: parent
                // round for a day, wide for words
                width: page.days && !cell.small ? Math.min(parent.width, parent.height) - page.u * 0.1 : parent.width - page.u * 0.25
                height: page.days ? Math.min(parent.width, parent.height) - page.u * 0.1 : Math.min(parent.height - page.u * 0.3, page.u * 2.6)
                radius: page.days && !cell.small ? width / 2 : page.u * 0.5
                color: cell.today ? page.look.accent : Qt.alpha(page.look.ink, cell.pressed ? 0.16 : cell.containsMouse ? 0.09 : 0)
                opacity: cell.one.here ? 1 : 0.45
            }
            Rectangle {
                visible: cell.chosen && (!cell.today || page.keys)
                anchors.centerIn: parent
                width: box.width + (cell.today ? 6 : 0); height: box.height + (cell.today ? 6 : 0); radius: Math.min(box.radius + 3, height / 2)
                color: "transparent"
                border.width: page.keys ? 2 : 1.5
                border.color: page.keys ? page.look.accent : Qt.alpha(page.look.ink, 0.4)
            }
            Column {
                anchors.centerIn: parent
                width: box.width - page.u * 0.2
                Words {
                    width: parent.width
                    text: cell.one.text ?? ""
                    color: cell.today ? page.onAccent : page.look.ink
                    opacity: cell.one.here ? 1 : 0.35
                    font.pixelSize: page.days ? Math.min(page.u * 1.2, cell.height * 0.42) : page.u * 0.92
                    font.weight: cell.today ? Font.Bold : Font.Normal
                }
                Words {
                    visible: cell.small !== ""
                    width: parent.width
                    height: visible ? page.u * 0.72 : 0
                    text: cell.small
                    color: cell.today ? page.onAccent : page.look.dim
                    opacity: cell.one.here ? 0.9 : 0.45
                    font.pixelSize: page.u * 0.54
                }
            }
            Row {
                visible: (cell.mark?.count ?? 0) > 0
                anchors { horizontalCenter: parent.horizontalCenter; bottom: box.bottom; bottomMargin: cell.small ? -page.u * 0.1 : box.height * 0.1 }
                spacing: page.u * 0.13
                opacity: cell.one.here ? 1 : 0.45
                Repeater {
                    // more than five: one long one
                    model: cell.mark ? (cell.mark.dots.length || 1) : 0
                    Rectangle {
                        required property int index
                        readonly property string own: cell.mark?.dots[index] ?? ""
                        width: (cell.mark?.dots.length ?? 1) === 0 ? page.u * 1.1 : height; height: Math.max(3, Math.round(page.u * 0.2)); radius: height / 2
                        color: cell.today ? page.onAccent : own || page.look.accent
                    }
                }
            }
            QQC2.ToolTip.visible: containsMouse && QQC2.ToolTip.text !== ""
            QQC2.ToolTip.delay: 600
            QQC2.ToolTip.text: mark?.tip || small
        }
    }
}
