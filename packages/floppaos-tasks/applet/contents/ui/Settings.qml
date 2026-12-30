// SPDX-License-Identifier: GPL-3.0-or-later
// Every setting of the taskbar. The usual ones are also on the page Taskbar in System Settings
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kcmutils as KCM
import org.kde.kirigami as Kirigami
import org.kde.plasma.plasmoid

KCM.SimpleKCM {
    id: page
    readonly property bool always_: Plasmoid.pluginName === "org.kde.plasma.taskmanager"
    readonly property bool names: always_ || named.checked
    property alias cfg_names: named.checked

    property alias cfg_showToolTips: pictures.checked
    property alias cfg_highlightWindows: alone.checked
    property alias cfg_tooltipControls: music.checked
    property alias cfg_indicateAudioStreams: ear.checked
    property alias cfg_interactiveMute: mute.checked
    property alias cfg_taskHoverEffect: light.checked
    property alias cfg_fill: fill.checked
    property alias cfg_iconSpacing: space.at
    property alias cfg_maxStripes: rows.value
    property alias cfg_forceStripes: always.checked
    property alias cfg_taskMaxWidth: wide.at
    property alias cfg_maxTextLines: lines.value
    property alias cfg_groupingStrategy: group.at
    property alias cfg_onlyGroupWhenFull: full.checked
    property alias cfg_groupedTaskVisualization: several.at
    property alias cfg_sortingStrategy: sort.at
    property alias cfg_separateLaunchers: apart.checked
    property alias cfg_minimizeActiveTaskOnClick: again.checked
    property alias cfg_middleClickAction: middle.at
    property alias cfg_wheelEnabled: wheel.at
    property alias cfg_wheelSkipMinimized: skip.checked
    property alias cfg_showOnlyCurrentScreen: here.checked
    property alias cfg_showOnlyCurrentDesktop: desk.checked
    property alias cfg_showOnlyMinimized: small.checked
    property alias cfg_unhideOnAttention: back.checked
    property alias cfg_reverseMode: reverse.checked
    property alias cfg_showKill: kill.checked

    // a choice of words for a number
    component Choice: QQC2.ComboBox {
        property int at: 0
        property var values: model.map((m, i) => i)
        Layout.preferredWidth: Kirigami.Units.gridUnit * 16
        currentIndex: Math.max(0, values.indexOf(at))
        onActivated: i => at = values[i]
    }

    Kirigami.FormLayout {
        Kirigami.Separator { Kirigami.FormData.isSection: true; Kirigami.FormData.label: "Look" }
        QQC2.CheckBox { id: named; visible: !page.always_; text: "Names next to the icons" }
        Choice { id: space; Kirigami.FormData.label: "Room between icons:"; model: ["Small", "Normal", "Large"]; values: [0, 1, 3] }
        Choice { id: wide; visible: page.names; Kirigami.FormData.label: "Width of an app:"; model: ["Narrow", "Medium", "Wide"] }
        QQC2.SpinBox { id: lines; visible: page.names; Kirigami.FormData.label: "Lines of a name:"; from: 0; to: 5; textFromValue: v => v === 0 ? "As many as fit" : v }
        QQC2.SpinBox { id: rows; Kirigami.FormData.label: "Rows of icons:"; from: 1; to: 6 }
        QQC2.CheckBox { id: always; enabled: rows.value > 1; text: "All rows, also when one is enough" }
        QQC2.CheckBox { id: light; text: "The app under the mouse is brighter" }
        QQC2.CheckBox { id: ear; text: "Show a sign on apps that can be heard" }
        QQC2.CheckBox { id: mute; enabled: ear.checked; text: "A click on that sign turns the sound off" }
        QQC2.CheckBox { id: fill; text: "Take all the room on the taskbar" }
        QQC2.CheckBox { id: reverse; text: "Start from the other end" }

        Kirigami.Separator { Kirigami.FormData.isSection: true; Kirigami.FormData.label: "Mouse over an app" }
        QQC2.CheckBox { id: pictures; text: "Show pictures of its windows" }
        QQC2.CheckBox { id: alone; text: "Show the window under the mouse alone on the screen" }
        QQC2.CheckBox { id: music; text: "Show what it plays and how loud it is" }

        Kirigami.Separator { Kirigami.FormData.isSection: true; Kirigami.FormData.label: "Windows of one app" }
        Choice { id: group; Kirigami.FormData.label: "Several windows:"; model: ["Each on its own", "Together"] }
        QQC2.CheckBox { id: full; visible: page.names; enabled: group.at === 1; text: "Together only when there is no more room" }
        Choice { id: several; enabled: group.at === 1; Kirigami.FormData.label: "A click on them:"; model: ["Goes to the next window", "Shows the previews", "Shows all windows side by side", "Shows a list"] }
        Choice { id: sort; Kirigami.FormData.label: "Order:"; model: ["As I put them", "By name", "By desktop"]; values: [1, 2, 3] }
        QQC2.CheckBox { id: apart; visible: page.names; text: "Pinned apps that do not run stand on the left" }

        Kirigami.Separator { Kirigami.FormData.isSection: true; Kirigami.FormData.label: "Mouse buttons" }
        QQC2.CheckBox { id: again; text: "A click on the app in front minimizes it" }
        Choice { id: middle; Kirigami.FormData.label: "Middle click:"; model: ["Nothing", "Close", "New window", "Minimize or show", "Together or on their own", "Bring to this desktop"] }
        Choice { id: wheel; Kirigami.FormData.label: "Mouse wheel:"; model: ["Nothing", "Goes through all windows", "Goes through the windows of the app", "Makes the app louder or quieter"] }
        QQC2.CheckBox { id: skip; enabled: wheel.at === 1 || wheel.at === 2; text: "Leave out minimized windows" }
        QQC2.CheckBox { id: kill; text: "Kill in the menu of an app, for apps that hang" }

        Kirigami.Separator { Kirigami.FormData.isSection: true; Kirigami.FormData.label: "Which windows" }
        QQC2.CheckBox { id: here; text: "Only those on this monitor" }
        QQC2.CheckBox { id: desk; text: "Only those on this desktop" }
        QQC2.CheckBox { id: small; text: "Only minimized ones" }
        QQC2.CheckBox { id: back; text: "A hidden taskbar comes back when a window asks for something" }
    }
}
