// SPDX-License-Identifier: GPL-3.0-or-later
// Asks for the password of a network, right below it
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

ColumnLayout {
    id: ask
    required property Look look
    property string wrong               // what was wrong with the last one
    signal given(string password)
    signal cancelled()
    readonly property real u: look.u
    // Wi-Fi: 8 characters or more, very old networks 5
    readonly property bool enough: field.text.length >= 8 || field.text.length === 5
    spacing: u * 0.35
    function begin() { field.clear(); eye.checked = false; field.forceActiveFocus() }
    function clear() { field.clear(); eye.checked = false }
    onVisibleChanged: if (!visible) clear()

    GridLayout {
        readonly property bool narrow: ask.width < ask.u * 17
        Layout.fillWidth: true
        columns: narrow ? 2 : 3
        columnSpacing: ask.u * 0.35; rowSpacing: columnSpacing
        Field {
            id: field
            objectName: "password"
            Layout.fillWidth: true
            Layout.columnSpan: parent.narrow ? 2 : 1
            look: ask.look
            after: ask.u * 2
            placeholderText: "Password"
            Accessible.name: "Password"
            echoMode: eye.checked ? TextInput.Normal : TextInput.Password
            inputMethodHints: Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase | Qt.ImhSensitiveData
            maximumLength: 128
            onAccepted: if (ask.enough) ask.given(text)
            Keys.onEscapePressed: ask.cancelled()
            QQC2.AbstractButton {
                id: eye
                anchors { right: parent.right; top: parent.top; bottom: parent.bottom }
                width: ask.u * 2
                checkable: true
                text: checked ? "Hide the password" : "Show the password"
                Accessible.name: text
                background: null
                contentItem: Item { Loader { anchors.centerIn: parent; width: Math.round(ask.u * 0.95); height: width; opacity: eye.hovered || eye.visualFocus ? 1 : 0.7; sourceComponent: ask.look.picture; onLoaded: item.source = Qt.binding(() => eye.checked ? "view-hidden-symbolic" : "view-visible-symbolic") } }
                QQC2.ToolTip.visible: hovered; QQC2.ToolTip.delay: 600; QQC2.ToolTip.text: text
            }
        }
        Push { Layout.fillWidth: parent.narrow; look: ask.look; main: true; implicitHeight: ask.u * 2; text: "Connect"; Accessible.name: "Connect with this password"; enabled: ask.enough; onClicked: ask.given(field.text) }
        Push { Layout.fillWidth: parent.narrow; look: ask.look; implicitHeight: ask.u * 2; text: "Cancel"; onClicked: ask.cancelled() }
    }
    QQC2.Label { visible: ask.wrong !== ""; Layout.fillWidth: true; text: ask.wrong; textFormat: Text.PlainText; wrapMode: Text.Wrap; color: ask.look.hot; font.pixelSize: ask.u * 0.72 }
}
