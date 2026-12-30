/* FloppaOS installer page "Extra apps" (Calamares notesqml module, instance extraapps).
 *
 * Sets first, single apps behind a button. Nothing is ticked and nothing is downloaded during the installation: what is ticked is
 * installed at the first start with internet, without a question. The choices go into Calamares' GlobalStorage as JSON text,
 * "floppaos_apps" (floppaos-chosen-apps.service). The floppasetup step writes them into the new system.
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import io.calamares.core 1.0

FPage {
    id: page
    title: "What do you use this PC for?"
    say: "Pick as many as you like, or none. They are installed at the first start with internet."

    readonly property var apps: [
        { pkg: "discord", name: "Discord" },
        { pkg: "floppaos-epic", name: "Epic Games" },
        { pkg: "floppa-studio", name: "Floppa Studio (test version)" },
        { pkg: "floppaos-streamchat", name: "Floppa StreamChat" },
        { pkg: "floppaos-finals-data", name: "FINALS-DATA" },
        { pkg: "floppaos-cut", name: "Floppa Cut (test version)" },
        { pkg: "floppaos-beats", name: "Floppa Beats (test version)" },
        { pkg: "floppaos-claude", name: "Claude" }
    ]
    // The same sets as in System Settings, Apps (packages/floppaos-setup/floppaos-apps); Steam is always there already, so it is only named
    readonly property var sets: [
        { name: "Gaming", picture: "gaming", say: "Steam, Discord, Epic Games", pkgs: ["discord", "floppaos-epic"] },
        { name: "Streaming", picture: "streaming", say: "Discord, Floppa Studio, Floppa StreamChat", pkgs: ["discord", "floppa-studio", "floppaos-streamchat"] },
        { name: "Making videos", picture: "videos", say: "Floppa Cut, Floppa Studio", pkgs: ["floppaos-cut", "floppa-studio"] },
        { name: "Making music", picture: "music", say: "Floppa Beats", pkgs: ["floppaos-beats"] }
    ]
    property var chosen: ({})       // set name: ticked
    property var single: ({})       // package: ticked by itself
    property bool open: false       // the single apps are shown

    function inSet(pkg) { return sets.some(function (s) { return chosen[s.name] === true && s.pkgs.indexOf(pkg) >= 0 }) }
    function has(pkg) { return single[pkg] === true || inSet(pkg) }
    function save() {
        // As JSON text: with newer Qt versions Calamares gives a JavaScript object to the Python steps as nothing.
        var all = {}
        for (var i = 0; i < apps.length; i++) all[apps[i].pkg] = has(apps[i].pkg)
        Global.insert("floppaos_apps", JSON.stringify(all))
    }
    function put(what, key, on) {
        var c = Object.assign({}, page[what])
        c[key] = on
        page[what] = c
        save()
    }
    // The page is loaded when the installer starts, so the defaults are stored even before it is shown.
    Component.onCompleted: save()

    ColumnLayout {
        Layout.fillWidth: true
        spacing: 10
        Repeater {
            model: page.sets
            FTile {
                required property var modelData
                Layout.preferredHeight: 70
                picture: modelData.picture
                text: modelData.name
                say: modelData.say
                checked: page.chosen[modelData.name] === true
                onToggled: page.put("chosen", modelData.name, checked)
            }
        }
    }
    FButton {
        Layout.alignment: Qt.AlignLeft
        text: page.open ? "Hide single apps" : "Choose single apps"
        onClicked: page.open = !page.open
    }
    Flow {
        visible: page.open
        Layout.fillWidth: true
        spacing: 8
        Repeater {
            model: page.apps
            AbstractButton {    // a small tile
                id: box
                required property var modelData
                readonly property bool on: page.has(modelData.pkg)
                implicitWidth: name.implicitWidth + 30
                implicitHeight: 36
                text: modelData.name
                enabled: !page.inSet(modelData.pkg)     // comes with a set
                onClicked: page.put("single", modelData.pkg, !on)
                Accessible.role: Accessible.CheckBox
                Accessible.name: text
                Accessible.checked: on
                background: Rectangle { radius: 18; opacity: box.enabled ? 1 : 0.6; color: box.on ? "#2a1a0c" : box.hovered ? "#1a1a1e" : "#121215"; border.color: box.on ? "#f58220" : box.visualFocus ? "#ffffff" : "#36363d" }
                contentItem: Label { id: name; text: (box.on ? "\u2713  " : "") + box.text; color: box.enabled ? "#ffffff" : "#b9b9c1"; font.pixelSize: 14; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
            }
        }
    }
    Item { Layout.fillHeight: true }
    FText { color: page.dim; font.pixelSize: 13; text: "Steam, the browser and everything else you need is already there. Add or remove apps at any time: System Settings, Apps." }
}
