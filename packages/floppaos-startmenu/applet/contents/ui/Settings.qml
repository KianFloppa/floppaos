// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.floppaos.startmenu
import org.kde.kcmutils as KCM
import org.kde.kirigami as Kirigami

KCM.SimpleKCM {
    id: root
    property alias cfg_numberColumns: columns.value
    property alias cfg_showRecentDocuments: recents.checked
    Start { id: start }
    Kirigami.FormLayout {
        QQC2.SpinBox { id: columns; Kirigami.FormData.label: "Pinned apps in a row:"; from: 3; to: 10 }
        QQC2.CheckBox { id: recents; text: "Show recent files" }
        Repeater {
            model: start.state.hidden ?? []
            RowLayout {
                required property int index
                required property var modelData
                Kirigami.FormData.label: index ? "" : "Hidden apps:"
                QQC2.Label { text: modelData.name; textFormat: Text.PlainText }
                QQC2.Button { text: "Show again"; onClicked: start.tell(["hide", modelData.id, false]) }
            }
        }
    }
}
