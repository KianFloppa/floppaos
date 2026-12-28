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

Pane {
    id: page

    readonly property var apps: [
        { pkg: "discord", name: "Discord" },
        { pkg: "floppaos-epic", name: "Epic Games" },
        { pkg: "floppa-studio", name: "Floppa Studio (streaming, test version)" },
        { pkg: "floppaos-streamchat", name: "Floppa StreamChat (chat for streamers)" },
        { pkg: "floppaos-finals-data", name: "FINALS-DATA (stats for THE FINALS)" },
        { pkg: "floppaos-cut", name: "Floppa Cut (video editor, test version)" },
        { pkg: "floppaos-claude", name: "Claude" },
        { pkg: "wine", name: "Wine (Windows programs, about 1 GB)" }
    ]
    // The same sets as in System Settings, Apps (packages/floppaos-setup/floppaos-apps); Steam is always there
    readonly property var sets: [
        { name: "Gaming", say: "Discord, Epic Games", pkgs: ["discord", "floppaos-epic"] },
        { name: "THE FINALS", say: "Discord, FINALS-DATA", pkgs: ["discord", "floppaos-finals-data"] },
        { name: "Streaming", say: "Discord, Floppa Studio, Floppa StreamChat", pkgs: ["discord", "floppa-studio", "floppaos-streamchat"] },
        { name: "Making videos", say: "Floppa Cut, Floppa Studio", pkgs: ["floppaos-cut", "floppa-studio"] }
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
        Global.insert("floppaos_setup", JSON.stringify({ "launcher": false, "pin": false, "wine": false }))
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
        anchors.fill: parent
        spacing: 6

        Label {
            Layout.fillWidth: true
            font.bold: true
            text: "What do you use this PC for?"
        }
        Label {
            Layout.fillWidth: true
            Layout.bottomMargin: 12
            wrapMode: Text.WordWrap
            text: "Tick what fits, or nothing. The apps are installed at the first start with internet."
        }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 4
            Repeater {
                model: page.sets
                CheckBox {
                    required property var modelData
                    text: modelData.name + ": " + modelData.say
                    checked: page.chosen[modelData.name] === true
                    onToggled: page.put("chosen", modelData.name, checked)
                }
            }
        }
        Button {
            Layout.topMargin: 12
            text: page.open ? "Hide single apps" : "Choose single apps"
            onClicked: page.open = !page.open
        }
        GridLayout {
            visible: page.open
            Layout.fillWidth: true
            columns: page.width > 620 ? 2 : 1
            columnSpacing: 24
            rowSpacing: 4
            Repeater {
                model: page.apps
                CheckBox {
                    id: box
                    required property var modelData
                    text: modelData.name
                    enabled: !page.inSet(modelData.pkg)     // comes with a set
                    onToggled: page.put("single", modelData.pkg, checked)
                    // a click ends a plain binding, this one stays
                    Binding { target: box; property: "checked"; value: page.has(box.modelData.pkg) }
                }
            }
        }

        Item { Layout.fillHeight: true }

        Label {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            opacity: 0.75
            text: "Steam and everything else you need is already there. You can add and remove apps at any time: System Settings, Apps."
        }
    }
}
