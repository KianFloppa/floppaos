// SPDX-License-Identifier: GPL-3.0-or-later
// One battery: what it belongs to, how full it is. A click opens what else is known
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

QQC2.AbstractButton {
    id: cell
    required property Look look
    required property var one
    property bool open: false
    readonly property real u: look.u
    readonly property var pictures: ({ pc: "computer-laptop", ups: "battery-ups", mouse: "input-mouse", keyboard: "input-keyboard", headset: "audio-headset", headphones: "audio-headphones", audio: "audio-speakers", gamepad: "input-gamepad", tablet: "input-tablet", phone: "smartphone", touchpad: "input-touchpad", remote: "input-tvremote", watch: "clock" })
    readonly property bool opens: (one.details ?? []).length > 0
    Layout.fillWidth: true
    implicitHeight: all.implicitHeight + u * 0.7
    padding: u * 0.35; leftPadding: u * 0.55; rightPadding: leftPadding
    onClicked: if (opens) open = !open
    Accessible.name: one.name
    Accessible.description: number.text + " " + (one.says ?? "")
    background: Rectangle { radius: cell.u * 0.4; color: Qt.alpha(cell.look.ink, cell.opens && cell.hovered ? 0.1 : 0.06); border.width: cell.visualFocus ? 2 : 0; border.color: cell.look.accent }
    contentItem: ColumnLayout {
        id: all
        spacing: cell.u * 0.3
        RowLayout {
            spacing: cell.u * 0.55
            Loader { Layout.preferredWidth: Math.round(cell.u * 1.3); Layout.preferredHeight: Layout.preferredWidth; sourceComponent: cell.look.picture; onLoaded: item.source = Qt.binding(() => (cell.pictures[cell.one.kind] ?? "battery") + "-symbolic") }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: cell.u * 0.18
                RowLayout {
                    QQC2.Label { Layout.fillWidth: true; text: cell.one.name; textFormat: Text.PlainText; elide: Text.ElideRight; color: cell.look.ink; font.pixelSize: cell.u * 0.8; font.weight: Font.DemiBold }
                    QQC2.Label { id: number; text: typeof cell.one.percent === "number" ? cell.one.percent + " %" : ""; color: cell.one.low ? cell.look.hot : cell.look.ink; font.pixelSize: cell.u * 0.8; font.weight: Font.DemiBold }
                }
                Rectangle {
                    visible: number.text !== ""
                    Layout.fillWidth: true
                    implicitHeight: Math.round(cell.u * 0.24); radius: height / 2
                    color: Qt.alpha(cell.look.ink, 0.14)
                    Rectangle { width: parent.width * (cell.one.percent ?? 0) / 100; height: parent.height; radius: parent.radius; color: cell.one.low ? cell.look.hot : cell.one.charging ? cell.look.accent : cell.look.ink }
                }
                QQC2.Label { Layout.fillWidth: true; visible: text !== ""; text: cell.one.says ?? ""; textFormat: Text.PlainText; elide: Text.ElideRight; color: cell.one.low && number.text === "" ? cell.look.hot : cell.look.dim; font.pixelSize: cell.u * 0.68 }
            }
        }
        GridLayout {
            visible: cell.open && cell.opens
            Layout.leftMargin: cell.u * 1.85
            columns: 2
            columnSpacing: cell.u * 0.8; rowSpacing: cell.u * 0.12
            Repeater {
                model: cell.open ? (cell.one.details ?? []).length * 2 : 0
                QQC2.Label { required property int index; text: cell.one.details?.[Math.floor(index / 2)]?.[index % 2] ?? ""; textFormat: Text.PlainText; color: index % 2 ? cell.look.ink : cell.look.dim; font.pixelSize: cell.u * 0.7 }
            }
        }
    }
}
