// SPDX-License-Identifier: GPL-3.0-or-later
// The new name of a file, in the place of the old one
import QtQuick
import QtQuick.Controls as QQC2

QQC2.TextArea {
    id: field
    property string name
    property bool dir: false
    signal done(string name)
    signal over()
    property bool ended: false
    function end(take) {
        if (ended) return
        ended = true
        if (take) done(text)
        over()
    }
    text: name
    textFormat: TextEdit.PlainText
    wrapMode: TextEdit.Wrap
    horizontalAlignment: TextEdit.AlignHCenter
    color: "#f2f2f2"; selectedTextColor: "white"
    leftPadding: 4; rightPadding: 4; topPadding: 3; bottomPadding: 3
    background: Rectangle { color: "#101010"; radius: 4; border.width: 1; border.color: field.palette.highlight }
    Component.onCompleted: {
        forceActiveFocus()
        // everything before the ending. A name that begins with a dot is all name
        const dot = name.lastIndexOf("."), tar = name.toLowerCase().lastIndexOf(".tar.")
        select(0, dir || dot <= 0 ? length : tar > 0 ? tar : dot)
    }
    Keys.onPressed: e => {
        if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) { e.accepted = true; end(true) }
        else if (e.key === Qt.Key_Escape) { e.accepted = true; end(false) }
        else if (e.key === Qt.Key_Tab) { e.accepted = true; end(true) }
    }
    onActiveFocusChanged: if (!activeFocus) end(true)
}
