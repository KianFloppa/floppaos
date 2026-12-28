// SPDX-License-Identifier: GPL-3.0-or-later
// The steps on the left: what is done, where you are, what comes. The logo is on the first page only
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import io.calamares.core 1.0
import io.calamares.ui 1.0

Rectangle {
    id: bar
    readonly property int now: ViewManager.currentStepIndex
    color: "#0d0d0f"

    ColumnLayout {
        anchors { fill: parent; topMargin: 24; bottomMargin: 14 }
        spacing: 0
        Repeater {
            id: steps
            model: ViewManager
            Item {
                id: step
                required property int index
                required property string display
                readonly property bool done: index < bar.now
                readonly property bool here: index === bar.now
                Layout.fillWidth: true
                implicitHeight: 42
                Rectangle {     // the line to the next one
                    visible: step.index < steps.count - 1
                    x: 32; y: 30
                    width: 2; height: 24
                    color: step.done ? "#f58220" : "#2b2b31"
                }
                Rectangle {
                    x: 22; anchors.verticalCenter: parent.verticalCenter
                    width: 22; height: 22; radius: 11
                    color: step.here || step.done ? "#f58220" : "#0d0d0f"
                    border.color: step.here || step.done ? "#f58220" : "#45454d"
                    border.width: 2
                    Label { anchors.centerIn: parent; text: step.done ? "\u2713" : step.index + 1; color: step.here || step.done ? "#000000" : "#8a8a93"; font.pixelSize: step.done ? 14 : 11; font.bold: true }
                }
                Label {
                    anchors { left: parent.left; leftMargin: 56; right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
                    text: step.display === "Users" ? "Account" : step.display
                    elide: Text.ElideRight
                    color: step.here ? "#ffffff" : step.done ? "#c9c9d0" : "#8a8a93"
                    font.pixelSize: 15
                    font.bold: step.here
                }
            }
        }
        Item { Layout.fillHeight: true }
        Label { Layout.leftMargin: 22; text: "FloppaOS " + Branding.string(Branding.Version); color: "#6d6d76"; font.pixelSize: 12 }
    }
}
