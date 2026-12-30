// SPDX-License-Identifier: GPL-2.0-or-later
// What is on the start page. Only Qt's own parts, so it can be looked at without KDE (test.py).
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

ColumnLayout {
    id: page
    required property var service       // home.cpp
    property Component picture          // shows an icon, by its name in "source"
    property color accent
    property color ink
    property color dim
    property real unit: 18
    property real room: 600             // height to fill
    readonly property int across: Math.max(2, Math.min(6, Math.floor(width / (unit * 13))))

    // [id, name, what for]
    readonly property var pages: [
        ["kcm_kscreen", "Display", "Resolution, Hz, HDR"], ["kcm_floppaos_sound", "Sound", "Every program, up to 200 %"], ["kcm_floppaos_mic", "Microphone", "Louder, with a level bar"],
        ["kcm_floppaos_mouse", "Mouse", "Speed, DPI, polling rate"], ["kcm_keyboard", "Keyboard", "Layout and languages"], ["kcm_floppaos_gamemode", "Game Mode", "More speed in games"],
        ["kcm_floppaos_amd", "Graphics card", "FSR, Anti-Lag, driver"], ["kcm_floppaos_fans", "Fans", "Quiet, cool, own curves"], ["kcm_floppaos_lights", "Lights", "Colors of your devices"], ["kcm_floppaos_fortnite", "Secure Boot", "Windows next to it, Fortnite"], ["kcm_floppaos_power", "Power", "Sleep, screen, start"],
        ["kcm_wallpaper", "Wallpaper", "Picture of the desktop"], ["kcm_floppaos_living", "Living desktop", "Clock and numbers"], ["kcm_floppaos_desktop", "Desktop icons", "Size and order"], ["kcm_floppaos_taskbar", "Taskbar", "Size, place, mouse, apps"], ["kcm_floppaos_clock", "Clock", "Time zones, calendar"], ["kcm_floppaos_limits", "App limits", "Memory of the browser"], ["kcm_floppaos_apps", "Apps", "Add and remove"],
        ["kcm_floppaos_internet", "Internet", "Wi-Fi and cable"], ["kcm_bluetooth", "Bluetooth", "Headsets, controllers"], ["kcm_floppaos_space", "More space", "Take some from Windows"],
        ["kcm_users", "Users", "Name, picture, password"], ["kcm_floppaos_update", "Update FloppaOS", ""], ["kcm_floppaos_about", "About this PC", "Parts and versions"]
    ].map(p => ({ id: p[0], name: p[1], what: p[0] === "kcm_floppaos_update" && service.version !== "" ? "You have " + service.version : p[2], icon: service.icon(p[0]) })).filter(p => p.icon !== "")
    readonly property int down: Math.ceil(pages.length / across)

    spacing: unit

    component Tile: Rectangle {
        radius: 10
        color: Qt.alpha(page.ink, 0.045)
        border.color: Qt.alpha(page.ink, 0.12)
    }
    component Choice: RowLayout {
        id: choice
        property string name
        property var list               // [[value, text]]
        property var now
        signal chosen(var value)
        Layout.fillWidth: true
        spacing: page.unit * 0.4
        QQC2.Label { Layout.rightMargin: page.unit * 0.4; text: choice.name; color: page.ink; font.weight: Font.DemiBold }
        Repeater {
            model: choice.list
            QQC2.AbstractButton {
                id: one
                required property var modelData
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                implicitHeight: page.unit * 2
                text: modelData[1]
                checked: modelData[0] === choice.now
                onClicked: choice.chosen(modelData[0])
                background: Rectangle {
                    radius: 8
                    color: one.checked ? Qt.alpha(page.accent, 0.18) : Qt.alpha(page.ink, one.hovered ? 0.1 : 0.05)
                    border.color: one.checked || one.visualFocus ? page.accent : Qt.alpha(page.ink, 0.12)
                    border.width: one.checked ? 2 : 1
                }
                contentItem: QQC2.Label { text: one.text; color: page.ink; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight }
            }
        }
    }

    GridLayout {
        id: grid
        Layout.fillWidth: true
        columns: page.across
        columnSpacing: page.unit * 0.7
        rowSpacing: columnSpacing
        uniformCellWidths: true
        Repeater {
            model: page.pages
            QQC2.AbstractButton {
                id: tile
                required property var modelData
                Layout.fillWidth: true
                // fills the window when there is room, and never gets too small to read
                Layout.preferredHeight: Math.max(page.unit * 5, Math.min(page.unit * 16, (page.room - low.implicitHeight - page.unit) / page.down - grid.rowSpacing))
                text: modelData.name
                Accessible.name: modelData.name + ". " + modelData.what
                onClicked: page.service.open(modelData.id)
                background: Tile {
                    color: Qt.alpha(page.ink, tile.down ? 0.13 : tile.hovered ? 0.09 : 0.045)
                    border.color: tile.visualFocus || tile.hovered ? page.accent : Qt.alpha(page.ink, 0.12)
                }
                contentItem: RowLayout {
                    spacing: page.unit * 0.8
                    Loader {
                        Layout.leftMargin: page.unit * 0.8
                        Layout.preferredWidth: Math.min(page.unit * 4, tile.height * 0.4)
                        Layout.preferredHeight: Layout.preferredWidth
                        sourceComponent: page.picture
                        onLoaded: item.source = tile.modelData.icon
                    }
                    ColumnLayout {
                        Layout.fillWidth: true
                        Layout.rightMargin: page.unit * 0.6
                        spacing: 2
                        QQC2.Label { Layout.fillWidth: true; text: tile.modelData.name; color: page.ink; font.pixelSize: page.unit * 0.95; font.weight: Font.DemiBold; elide: Text.ElideRight }
                        QQC2.Label { Layout.fillWidth: true; text: tile.modelData.what; visible: text !== ""; color: page.dim; wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight }
                    }
                }
            }
        }
    }
    Tile {
        id: low
        Layout.fillWidth: true
        implicitHeight: choices.implicitHeight + page.unit * 1.6
        GridLayout {
            id: choices
            anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: page.unit * 0.8 }
            columns: page.width > page.unit * 52 ? 2 : 1
            columnSpacing: page.unit * 2
            rowSpacing: page.unit * 0.7
            Choice {
                readonly property var steps: [[0, "Off"], [0.25, "Very fast"], [0.5, "Fast"], [1, "Normal"], [2, "Slow"]]
                name: "Animations"
                list: steps
                // KDE's slider has steps in between: the closest one is marked
                now: { const a = page.service.animation; return a <= 0 ? 0 : steps.slice(1).reduce((x, y) => Math.abs(Math.log2(y[0] / a)) < Math.abs(Math.log2(x[0] / a)) ? y : x)[0] }
                onChosen: v => page.service.animation = v
            }
            Choice {
                name: "Files open with"
                list: [[false, "Double-click"], [true, "One click"]]
                now: page.service.singleClick
                onChosen: v => page.service.singleClick = v
            }
        }
    }
}
