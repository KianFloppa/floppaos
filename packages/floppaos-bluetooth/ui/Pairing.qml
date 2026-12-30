// SPDX-License-Identifier: GPL-3.0-or-later
// A device that is being paired: what is going on, and what it wants to know
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

Rectangle {
    id: card
    required property Look look
    property var one: null              // "pair" from the core
    signal answered(var what)
    signal cancelled()
    readonly property real u: look.u
    readonly property string step: one?.step ?? ""
    readonly property string name: one?.name ?? ""
    readonly property bool asks: step === "type" || step === "pin"
    readonly property string says: ({
        pairing: `Pairing with ${name}`,
        connecting: `Paired. Connecting to ${name}`,
        confirm: `Does ${name} show the same number?`,
        show: one?.kind === "keyboard" ? `Type this on ${name}, then press Enter there.` : `Type this code on ${name}.`,
        type: `Type the number that ${name} shows.`,
        pin: `${name} wants a code. It is in its manual, often 0000 or 1234.`,
        allow: `${name} wants to ${one?.wants || "connect to this PC"}.`
    })[step] ?? ""
    implicitHeight: all.implicitHeight + u * 1.2
    radius: u * 0.4
    color: Qt.alpha(look.accent, 0.1)
    border.color: Qt.alpha(look.accent, 0.5)
    onStepChanged: field.clear()
    function give() { if (field.good) answered(field.text.trim()) }

    ColumnLayout {
        id: all
        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: card.u * 0.7; rightMargin: card.u * 0.6 }
        spacing: card.u * 0.5
        RowLayout {
            Layout.fillWidth: true
            spacing: card.u * 0.6
            Item {
                Layout.preferredWidth: Math.round(card.u * 1.25); Layout.preferredHeight: Layout.preferredWidth
                readonly property bool turns: card.step === "pairing" || card.step === "connecting"
                Spin { anchors.fill: parent; visible: parent.turns; color: card.look.accent }
                Kind { anchors.fill: parent; visible: !parent.turns; look: card.look; kind: card.one?.kind ?? "" }
            }
            QQC2.Label { Layout.fillWidth: true; text: card.says; textFormat: Text.PlainText; wrapMode: Text.Wrap; color: card.look.ink; font.pixelSize: card.u * 0.78 }
            Push { visible: ["pairing", "connecting", "show"].includes(card.step); look: card.look; text: "Cancel"; Accessible.name: "Cancel the pairing"; onClicked: card.cancelled() }
        }
        // the number, in two halves so that it is easy to compare. What was typed already is dark
        Row {
            id: number
            readonly property string code: card.one?.code ?? ""
            visible: card.step === "confirm" || card.step === "show"
            Layout.alignment: Qt.AlignHCenter
            Accessible.role: Accessible.StaticText
            Accessible.name: code
            Repeater {
                model: number.visible ? number.code.length : 0
                QQC2.Label {
                    required property int index
                    text: number.code[index] ?? ""
                    textFormat: Text.PlainText
                    rightPadding: number.code.length === 6 && index === 2 ? card.u * 0.7 : card.u * 0.12
                    color: card.look.ink
                    opacity: card.step === "show" && index < (card.one?.entered ?? 0) ? 0.35 : 1
                    font.pixelSize: Math.min(card.u * 1.9, card.width / (number.code.length + 3) * 1.5)
                    font.weight: Font.DemiBold
                }
            }
        }
        RowLayout {
            visible: card.asks || card.step === "confirm" || card.step === "allow"
            Layout.fillWidth: true
            spacing: card.u * 0.35
            Field {
                id: field
                readonly property bool good: card.step === "type" ? /^[0-9]{1,6}$/.test(text.trim()) : text.trim().length > 0
                objectName: "code"
                visible: card.asks
                onVisibleChanged: if (visible) forceActiveFocus()
                Layout.fillWidth: true
                look: card.look
                placeholderText: card.step === "type" ? "Number" : "Code"
                Accessible.name: placeholderText
                maximumLength: card.step === "type" ? 6 : 16
                inputMethodHints: (card.step === "type" ? Qt.ImhDigitsOnly : 0) | Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase
                onAccepted: card.give()
                Keys.onEscapePressed: card.cancelled()
            }
            Item { visible: !card.asks; Layout.fillWidth: true }
            Push { visible: card.asks; look: card.look; main: true; implicitHeight: card.u * 2; text: "OK"; enabled: field.good; onClicked: card.give() }
            Push { visible: card.asks; look: card.look; implicitHeight: card.u * 2; text: "Cancel"; onClicked: card.cancelled() }
            Push { visible: !card.asks; onVisibleChanged: if (visible) forceActiveFocus(); look: card.look; main: true; text: card.step === "confirm" ? "Yes, the same" : "Allow"; Keys.onReturnPressed: click(); onClicked: card.answered(true) }
            Push { visible: !card.asks; look: card.look; text: card.step === "confirm" ? "No" : "Do not allow"; onClicked: card.answered(false) }
        }
    }
}
