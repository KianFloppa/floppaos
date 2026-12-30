// SPDX-License-Identifier: GPL-3.0-or-later
// All settings of the icons. The most used ones are also in System Settings, "Desktop icons"
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kcmutils as KCM
import org.kde.kirigami as Kirigami

KCM.SimpleKCM {
    property alias cfg_iconSize: size.currentIndex
    property alias cfg_labelWidth: room.currentIndex
    property alias cfg_textLines: lines.value
    property int cfg_sortMode
    readonly property var orders: [-1, 0, 1, 6, 2]     // KDE's numbers
    property alias cfg_sortDesc: down.checked
    property alias cfg_sortDirsFirst: dirs.checked
    property alias cfg_arrangement: order.currentIndex
    property alias cfg_alignment: side.currentIndex
    property alias cfg_locked: locked.checked
    property alias cfg_previews: previews.checked
    property alias cfg_toolTips: tips.checked
    property alias cfg_renameInline: inline_.checked
    property alias cfg_useTypeAhead: typing.checked
    property alias cfg_showHiddenFiles: hidden.checked
    property alias cfg_filterMode: filter.currentIndex
    property alias cfg_filterPattern: pattern.text
    property alias cfg_url: folder.text

    Kirigami.FormLayout {
        QQC2.ComboBox { id: size; Kirigami.FormData.label: "Size:"; model: ["Tiny", "Very small", "Small", "Medium", "Large", "Very large", "Huge"] }
        QQC2.ComboBox { id: room; Kirigami.FormData.label: "Room for the names:"; model: ["Little", "Normal", "Much"] }
        QQC2.SpinBox { id: lines; Kirigami.FormData.label: "Lines of a name:"; from: 1; to: 5 }
        QQC2.ComboBox { id: sort; Kirigami.FormData.label: "Order:"; model: ["As I put them", "Name", "Size", "Type", "Date"]; currentIndex: Math.max(0, orders.indexOf(cfg_sortMode)); onActivated: n => cfg_sortMode = orders[n] }
        QQC2.CheckBox { id: down; text: "The other way round"; enabled: sort.currentIndex > 0 }
        QQC2.CheckBox { id: dirs; text: "Folders first" }
        QQC2.ComboBox { id: order; Kirigami.FormData.label: "Fill:"; model: ["Rows", "Columns"] }
        QQC2.ComboBox { id: side; Kirigami.FormData.label: "Begin:"; model: ["On the left", "On the right"] }
        Item { Kirigami.FormData.isSection: true }
        QQC2.CheckBox { id: locked; text: "Lock the places of the icons" }
        QQC2.CheckBox { id: previews; text: "Small pictures of files" }
        QQC2.CheckBox { id: tips; text: "Details when the mouse is on an icon" }
        QQC2.CheckBox { id: inline_; text: "A second click on the name changes it" }
        QQC2.CheckBox { id: typing; text: "Typing looks for an icon, not in the search" }
        Item { Kirigami.FormData.isSection: true }
        QQC2.TextField { id: folder; Kirigami.FormData.label: "Folder:"; Layout.minimumWidth: Kirigami.Units.gridUnit * 16 }
        QQC2.CheckBox { id: hidden; text: "Hidden files too" }
        QQC2.ComboBox { id: filter; Kirigami.FormData.label: "Show:"; model: ["All files", "Only files like this", "No files like this"] }
        QQC2.TextField { id: pattern; enabled: filter.currentIndex > 0; placeholderText: "*.txt *.png"; Layout.minimumWidth: Kirigami.Units.gridUnit * 16 }
    }
}
