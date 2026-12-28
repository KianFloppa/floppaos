// SPDX-License-Identifier: GPL-2.0-or-later
// What is on the About page. Only Qt's own parts, so it can be looked at without KDE (test.py).
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

ColumnLayout {
    id: page
    required property var service       // about.cpp
    property Component picture          // shows an icon, by its name in "source"
    property color ink
    property color dim
    property color good
    property color bad
    property real unit: 18

    spacing: unit

    component Tile: Rectangle {
        radius: 10
        color: Qt.alpha(page.ink, 0.045)
        border.color: Qt.alpha(page.ink, 0.12)
        Layout.fillWidth: true
    }
    component Facts: GridLayout {
        id: facts
        property var list
        property int most: 3
        property real big: 1
        Layout.fillWidth: true
        columns: Math.max(1, Math.min(most, Math.floor(page.width / (page.unit * 18))))
        columnSpacing: page.unit * 0.7
        rowSpacing: columnSpacing
        uniformCellWidths: true
        Repeater {
            model: facts.list
            Tile {
                id: fact
                required property var modelData
                Layout.fillHeight: true
                implicitHeight: words.implicitHeight + page.unit * 2 * facts.big
                ColumnLayout {
                    id: words
                    anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: page.unit }
                    spacing: page.unit * 0.25
                    QQC2.Label { text: fact.modelData[0]; color: page.dim }
                    QQC2.Label { Layout.fillWidth: true; text: fact.modelData[1]; color: fact.modelData[3] ?? page.ink; font.pixelSize: page.unit * 1.05 * facts.big; font.weight: Font.DemiBold; wrapMode: Text.Wrap }
                    QQC2.Label { Layout.fillWidth: true; text: fact.modelData[2]; visible: text !== ""; color: page.dim; wrapMode: Text.Wrap }
                }
            }
        }
    }

    Tile {
        implicitHeight: page.unit * 9
        RowLayout {
            anchors { fill: parent; leftMargin: page.unit * 1.6; rightMargin: page.unit * 1.6 }
            spacing: page.unit * 1.6
            Loader {
                Layout.preferredWidth: page.unit * 6
                Layout.preferredHeight: page.unit * 6
                sourceComponent: page.picture
                onLoaded: item.source = "floppaos"
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: page.unit * 0.2
                QQC2.Label { Layout.fillWidth: true; text: "FloppaOS " + page.service.version; color: page.ink; font.pixelSize: page.unit * 2; font.weight: Font.Bold; elide: Text.ElideRight }
                QQC2.Label { Layout.fillWidth: true; text: (page.service.updated !== "" ? "From " + page.service.updated + ". " : "") + "Made by KianFloppa."; color: page.dim; elide: Text.ElideRight }
            }
            GridLayout {
                columns: page.width > page.unit * 48 ? 4 : 1
                QQC2.Button { Layout.fillWidth: true; text: "Website"; onClicked: Qt.openUrlExternally("https://floppaos.pages.dev") }
                QQC2.Button { Layout.fillWidth: true; text: "What's new"; onClicked: Qt.openUrlExternally("https://floppaos.pages.dev/changelog/") }
                QQC2.Button {
                    id: copy
                    Layout.fillWidth: true
                    text: said.running ? "Copied" : "Copy all"
                    onClicked: { page.service.copy(); said.restart() }
                    Timer { id: said; interval: 1500 }
                }
                QQC2.Button { Layout.fillWidth: true; text: "Send feedback"; onClicked: report.open = !report.open }
            }
        }
    }
    // Only there after "Send feedback". Something doesn't work: what it is, then the whole text that would be sent, and only then it goes
    Tile {
        id: report
        property bool open: false
        visible: open
        property string step: ""            // "", "shown", "sending"
        implicitHeight: form.implicitHeight + page.unit * 2
        ColumnLayout {
            id: form
            anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: page.unit }
            spacing: page.unit * 0.6
            QQC2.Label { text: "Feedback"; color: page.ink; font.pixelSize: page.unit * 1.05; font.weight: Font.DemiBold }
            QQC2.Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                color: page.service.sent !== "" ? page.good : page.dim
                text: page.service.sent !== "" ? "Sent. Its number: " + page.service.sent + ". Tell it to whoever helps you."
                    : report.step === "" ? "Write what could be better or what happens. FloppaOS adds what helps to find it: graphics card and driver, error messages, versions, drives and screens."
                    : "This is everything that gets sent. Your name, networks, addresses and files are not in it. It is deleted after 30 days."
            }
            QQC2.TextArea {
                id: what
                visible: report.step === "" && page.service.sent === ""
                Layout.fillWidth: true
                Layout.preferredHeight: page.unit * 4.5
                placeholderText: "For example: Steam starts, but the game stays black"
                wrapMode: TextEdit.Wrap
                textFormat: TextEdit.PlainText
            }
            Rectangle {
                visible: report.step !== "" && page.service.sent === ""
                Layout.fillWidth: true
                Layout.preferredHeight: page.unit * 15
                radius: 8
                color: Qt.alpha(page.ink, 0.05)
                clip: true
                Flickable {
                    anchors { fill: parent; margins: page.unit * 0.6 }
                    contentHeight: all.implicitHeight
                    boundsBehavior: Flickable.StopAtBounds
                    QQC2.ScrollBar.vertical: QQC2.ScrollBar { }
                    Text { id: all; width: parent.width - page.unit; textFormat: Text.PlainText; wrapMode: Text.WrapAnywhere; font.family: "monospace"; font.pixelSize: page.unit * 0.68; color: page.dim; text: page.service.report || "Collecting, this takes a few seconds" }
                }
            }
            QQC2.Label { visible: page.service.unsent !== ""; Layout.fillWidth: true; wrapMode: Text.Wrap; color: page.bad; text: page.service.unsent }
            RowLayout {
                spacing: page.unit * 0.6
                QQC2.Button { visible: report.step === "" && page.service.sent === ""; enabled: what.text.trim() !== ""; text: "Next: see what gets sent"; onClicked: { report.step = "shown"; page.service.problem(what.text, "") } }
                QQC2.Button { visible: report.step !== "" && page.service.sent === ""; enabled: page.service.report !== "" && report.step !== "sending"; text: report.step === "sending" ? "Sending" : "Send"; highlighted: true; onClicked: { report.step = "sending"; page.service.problem("", page.service.report) } }
                QQC2.Button { visible: report.step !== "" && page.service.sent === ""; text: "Back"; onClicked: report.step = "" }
            }
        }
        Connections { target: page.service; function onChanged() { if (page.service.unsent !== "" && report.step === "sending") report.step = "shown" } }
    }
    Facts { list: page.service.parts; big: 1.15 }
    Facts {
        visible: page.service.drives.length > 0
        most: 4
        list: page.service.drives.map(d => [d[0], d[1] === "good" ? "Healthy" : d[1] === "bad" ? "Failing: copy your files now" : "Says nothing about its health", d[2], d[1] === "good" ? page.good : d[1] === "bad" ? page.bad : page.ink])
    }
    Facts { list: page.service.software; most: 4 }
}
