// SPDX-License-Identifier: GPL-3.0-or-later
// The last page before anything happens (Calamares' module summaryq): every choice on one screen, the disk most of all
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import io.calamares.core 1.0
import io.calamares.ui 1.0

FPage {
    id: page
    title: "Ready to install"
    say: "Check it once more. After you press Install, the changes to the disk can't be undone."

    property var apps: []
    property string who
    property string pc
    readonly property var names: ({ "discord": "Discord", "floppaos-epic": "Epic Games", "floppa-studio": "Floppa Studio", "floppaos-streamchat": "Floppa StreamChat",
        "floppaos-finals-data": "FINALS-DATA", "floppaos-cut": "Floppa Cut", "floppaos-beats": "Floppa Beats", "floppaos-claude": "Claude" })
    function look() {
        var list = [], ticked = {}
        try { ticked = JSON.parse(Global.value("floppaos_apps") || "{}") } catch (e) {}
        for (var p in names) if (ticked[p] === true) list.push(names[p])
        apps = list
        who = Global.value("username") || ""
        pc = Global.value("hostname") || ""
    }
    // this module does not tell its page when it is shown, but it collects everything anew each time
    Connections { target: config.summaryModel; function onModelReset() { page.look() } }
    Component.onCompleted: look()

    ScrollView {
        id: scroll
        Layout.fillWidth: true
        Layout.fillHeight: true
        clip: true
        contentWidth: availableWidth
        ColumnLayout {
            width: scroll.availableWidth
            spacing: 10
            Repeater {
                model: config.summaryModel
                FCard {
                    required property string title
                    required property string message
                    head: title
                    say: message.replace(/(<br ?\/?>)\s*\./g, "$1")     // Calamares puts a lost full stop there
                    format: Text.StyledText
                }
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 10
                FCard { Layout.fillHeight: true; Layout.preferredWidth: 1; visible: page.who !== ""; head: "Your account"; say: page.who + " on " + page.pc }
                FCard { Layout.fillHeight: true; Layout.preferredWidth: 1; head: "Apps"; say: page.apps.length ? page.apps.join(", ") + ". Installed at the first start with internet." : "Only the basics. You can add more at any time." }
            }
        }
    }
}
