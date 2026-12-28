// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import io.calamares.core 1.0
import io.calamares.ui 1.0

Rectangle {
    id: bar
    height: 64      // the most Calamares allows
    color: "#0d0d0f"
    function words(label) { return String(label).replace(/&/g, "") }

    RowLayout {
        anchors { fill: parent; leftMargin: 16; rightMargin: 20 }
        spacing: 10
        FButton { quiet: true; text: bar.words(ViewManager.quitLabel); enabled: ViewManager.quitEnabled; visible: ViewManager.quitVisible; onClicked: ViewManager.quit() }
        Item { Layout.fillWidth: true }
        FButton { text: bar.words(ViewManager.backLabel); enabled: ViewManager.backEnabled; visible: ViewManager.backAndNextVisible; onClicked: ViewManager.back() }
        FButton { main: true; text: bar.words(ViewManager.nextLabel); enabled: ViewManager.nextEnabled; visible: ViewManager.backAndNextVisible; onClicked: ViewManager.next() }
    }
    // as with Calamares' own buttons
    Shortcut { sequence: "Alt+N"; context: Qt.ApplicationShortcut; enabled: ViewManager.nextEnabled && ViewManager.backAndNextVisible; onActivated: ViewManager.next() }
    Shortcut { sequence: "Alt+B"; context: Qt.ApplicationShortcut; enabled: ViewManager.backEnabled && ViewManager.backAndNextVisible; onActivated: ViewManager.back() }
}
