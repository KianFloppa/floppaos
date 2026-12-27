// SPDX-License-Identifier: GPL-2.0-or-later
// What is on the Microphone page. Only Qt's own parts, so it can be looked at without KDE (test.py).
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

ColumnLayout {
    id: page
    required property var service       // mic.cpp
    property color accent
    property color ink
    property color dim
    property color good
    property color bad
    property real unit: 18
    property bool open: true
    readonly property bool there: service.name !== ""
    // too loud: the top of the wave is cut off, and that cannot be repaired later
    property bool cut: false

    // the button that fits best to what is set, also when the slider stands in between
    readonly property int nearest: service.boost < -3 ? -1 : [0, 6, 10, 20].reduce((best, x) => Math.abs(service.boost - x) < Math.abs(service.boost - best) ? x : best, 0)
    // for some seconds not the slightest sound: the microphone itself is off, louder doesn't help then
    property bool silent: false
    Timer { id: silence; interval: 5000; running: page.open && page.there; onTriggered: page.silent = true }

    spacing: unit
    onOpenChanged: service.listening = open
    Component.onCompleted: service.listening = open
    Connections {
        target: page.service
        function onLevelChanged() { if (page.service.level > 0.0004) { page.silent = false; silence.restart() }
            if (page.service.level > 0.985) { page.cut = true; calm.restart() } }
    }
    Timer { id: calm; interval: 2500; onTriggered: page.cut = false }

    component Tile: Rectangle {
        radius: 10
        color: Qt.alpha(page.ink, 0.045)
        border.color: Qt.alpha(page.ink, 0.12)
    }

    Tile {
        Layout.fillWidth: true
        implicitHeight: now.implicitHeight + page.unit * 1.8
        ColumnLayout {
            id: now
            anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: page.unit * 0.9 }
            spacing: page.unit * 0.6
            RowLayout {
                Layout.fillWidth: true
                QQC2.Label { Layout.fillWidth: true; elide: Text.ElideRight; textFormat: Text.PlainText; text: !page.there ? "No microphone found" : page.service.all.length > 1 ? "Which microphone?" : page.service.name; color: page.ink; font.pixelSize: page.unit * 0.95; font.weight: Font.DemiBold }
                QQC2.Button { visible: page.there && page.service.muted; text: "It is muted. Switch it on"; onClicked: page.service.muted = false }
            }
            // more than one: a click takes another one, for every app
            Flow {
                Layout.fillWidth: true
                visible: page.service.all.length > 1
                spacing: page.unit * 0.5
                Repeater {
                    model: page.service.all
                    QQC2.AbstractButton {
                        id: one
                        required property var modelData
                        width: Math.min(Math.ceil(implicitWidth) + 2, now.width)
                        padding: page.unit * 0.5
                        leftPadding: page.unit * 0.8; rightPadding: leftPadding
                        text: modelData.name
                        checked: modelData.id === page.service.chosen
                        onClicked: { page.silent = false; silence.restart(); page.service.chosen = modelData.id }
                        background: Tile {
                            color: one.checked ? Qt.alpha(page.accent, 0.16) : Qt.alpha(page.ink, one.hovered ? 0.09 : 0.045)
                            border.color: one.checked || one.visualFocus ? page.accent : Qt.alpha(page.ink, 0.12)
                            border.width: one.checked ? 2 : 1
                        }
                        contentItem: QQC2.Label { text: one.text; textFormat: Text.PlainText; elide: Text.ElideRight; color: page.ink }
                    }
                }
            }
            Rectangle {
                Layout.fillWidth: true
                visible: page.there
                implicitHeight: page.unit * 0.7
                radius: height / 2
                color: Qt.alpha(page.ink, 0.12)
                Rectangle {
                    // in decibels, like ears: half the bar is a tenth as loud
                    width: parent.width * Math.max(0, Math.min(1, 1 + Math.log10(Math.max(1e-4, page.service.level)) / 2.2))
                    height: parent.height
                    radius: height / 2
                    color: page.cut ? page.bad : page.good
                    Behavior on width { NumberAnimation { duration: 70 } }
                }
            }
            QQC2.Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                color: page.cut || page.silent && page.there ? page.bad : page.dim
                text: !page.there ? "Plug one in, it shows up here by itself." : page.service.muted ? "" : page.silent ? "Nothing comes in. Is the microphone itself switched off (a button or a knob on it)?" : page.cut ? "Too loud: it is cut off and sounds scratchy. Take one step less."
                    : "Speak as loud as you do in a game. The bar may get close to the end, but not reach it."
            }
        }
    }

    GridLayout {
        Layout.fillWidth: true
        enabled: page.there
        opacity: enabled ? 1 : 0.4
        columns: page.width > page.unit * 40 ? 4 : 2
        columnSpacing: page.unit * 0.7
        rowSpacing: columnSpacing
        uniformCellWidths: true
        Repeater {
            model: [["Normal", "As the microphone is", 0], ["Louder", "Half again as loud", 6], ["Double", "Twice as loud", 10], ["Maximum", "Four times as loud", 20]]
            QQC2.AbstractButton {
                id: pick
                required property var modelData
                Layout.fillWidth: true
                Layout.fillHeight: true
                implicitHeight: words.implicitHeight + page.unit * 1.4
                text: modelData[0]
                Accessible.name: text + ". " + modelData[1]
                checked: page.there && page.nearest === modelData[2]
                onClicked: page.service.boost = modelData[2]
                background: Tile {
                    color: pick.checked ? Qt.alpha(page.accent, 0.16) : Qt.alpha(page.ink, pick.hovered ? 0.09 : 0.045)
                    border.color: pick.checked || pick.visualFocus ? page.accent : Qt.alpha(page.ink, 0.12)
                    border.width: pick.checked ? 2 : 1
                }
                contentItem: Item {
                    ColumnLayout {
                        id: words
                        anchors.centerIn: parent
                        width: parent.width - page.unit
                        spacing: 2
                        QQC2.Label { Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter; text: pick.text; color: page.ink; font.weight: Font.DemiBold }
                        QQC2.Label { Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter; text: pick.modelData[1]; color: page.dim; wrapMode: Text.Wrap }
                    }
                }
            }
        }
    }

    RowLayout {
        Layout.fillWidth: true
        enabled: page.there
        spacing: page.unit * 0.7
        QQC2.Label { text: "Exactly"; color: page.ink }
        QQC2.Slider {
            id: fine
            Layout.fillWidth: true
            Accessible.name: "Microphone volume"
            from: -20; to: 20; stepSize: 1
            wheelEnabled: false
            onMoved: page.service.boost = value
            Binding on value { when: !fine.pressed; value: page.service.boost }
        }
        QQC2.Label { Layout.preferredWidth: page.unit * 3.4; horizontalAlignment: Text.AlignRight; color: page.dim; text: (page.service.boost > 0.4 ? "+" : "") + Math.round(page.service.boost) + " dB" }
    }

    QQC2.Label {
        Layout.fillWidth: true
        wrapMode: Text.Wrap
        color: page.dim
        text: "Counts at once, in every app and game, and stays after a restart. Louder also means the noise in your room gets louder. "
            + "Discord, Steam and browsers can't turn it down any more. If a voice still gets quieter there, switch off \"Automatic Gain Control\" in that app."
    }
}
