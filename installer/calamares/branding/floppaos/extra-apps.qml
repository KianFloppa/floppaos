/* FloppaOS installer page "Extra apps" (Calamares notesqml module, instance extraapps).
 *
 * Nothing is ticked and nothing is downloaded during the installation: what is ticked is installed at the first start with
 * internet. The choices go into Calamares' GlobalStorage as JSON text, "floppaos_apps" (floppaos-chosen-apps.service) and
 * "floppaos_setup" (Wine, by setup/floppa-setup.py). The floppasetup step writes them into the new system.
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import io.calamares.core 1.0

Pane {
    id: page

    function save() {
        // As JSON text: with newer Qt versions Calamares gives a JavaScript object to the Python steps as nothing.
        var apps = {}, wine = false
        for (var i = 0; i < optional.count; i++) {
            var box = optional.itemAt(i)
            if (box.pkg === "wine") wine = box.checked
            else apps[box.pkg] = box.checked
        }
        Global.insert("floppaos_setup", JSON.stringify({ "launcher": false, "pin": false, "wine": wine }))
        Global.insert("floppaos_apps", JSON.stringify(apps))
    }
    // The page is loaded when the installer starts, so the defaults are stored even before it is shown.
    Component.onCompleted: save()

    ColumnLayout {
        anchors.fill: parent
        spacing: 6

        Label {
            Layout.fillWidth: true
            font.bold: true
            text: "Extra apps, if you like"
        }
        Label {
            Layout.fillWidth: true
            Layout.bottomMargin: 12
            wrapMode: Text.WordWrap
            text: "Steam and everything else you need is already there. What you tick here is installed at the first start with internet."
        }
        GridLayout {
            Layout.fillWidth: true
            columns: page.width > 620 ? 2 : 1
            columnSpacing: 24
            rowSpacing: 4
            Repeater {
                id: optional
                model: [
                    { pkg: "discord", name: "Discord" },
                    { pkg: "floppaos-epic", name: "Epic Games" },
                    { pkg: "floppa-studio", name: "Floppa Studio (streaming, test version)" },
                    { pkg: "floppaos-streamchat", name: "Floppa StreamChat (chat for streamers)" },
                    { pkg: "floppaos-finals-data", name: "FINALS DATA (stats for THE FINALS)" },
                    { pkg: "floppaos-claude", name: "Claude" },
                    { pkg: "lact", name: "GPU settings (LACT)" },
                    { pkg: "wine", name: "Wine (Windows programs, about 1 GB)" }
                ]
                CheckBox {
                    required property var modelData
                    property string pkg: modelData.pkg
                    text: modelData.name
                    onToggled: page.save()
                }
            }
        }

        Item { Layout.fillHeight: true }

        Label {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            opacity: 0.75
            text: "You can add and remove apps at any time: System Settings, Apps."
        }
    }
}
