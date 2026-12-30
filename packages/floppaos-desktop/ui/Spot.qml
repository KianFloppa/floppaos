// SPDX-License-Identifier: GPL-3.0-or-later
// One icon with its name
import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

Item {
    id: spot
    required property int index
    required property string key
    required property string name
    required property string title
    required property string sign
    required property bool dir
    required property bool link
    required property bool broken
    required property bool odd
    required property int col
    required property int row
    required property bool selected
    required property bool cut
    required property var preview
    required property Icons home
    readonly property bool current: home.current === index && home.keys
    readonly property bool target: home.into === index
    property bool renames: false
    // the part that can be hit: not the empty rest of the cell
    readonly property rect body: Qt.rect(x + back.x, y + back.y, back.width, back.height)

    width: home.cellWidth; height: home.cellHeight
    x: home.mirrored ? home.width - (col + 1) * width : col * width
    y: row * height

    Rectangle {
        id: back
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.min(parent.width - 4, Math.max(icon.width, words.width) + 12)
        height: words.y + words.height + 3
        radius: 6
        color: spot.selected || spot.target ? Qt.alpha(Kirigami.Theme.highlightColor, mouse.containsMouse ? 0.5 : 0.38) : mouse.containsMouse ? Qt.rgba(1, 1, 1, 0.12) : "transparent"
        border.width: spot.current || spot.target ? 1 : 0
        border.color: spot.target ? Kirigami.Theme.highlightColor : Qt.rgba(1, 1, 1, 0.6)
    }
    Kirigami.Icon {
        id: icon
        anchors.horizontalCenter: parent.horizontalCenter
        y: 4
        width: spot.home.iconSize; height: width
        source: spot.preview ?? spot.sign
        fallback: "unknown"
        opacity: spot.cut ? 0.45 : 1
        animated: false
        Kirigami.Icon { visible: spot.link; anchors { left: parent.left; bottom: parent.bottom } width: Math.max(12, Math.round(parent.width / 3.5)); height: width; source: "emblem-symbolic-link" }
    }
    Text {
        id: words
        visible: !spot.renames
        anchors.horizontalCenter: parent.horizontalCenter
        y: icon.y + icon.height + 2
        width: Math.min(implicitWidth, spot.width - 10)
        text: spot.title
        textFormat: Text.PlainText
        horizontalAlignment: Text.AlignHCenter
        // a long name shows more of itself when it is chosen
        maximumLineCount: spot.home.lines
        wrapMode: Text.WrapAtWordBoundaryOrAnywhere
        elide: Text.ElideRight
        color: spot.broken ? "#ff8a8a" : spot.home.textColor
        opacity: spot.cut ? 0.6 : 1
        font: Kirigami.Theme.defaultFont
        // can be read on every wallpaper
        style: Text.Outline; styleColor: Qt.rgba(0, 0, 0, 0.75)
    }
    MouseArea {
        id: mouse
        anchors.fill: back
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        preventStealing: true
        property point down
        property bool drags: false
        property bool late: false       // only this one when the button goes up: until then all of them may be dragged
        Accessible.role: Accessible.ListItem
        Accessible.name: spot.title
        Accessible.selected: spot.selected
        onPressed: m => {
            spot.home.touch(spot.index)
            down = Qt.point(m.x, m.y); drags = false; late = false
            if (m.button === Qt.RightButton) {
                if (!spot.selected) spot.home.desk.select([spot.index])
                spot.home.desk.menu(spot, (m.modifiers & Qt.ShiftModifier) !== 0)
                return
            }
            if (m.modifiers & Qt.ControlModifier) spot.home.desk.toggle(spot.index)
            else if (m.modifiers & Qt.ShiftModifier) spot.home.reach(spot.index)
            else if (spot.selected) late = true
            else spot.home.desk.select([spot.index])
        }
        onPositionChanged: m => {
            if (drags || !(m.buttons & Qt.LeftButton) || Math.abs(m.x - down.x) + Math.abs(m.y - down.y) < Application.styleHints.startDragDistance) return
            drags = true
            if (!spot.selected) spot.home.desk.select([spot.index], true)
            const i = spot.home
            Qt.callLater(() => i.desk.drag(i, spot.col, spot.row, i.cellWidth, i.cellHeight, i.iconSize))
        }
        onClicked: m => {
            if (m.button !== Qt.LeftButton || drags) return
            const plain = !(m.modifiers & (Qt.ControlModifier | Qt.ShiftModifier))
            if (late && plain) {
                const only = spot.home.desk.chosen === 1
                spot.home.desk.select([spot.index])
                // a second click on the name, slower than a double click
                if (only && spot.home.inlineRename && !Application.styleHints.singleClickActivation && m.y > words.y - back.y) slow.restart()
            }
            if (plain && Application.styleHints.singleClickActivation) spot.home.desk.open()
        }
        onDoubleClicked: m => {
            slow.stop()
            if (m.button === Qt.LeftButton && !Application.styleHints.singleClickActivation && !(m.modifiers & (Qt.ControlModifier | Qt.ShiftModifier))) { spot.home.desk.select([spot.index]); spot.home.desk.open() }
        }
        Timer { id: slow; interval: Application.styleHints.mouseDoubleClickInterval + 50; onTriggered: if (spot.selected && spot.home.desk.chosen === 1) spot.renames = true }
        QQC2.ToolTip.visible: containsMouse && !pressed && (spot.home.tips || words.truncated)
        QQC2.ToolTip.delay: 700
        QQC2.ToolTip.text: containsMouse ? (spot.home.tips ? spot.home.desk.data(spot.home.desk.index(spot.index, 0), Desk.Tip) : spot.title) : ""
    }
    Loader {
        active: spot.renames
        anchors.horizontalCenter: parent.horizontalCenter
        y: words.y - 3
        width: Math.max(spot.width, 150)
        z: 5
        sourceComponent: NameField {
            name: spot.name; dir: spot.dir
            onDone: n => spot.home.desk.rename(spot.index, n)
            onOver: { spot.renames = false; spot.home.forceActiveFocus() }
        }
    }
    z: renames ? 2 : 0
}
