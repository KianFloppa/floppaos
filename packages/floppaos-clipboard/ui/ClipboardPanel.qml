// SPDX-License-Identifier: GPL-3.0-or-later
// What opens over the taskbar. Only Qt's own parts, so it can be looked at without KDE (test-panel.py)
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

Item {
    id: panel
    required property var clipboard     // clipboard.h
    required property Look look
    property bool open: true
    readonly property real u: look.u
    readonly property var s: clipboard.state ?? ({})
    readonly property var all: s.items ?? []
    readonly property string find: search.text.trim()
    property var found: null            // keys, while somebody searches
    property string edits: ""           // the text that is being changed
    property bool sure: false           // "Clear" was pressed once
    signal used()                       // something was chosen: it can be pasted now
    implicitWidth: u * 23
    implicitHeight: u * 27

    onOpenChanged: {
        edits = ""; sure = false; search.clear()
        if (open) { clipboard.tell(["open"]); list.currentIndex = list.count > 0 ? 0 : -1; list.positionViewAtBeginning(); search.forceActiveFocus() }
    }
    Component.onCompleted: { take(); search.forceActiveFocus() }
    onFindChanged: { if (find === "") found = null; else clipboard.tell(["find", find]); take() }

    Rows { id: rows; hold: over.hovered && panel.find === "" }
    function take() {
        const l = found ? all.filter(i => found.includes(i.key)) : all
        // what is pinned stays at the top, where it can be found
        rows.take([...l.filter(i => i.pin), ...l.filter(i => !i.pin)])
        if (find !== "" && list.count) list.currentIndex = 0
    }
    Connections {
        target: panel.clipboard
        function onStateChanged() { panel.take() }
        function onSaid(what) {
            if (what.type === "found" && what.words === panel.find) { panel.found = what.keys; panel.take() }
            if (what.type === "text" && what.key === panel.edits) { words.text = what.text; words.cursorPosition = words.length; words.forceActiveFocus() }
        }
    }
    function use(key) { clipboard.tell(["use", key]); used() }
    function remove(key) { clipboard.tell(["delete", key]) }

    RowLayout {
        id: top
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: panel.u * 0.8 }
        spacing: panel.u * 0.35
        Field {
            id: search
            Layout.fillWidth: true
            look: panel.look
            before: panel.u * 1.75
            placeholderText: "Search"
            Accessible.name: "Search in what was copied"
            Keys.onEscapePressed: e => { if (text !== "") clear(); else e.accepted = false }
            Keys.onDownPressed: list.incrementCurrentIndex()
            Keys.onUpPressed: list.decrementCurrentIndex()
            Keys.onReturnPressed: list.choose()
            Keys.onEnterPressed: list.choose()
            Keys.onDeletePressed: e => { if (text === "") list.take(); else e.accepted = false }
            Loader { anchors { left: parent.left; leftMargin: panel.u * 0.5; verticalCenter: parent.verticalCenter } width: Math.round(panel.u * 0.9); height: width; opacity: 0.7; sourceComponent: panel.look.picture; onLoaded: item.source = "edit-find-symbolic" }
        }
        Push { look: panel.look; implicitHeight: panel.u * 2; text: panel.sure ? "Yes, clear" : "Clear"; main: panel.sure; enabled: panel.all.some(i => !i.pin); onClicked: { if (panel.sure) panel.clipboard.tell(["clear"]); panel.sure = !panel.sure } }
        Push { visible: panel.sure; look: panel.look; implicitHeight: panel.u * 2; text: "Cancel"; onClicked: panel.sure = false }
    }

    QQC2.Label {
        visible: list.count === 0 && panel.edits === ""
        anchors { left: parent.left; right: parent.right; top: top.bottom; margins: panel.u * 0.8 }
        wrapMode: Text.Wrap; textFormat: Text.PlainText; color: panel.look.dim; font.pixelSize: panel.u * 0.76
        text: panel.s.ready !== true ? "Waiting for the clipboard" : panel.find !== "" ? `Nothing with "${panel.find}" in it.` : "Nothing was copied yet. Texts, pictures and files that you copy are kept here. Passwords are not."
    }

    ListView {
        id: list
        anchors { left: parent.left; right: parent.right; top: top.bottom; bottom: parent.bottom; leftMargin: panel.u * 0.8; rightMargin: panel.u * 0.15; topMargin: panel.u * 0.5; bottomMargin: panel.u * 0.5 }
        visible: panel.edits === ""
        clip: true
        spacing: panel.u * 0.3
        boundsBehavior: Flickable.StopAtBounds
        reuseItems: true
        model: rows.list
        currentIndex: -1
        highlightMoveDuration: 80
        function choose() { if (currentIndex < 0 && count) currentIndex = 0; if (currentItem && !currentItem.one.gone) panel.use(currentItem.key) }
        function take() { if (currentItem) panel.remove(currentItem.key) }
        QQC2.ScrollBar.vertical: QQC2.ScrollBar { policy: list.contentHeight > list.height ? QQC2.ScrollBar.AsNeeded : QQC2.ScrollBar.AlwaysOff }
        HoverHandler { id: over; onHoveredChanged: if (!hovered) Qt.callLater(panel.take) }

        delegate: QQC2.AbstractButton {
            id: row
            required property string key
            required property int index
            readonly property var one: rows.by[key] ?? ({})
            readonly property bool picture: one.kind === "picture"
            readonly property bool here: ListView.isCurrentItem
            readonly property bool near: mouse.hovered || here || activeFocus
            width: list.width - panel.u * 0.65
            implicitHeight: picture ? panel.u * 5.2 : Math.max(panel.u * 2.2, words_.implicitHeight + panel.u * 0.9)
            padding: 0
            HoverHandler { id: mouse }      // "hovered" ends over the buttons in it
            opacity: one.gone ? 0.4 : 1
            enabled: !one.gone
            Accessible.name: picture ? `Picture, ${one.wide} by ${one.high}` : one.text ?? ""
            onClicked: panel.use(key)
            Keys.onDeletePressed: panel.remove(key)
            background: Rectangle {
                radius: panel.u * 0.4
                color: Qt.alpha(panel.look.ink, row.down ? 0.16 : row.hovered ? 0.11 : 0.05)
                border.width: row.here || row.visualFocus ? 1 : 0; border.color: Qt.alpha(panel.look.ink, 0.35)
                // what a paste gives right now
                Rectangle { visible: row.one.now === true; anchors { left: parent.left; verticalCenter: parent.verticalCenter; leftMargin: panel.u * 0.2 } width: Math.max(2, panel.u * 0.14); height: parent.height - panel.u * 0.8; radius: width / 2; color: panel.look.accent }
            }
            contentItem: Item {
                Image {
                    visible: row.picture
                    anchors { left: parent.left; top: parent.top; bottom: parent.bottom; margins: panel.u * 0.5; leftMargin: panel.u * 0.65 }
                    width: Math.min(implicitWidth, parent.width - panel.u * 7.5)
                    fillMode: Image.PreserveAspectFit; horizontalAlignment: Image.AlignLeft
                    asynchronous: true; cache: false; mipmap: true
                    // only as large as it is shown: a picture of a whole screen takes 8 MB otherwise
                    sourceSize: Qt.size(panel.u * 22, panel.u * 8.4)
                    source: row.picture && row.one.file ? "file://" + row.one.file : ""
                }
                QQC2.Label { visible: row.picture; anchors { right: parent.right; bottom: parent.bottom; margins: panel.u * 0.5 } text: row.one.wide ? `${row.one.wide} x ${row.one.high}` : "Picture"; color: panel.look.dim; font.pixelSize: panel.u * 0.66 }
                Loader { id: sign; active: row.one.kind === "files"; visible: active; anchors { left: parent.left; leftMargin: panel.u * 0.65; verticalCenter: parent.verticalCenter } width: active ? Math.round(panel.u * 1.1) : 0; height: width; sourceComponent: panel.look.picture; onLoaded: item.source = "folder-documents-symbolic" }
                QQC2.Label {
                    id: words_
                    visible: !row.picture
                    anchors { left: sign.right; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: sign.active ? panel.u * 0.5 : 0; rightMargin: row.near || row.one.pin ? tools.width + panel.u * 0.6 : panel.u * 0.5 }
                    text: row.one.text ?? ""
                    textFormat: Text.PlainText
                    wrapMode: Text.WrapAtWordBoundaryOrAnywhere; maximumLineCount: 3; elide: Text.ElideRight
                    color: panel.look.ink; font.pixelSize: panel.u * 0.76
                }
                Row {
                    id: tools
                    anchors { right: parent.right; rightMargin: panel.u * 0.35 }
                    y: row.picture ? panel.u * 0.35 : (parent.height - height) / 2
                    spacing: panel.u * 0.15
                    Push { visible: row.near && row.one.kind === "text"; look: panel.look; icon_: "document-edit-symbolic"; text: "Change"; onClicked: { words.text = row.one.text; panel.edits = row.key; panel.clipboard.tell(["get", row.key]) } }
                    Push { visible: row.near; look: panel.look; icon_: "edit-delete-symbolic"; text: "Delete"; onClicked: panel.remove(row.key) }
                    Push { visible: row.near || row.one.pin === true; look: panel.look; main: row.one.pin === true; icon_: "window-pin-symbolic"; text: row.one.pin ? "Do not keep for ever" : "Keep for ever"; onClicked: panel.clipboard.tell(["pin", row.key, !row.one.pin]) }
                }
            }
        }
    }

    ColumnLayout {
        visible: panel.edits !== ""
        anchors { left: parent.left; right: parent.right; top: top.bottom; bottom: parent.bottom; margins: panel.u * 0.8 }
        spacing: panel.u * 0.5
        QQC2.ScrollView {
            Layout.fillWidth: true; Layout.fillHeight: true
            background: Rectangle { radius: panel.u * 0.4; color: Qt.alpha(panel.look.ink, 0.06); border.color: words.activeFocus ? panel.look.accent : Qt.alpha(panel.look.ink, 0.12) }
            QQC2.TextArea {
                id: words
                objectName: "edit"
                Accessible.name: "The text"
                wrapMode: TextEdit.Wrap; textFormat: TextEdit.PlainText; background: null
                color: panel.look.ink; selectionColor: panel.look.accent; selectedTextColor: "white"; font.pixelSize: panel.u * 0.76
                Keys.onEscapePressed: panel.edits = ""
            }
        }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: panel.u * 0.35
            Push { look: panel.look; main: true; text: "Save"; enabled: words.text.trim() !== ""; onClicked: { panel.clipboard.tell(["edit", panel.edits, words.text]); panel.edits = "" } }
            Push { look: panel.look; text: "Cancel"; onClicked: panel.edits = "" }
        }
    }
}
