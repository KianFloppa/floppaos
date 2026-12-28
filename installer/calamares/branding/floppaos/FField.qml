// SPDX-License-Identifier: GPL-3.0-or-later
// A line to type in, with its question above and what is wrong with it below
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

ColumnLayout {
    id: field
    property string label
    property string value
    property string hint
    property string problem
    property bool good: false
    property bool secret: false
    signal typed(string text)
    Layout.fillWidth: true
    spacing: 5
    FText { text: field.label; font.pixelSize: 14; color: "#d0d0d6" }
    TextField {
        id: line
        Layout.fillWidth: true
        implicitHeight: 42
        leftPadding: 14
        rightPadding: 38
        text: field.value
        placeholderText: field.hint
        placeholderTextColor: "#6d6d76"
        echoMode: field.secret ? TextInput.Password : TextInput.Normal
        inputMethodHints: field.secret ? Qt.ImhSensitiveData | Qt.ImhNoPredictiveText : Qt.ImhNone
        color: "#ffffff"
        selectionColor: "#f58220"
        selectedTextColor: "#000000"
        font.pixelSize: 15
        verticalAlignment: Text.AlignVCenter
        selectByMouse: true
        Accessible.name: field.label
        onTextEdited: field.typed(text)
        background: Rectangle {
            radius: 10
            color: "#121215"
            border.width: line.activeFocus ? 2 : 1
            border.color: field.problem !== "" ? "#ff5c5c" : line.activeFocus ? "#f58220" : "#36363d"
        }
        Label { anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter } visible: field.good && field.problem === ""; text: "\u2713"; color: "#3ddc84"; font.pixelSize: 17; font.bold: true }
    }
    FText { visible: text !== ""; text: field.problem; color: "#ff7b7b"; font.pixelSize: 13 }
}
