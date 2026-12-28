// SPDX-License-Identifier: GPL-3.0-or-later
// First page: hello, the language, and what this PC is missing, if anything (Calamares' module welcomeq)
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import io.calamares.core 1.0
import io.calamares.ui 1.0

FPage {
    id: page
    readonly property var needs: config.requirementsModel

    Item { Layout.fillHeight: true }
    Image {
        Layout.alignment: Qt.AlignHCenter
        source: "logo.png"
        sourceSize: Qt.size(128, 128)
        Layout.preferredWidth: page.needs.satisfiedRequirements ? 128 : 72
        Layout.preferredHeight: Layout.preferredWidth
    }
    FText { horizontalAlignment: Text.AlignHCenter; text: "Welcome to FloppaOS"; font.pixelSize: 34; font.bold: true }
    FText {
        horizontalAlignment: Text.AlignHCenter
        color: page.dim
        text: "Your PC is ready in a few steps. Nothing on it changes until you press Install at the end."
    }
    ComboBox {
        id: language
        Layout.alignment: Qt.AlignHCenter
        Layout.topMargin: 14
        Layout.preferredWidth: 360
        implicitHeight: 44
        textRole: "label"
        model: config.languagesModel
        currentIndex: config.localeIndex
        onActivated: config.localeIndex = currentIndex
        Accessible.name: "Language"
        background: Rectangle { radius: 10; color: language.hovered ? "#1a1a1e" : "#121215"; border.color: language.visualFocus ? "#f58220" : "#36363d" }
        contentItem: Label { leftPadding: 16; text: language.displayText; color: "#ffffff"; font.pixelSize: 15; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight }
        delegate: ItemDelegate {
            id: choice
            required property int index
            required property string label
            width: language.width
            highlighted: language.highlightedIndex === index
            contentItem: Label { text: choice.label; color: choice.highlighted ? "#000000" : "#ffffff"; font.pixelSize: 15; verticalAlignment: Text.AlignVCenter }
            background: Rectangle { color: choice.highlighted ? "#f58220" : "#121215" }
        }
    }
    // what is missing: red stops the installation, yellow is only good to know
    ColumnLayout {
        visible: !page.needs.satisfiedRequirements
        Layout.topMargin: 10
        Layout.maximumWidth: 620
        Layout.alignment: Qt.AlignHCenter
        spacing: 8
        Repeater {
            model: config.unsatisfiedRequirements
            FCard {
                required property bool mandatory
                required property string negatedText
                edge: mandatory ? "#ff5c5c" : "#f5c542"
                head: mandatory ? "FloppaOS can't be installed yet" : "Good to know"
                say: negatedText
            }
        }
    }
    Item { Layout.fillHeight: true }
    RowLayout {
        Layout.alignment: Qt.AlignHCenter
        FButton { quiet: true; visible: config.supportUrl !== ""; text: "Get help"; onClicked: Qt.openUrlExternally(config.supportUrl) }
        FButton { quiet: true; visible: config.knownIssuesUrl !== ""; text: "Known issues"; onClicked: Qt.openUrlExternally(config.knownIssuesUrl) }
    }
}
