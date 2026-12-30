// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.floppaos.tray
import org.kde.kcmutils as KCM
import org.kde.kirigami as Kirigami
import org.kde.plasma.plasmoid

KCM.SimpleKCM {
    id: root
    property var cfg_shownItems: []
    property var cfg_hiddenItems: []
    property var cfg_extraItems: []
    property var cfg_disabledStatusNotifiers: []
    property alias cfg_showAllItems: all.checked
    property alias cfg_scaleIconsToFit: fit.checked
    property alias cfg_reverseIconOrder: turned.checked
    property int cfg_iconSpacing: 2

    Tray { id: core }
    Applets { id: panels }
    ColumnLayout {
    spacing: Kirigami.Units.largeSpacing
    Kirigami.FormLayout {
        Layout.fillWidth: true
        QQC2.CheckBox { id: all; text: "Show all icons, nothing behind the arrow" }
        QQC2.CheckBox { id: fit; text: "Icons as large as the taskbar" }
        QQC2.CheckBox { id: turned; text: "The other way round" }
        QQC2.ComboBox {
            Kirigami.FormData.label: "Room between icons:"
            readonly property var steps: [1, 2, 6]
            model: ["Small", "Normal", "Large"]
            currentIndex: Math.max(0, steps.indexOf(root.cfg_iconSpacing))
            onActivated: i => root.cfg_iconSpacing = steps[i]
        }
    }
        TrayPage {
            Layout.fillWidth: true
            look: Look { u: Kirigami.Units.gridUnit * 1.05; accent: Kirigami.Theme.highlightColor; ink: Kirigami.Theme.textColor; dim: Kirigami.Theme.disabledTextColor; picture: Component { Kirigami.Icon { fallback: "application-x-executable" } } }
            tray: core
            everything: all.checked
            entries: {
                // KDE's that one of ours stands for, only as long as it is switched on
                const all = panels.all(), twice = p => all.some(o => o.replaces.includes(p.id)) && !root.cfg_extraItems.includes(p.id)
                const l = all.filter(p => !twice(p)).map(p => ({ id: p.id, title: p.title, kind: "applet", icon: { name: p.icon, file: "" } })), had = {}
                for (const i of core.items) if (i.kind === "app" && i.id && !had[i.id]) { had[i.id] = true; l.push({ id: i.id, title: i.title, kind: "app", icon: i.icon }) }
                return l.sort((a, b) => String(a.title || a.id).localeCompare(String(b.title || b.id)))
            }
            shown: root.cfg_shownItems; hidden: root.cfg_hiddenItems; off: root.cfg_disabledStatusNotifiers; on: root.cfg_extraItems
            onChanged: { root.cfg_shownItems = shown; root.cfg_hiddenItems = hidden; root.cfg_disabledStatusNotifiers = off; root.cfg_extraItems = on }
        }
    }
}
