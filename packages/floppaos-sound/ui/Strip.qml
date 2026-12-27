// SPDX-License-Identifier: GPL-3.0-or-later
// One device or one program: picture (a click mutes), name, percent, slider. A click on the name opens what is below it
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

Item {
    id: row
    required property Look look
    required property var one           // from the core
    property string icon
    property string kind                // out, in, app, rec
    property real most: 100
    property real level: 0
    property string below               // small words next to the name
    property bool opens: false
    property bool open: false
    property bool big: false
    default property alias more: inside.data
    signal tell(string line)
    readonly property real u: look.u
    readonly property bool off: !!one.muted

    implicitHeight: all.implicitHeight
    Layout.fillWidth: true

    ColumnLayout {
        id: all
        width: parent.width
        spacing: row.u * 0.15
        RowLayout {
            Layout.fillWidth: true
            spacing: row.u * 0.7
            QQC2.AbstractButton {
                id: mute
                Layout.preferredWidth: row.u * (row.big ? 2.3 : 2); Layout.preferredHeight: Layout.preferredWidth
                Accessible.name: (row.off ? "Sound on: " : "Mute ") + row.one.name
                onClicked: row.tell(`mute ${row.kind} ${row.one.id} ${row.off ? 0 : 1}`)
                background: Rectangle { radius: width * 0.26; color: Qt.alpha(row.look.ink, mute.down ? 0.2 : mute.hovered ? 0.13 : 0.06); border.width: mute.visualFocus ? 2 : 0; border.color: row.look.accent }
                contentItem: Item {
                    Loader { anchors.centerIn: parent; width: parent.width * 0.86; height: width; sourceComponent: row.look.picture; opacity: row.off ? 0.35 : 1; onLoaded: item.source = Qt.binding(() => row.icon) }
                    Rectangle { visible: row.off; anchors.centerIn: parent; width: parent.width * 1.02; height: Math.max(2, row.u * 0.13); radius: height / 2; rotation: -45; color: row.look.hot }
                }
                QQC2.ToolTip.visible: hovered; QQC2.ToolTip.delay: 600; QQC2.ToolTip.text: row.off ? "Sound on" : "Mute"
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 0
                RowLayout {
                    Layout.fillWidth: true
                    spacing: row.u * 0.4
                    QQC2.AbstractButton {
                        id: title
                        Layout.fillWidth: true
                        enabled: row.opens
                        opacity: 1
                        Accessible.name: row.one.name
                        onClicked: row.open = !row.open
                        background: null
                        padding: 0
                        contentItem: RowLayout {
                            spacing: row.u * 0.35
                            QQC2.Label { Layout.preferredWidth: Math.min(Math.ceil(implicitWidth) + 1, title.width - row.u * 1.1); text: row.one.name; textFormat: Text.PlainText; elide: Text.ElideRight; color: title.hovered && row.opens ? row.look.accent : row.look.ink; font.pixelSize: row.u * (row.big ? 0.86 : 0.8); font.weight: Font.DemiBold }
                            Canvas {
                                visible: row.opens
                                implicitWidth: row.u * 0.55; implicitHeight: row.u * 0.35
                                rotation: row.open ? 180 : 0
                                Behavior on rotation { NumberAnimation { duration: 120 } }
                                onPaint: { const c = getContext("2d"); c.reset(); c.strokeStyle = row.look.dim; c.lineWidth = Math.max(1.5, row.u * 0.09); c.beginPath(); c.moveTo(1, 1); c.lineTo(width / 2, height - 1.5); c.lineTo(width - 1, 1); c.stroke() }
                            }
                            QQC2.Label { Layout.fillWidth: true; visible: text !== ""; text: row.below; textFormat: Text.PlainText; elide: Text.ElideRight; color: row.look.dim; font.pixelSize: row.u * 0.7 }
                            Item { Layout.fillWidth: true; visible: row.below === "" }
                        }
                    }
                    QQC2.AbstractButton {
                        id: number
                        Accessible.name: "Back to 100 %"
                        enabled: row.one.can_change !== false
                        opacity: 1
                        padding: 0
                        background: null
                        onClicked: bar.to(100)
                        contentItem: QQC2.Label { text: row.off ? "Muted" : Math.round(bar.shown) + " %"; color: row.off || bar.shown > 100 ? row.look.hot : number.hovered ? row.look.accent : row.look.dim; font.pixelSize: row.u * 0.76; font.weight: Font.DemiBold; horizontalAlignment: Text.AlignRight }
                        QQC2.ToolTip.visible: hovered && Math.round(bar.shown) !== 100; QQC2.ToolTip.delay: 600; QQC2.ToolTip.text: "Click for 100 %"
                    }
                }
                Bar {
                    id: bar
                    Layout.fillWidth: true
                    look: row.look
                    enabled: row.one.can_change !== false
                    opacity: enabled ? 1 : 0.4
                    name: "Volume of " + row.one.name
                    value: row.one.volume ?? 0
                    most: row.most
                    level: row.level
                    off: row.off
                    onMoved: to => {
                        if (row.off && to > 0) row.tell(`mute ${row.kind} ${row.one.id} 0`)
                        row.tell(`volume ${row.kind} ${row.one.id} ${to}`)
                    }
                }
            }
        }
        Item {
            Layout.fillWidth: true
            implicitHeight: row.open ? inside.implicitHeight + row.u * 0.4 : 0
            visible: implicitHeight > 0
            clip: true
            Behavior on implicitHeight { NumberAnimation { duration: 130; easing.type: Easing.OutCubic } }
            ColumnLayout { id: inside; anchors { left: parent.left; right: parent.right; top: parent.top; topMargin: row.u * 0.2; leftMargin: row.u * 2.7 }
                spacing: row.u * 0.35 }
        }
    }
}
