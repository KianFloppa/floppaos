// SPDX-License-Identifier: GPL-3.0-or-later
// What opens over the taskbar. Only Qt's own parts, so it can be looked at without KDE (test-panel.py)
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

Item {
    id: panel
    required property var bluetooth     // bluetooth.h
    required property Look look
    property bool open: true
    property bool pairs: false          // opened to add a device ("Pair a device" in the menu of the sign)
    readonly property real u: look.u
    readonly property var s: bluetooth.state ?? ({})
    readonly property bool on: s.on === true
    readonly property bool adding: on && s.adding === true
    readonly property bool narrow: width < u * 20
    readonly property string find: search.text.trim().toLowerCase()
    property var ways: ({})             // device: {ways: [[id, name], ...], now}
    property bool nameless: false       // also shows new devices that do not say their name
    implicitWidth: u * 23
    implicitHeight: u * 27              // always the same: devices come and go, the panel stays

    Binding { target: panel.bluetooth; property: "watch"; value: panel.open }
    onOpenChanged: {
        ways = ({}); search.clear(); nameless = false
        if (open) { search.forceActiveFocus(); flick.contentY = 0; begin() }
    }
    onPairsChanged: begin()
    onAddingChanged: { flick.contentY = 0; search.clear() }
    Component.onCompleted: { take(); search.forceActiveFocus(); begin() }
    function begin() {
        if (!open || !pairs) return
        pairs = false
        // after "open"
        if (on) Qt.callLater(bluetooth.tell, ["search", true])
    }

    // A device that is connected goes up to the others, but only when the mouse is somewhere else: nothing moves under it
    Rows { id: here; hold: over.hovered }
    Rows { id: near; hold: over.hovered }
    Rows { id: fresh; hold: overNew.hovered }
    property var up: ({})
    function take() {
        const all = s.devices ?? [], next = {}
        for (const d of all) next[d.key] = over.hovered ? up[d.key] === true : d.state === "on" || d.state === "leaving"
        up = next
        const top = all.filter(d => next[d.key]), rest = all.filter(d => !next[d.key])
        here.take(top, rest.map(d => d.key))
        near.take(rest, top.map(d => d.key))
        fresh.take((s.found ?? []).filter(d => nameless || d.named), s.pair ? [s.pair.key] : [])
    }
    onNamelessChanged: take()
    Connections {
        target: panel.bluetooth
        function onStateChanged() { panel.take() }
        function onSound(what) { panel.ways = Object.assign({}, panel.ways, { [what.key]: what }) }
    }
    function below(d) {
        if (d.gone) return "Not there any more"
        if (d.state === "connecting") return "Connecting"
        if (d.state === "leaving") return "Disconnecting"
        return [typeof d.battery === "number" ? `Battery ${d.battery} %` : "", d.says ?? ""].filter(t => t).join(", ") + (d.online === "on" ? ", its internet is in use" : "")
    }
    function has(d) { return find === "" || String(d.name ?? "").toLowerCase().includes(find) }

    function any(by) { return Object.values(by).some(has) }

    component Head: RowLayout {
        property string text
        property bool turns: false
        Layout.fillWidth: true
        Layout.topMargin: panel.u * 0.4
        spacing: panel.u * 0.5
        QQC2.Label { text: parent.text; color: panel.look.dim; font.pixelSize: panel.u * 0.72; font.weight: Font.DemiBold }
        Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Qt.alpha(panel.look.ink, 0.1) }
        Spin { visible: parent.turns; implicitWidth: Math.round(panel.u * 0.75); color: panel.look.dim }
    }
    component Say: QQC2.Label { Layout.fillWidth: true; wrapMode: Text.Wrap; textFormat: Text.PlainText; color: panel.look.dim; font.pixelSize: panel.u * 0.76 }

    component Known: Entry {
        id: dev
        required property string key
        property Rows from
        property bool sure: false       // "Forget" was pressed once
        readonly property var way: panel.ways[key] ?? null
        readonly property bool listens: open && one.sound === true && one.state === "on"
        onListensChanged: if (listens) panel.bluetooth.tell(["sound", key])
        onWayChanged: if (open) flick.show(dev)
        onGrown: flick.show(dev)
        onOpenChanged: sure = false
        onSureChanged: if (sure) flick.show(dev)
        visible: panel.has(one)
        look: panel.look
        one: from.by[key] ?? ({})
        below: panel.below(one)
        bad: one.state === "on" && typeof one.battery === "number" && one.battery <= 10
        busy: one.state === "connecting" || one.state === "leaving"
        opens: !one.gone
        does: one.state === "connecting" ? "Cancel" : one.state === "on" || one.state === "leaving" ? "Disconnect" : "Connect"
        can: !one.gone && one.state !== "leaving"
        onPressed: panel.bluetooth.tell([one.state === "off" ? "connect" : "disconnect", key])

        Player { visible: !!dev.one.player; Layout.fillWidth: true; look: panel.look; one: dev.one.player ?? null; onPressed: what => panel.bluetooth.tell(["media", dev.key, what]) }
        Flow {
            Layout.fillWidth: true
            spacing: panel.u * 0.35
            Push { visible: dev.one.send === true; look: panel.look; text: "Send files"; onClicked: panel.bluetooth.send(dev.key) }
            Push { visible: dev.one.browse === true; look: panel.look; text: "Browse files"; onClicked: panel.bluetooth.browse(dev.key) }
            Push {
                readonly property string now: dev.one.online ?? "off"
                visible: !!dev.one.internet && (dev.one.state === "on" || now !== "off")
                look: panel.look
                main: now === "on"
                enabled: now !== "connecting"
                text: now === "connecting" ? "Getting its internet" : now === "on" ? "Stop using its internet" : "Use its internet"
                onClicked: panel.bluetooth.tell(["internet", dev.key, now === "off"])
            }
            Push { visible: !dev.sure; look: panel.look; text: "Forget"; Accessible.name: `Forget: ${dev.one.name ?? ""}`; onClicked: dev.sure = true }
        }
        RowLayout {
            visible: dev.sure
            Layout.fillWidth: true
            spacing: panel.u * 0.35
            Say { color: panel.look.ink; text: "Forget this device? To use it again you have to pair it again." }
            Push { look: panel.look; main: true; text: "Yes, forget it"; onClicked: { dev.open = false; panel.bluetooth.tell(["forget", dev.key]) } }
            Push { look: panel.look; text: "Cancel"; onClicked: dev.sure = false }
        }
        ColumnLayout {
            visible: dev.listens && (dev.way?.ways ?? []).length > 1
            Layout.fillWidth: true
            spacing: panel.u * 0.3
            Say { text: "Use it for" }
            Flow {
                Layout.fillWidth: true
                spacing: panel.u * 0.35
                Repeater {
                    model: dev.way?.ways ?? []
                    Push { required property var modelData; look: panel.look; main: dev.way?.now === modelData[0]; text: modelData[1]; onClicked: panel.bluetooth.tell(["sound", dev.key, modelData[0]]) }
                }
            }
        }
        GridLayout {
            Layout.fillWidth: true
            columns: 2
            columnSpacing: panel.u * 0.8; rowSpacing: panel.u * 0.2
            Repeater {
                model: dev.open ? (dev.one.details ?? []).length * 2 : 0
                // can be marked and copied
                TextEdit {
                    required property int index
                    readonly property bool name: index % 2 === 0
                    Layout.fillWidth: !name
                    Layout.alignment: Qt.AlignTop
                    text: dev.one.details?.[Math.floor(index / 2)]?.[index % 2] ?? ""
                    textFormat: TextEdit.PlainText
                    readOnly: true
                    selectByMouse: !name
                    enabled: !name
                    wrapMode: name ? TextEdit.NoWrap : TextEdit.WrapAnywhere
                    color: name ? panel.look.dim : panel.look.ink
                    selectionColor: panel.look.accent
                    font.pixelSize: panel.u * 0.72
                }
            }
        }
    }

    GridLayout {
        id: top
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: panel.u * 0.8 }
        columns: panel.narrow ? 3 : 4
        columnSpacing: panel.u * 0.35; rowSpacing: columnSpacing
        Flip { look: panel.look; text: "Bluetooth"; say: shown ? "Turn Bluetooth off" : "Turn Bluetooth on"; icon_: "network-bluetooth-symbolic"; on: panel.on; enabled: panel.s.there === true && panel.s.hard !== true; onFlipped: to => panel.bluetooth.tell(["power", to]) }
        Field {
            id: search
            Layout.fillWidth: true
            Layout.row: panel.narrow ? 1 : 0
            Layout.column: panel.narrow ? 0 : 1
            Layout.columnSpan: panel.narrow ? 3 : 1
            look: panel.look
            before: panel.u * 1.75
            placeholderText: "Search"
            Accessible.name: "Search for a device"
            Keys.onEscapePressed: e => { if (text !== "") clear(); else if (panel.adding) panel.bluetooth.tell(["search", false]); else e.accepted = false }
            Keys.onDownPressed: nextItemInFocusChain(true).forceActiveFocus(Qt.TabFocusReason)
            Loader { anchors { left: parent.left; leftMargin: panel.u * 0.5; verticalCenter: parent.verticalCenter } width: Math.round(panel.u * 0.9); height: width; opacity: 0.7; sourceComponent: panel.look.picture; onLoaded: item.source = "edit-find-symbolic" }
        }
        Push { Layout.row: 0; Layout.column: panel.narrow ? 1 : 2; Layout.alignment: Qt.AlignRight; Layout.fillWidth: panel.narrow; look: panel.look; implicitHeight: panel.u * 2; text: panel.adding ? "Done" : "Add a device"; main: panel.adding; enabled: panel.on; onClicked: panel.bluetooth.tell(["search", !panel.adding]) }
        Push { Layout.row: 0; Layout.column: panel.narrow ? 2 : 3; look: panel.look; implicitHeight: panel.u * 2; icon_: "configure-symbolic"; text: "Bluetooth settings"; onClicked: panel.bluetooth.settings() }
    }

    Pairing {
        id: card
        visible: !!panel.s.pair
        anchors { left: parent.left; right: parent.right; top: top.bottom; leftMargin: panel.u * 0.8; rightMargin: panel.u * 0.8; topMargin: panel.u * 0.6 }
        look: panel.look
        one: panel.s.pair ?? null
        onAnswered: what => panel.bluetooth.tell(["answer", what, one.key, one.code])
        onCancelled: panel.bluetooth.tell(["cancel"])
    }

    Flickable {
        id: flick
        anchors { left: parent.left; right: parent.right; top: card.visible ? card.bottom : top.bottom; bottom: parent.bottom; leftMargin: panel.u * 0.8; rightMargin: panel.u * 0.15; topMargin: panel.u * 0.4; bottomMargin: panel.u * 0.3 }
        contentHeight: all.implicitHeight + panel.u * 0.4
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        QQC2.ScrollBar.vertical: QQC2.ScrollBar { width: Math.round(panel.u * 0.5); policy: flick.contentHeight > flick.height + 1 ? QQC2.ScrollBar.AsNeeded : QQC2.ScrollBar.AlwaysOff }

        // a row that opened at the lower edge moves up until all of it can be seen
        property Item grown: null
        function show(row) { grown = row; after.restart() }
        Timer {
            id: after
            interval: 150
            onTriggered: {
                if (!flick.grown) return
                const y = flick.grown.mapToItem(all, 0, 0).y, to = Math.min(y, y + flick.grown.height + panel.u * 0.3 - flick.height)
                if (to > flick.contentY) { glide.to = to; glide.restart() }
                flick.grown = null
            }
        }
        NumberAnimation { id: glide; target: flick; property: "contentY"; duration: 130; easing.type: Easing.OutCubic }

        ColumnLayout {
            id: all
            width: flick.width - panel.u * 0.65
            spacing: panel.u * 0.25

            Rectangle {
                Layout.fillWidth: true
                Layout.topMargin: panel.u * 0.3
                visible: words.text !== ""
                implicitHeight: words.implicitHeight + panel.u * 0.9
                radius: panel.u * 0.4
                color: Qt.alpha(panel.look.hot, 0.12)
                border.color: Qt.alpha(panel.look.hot, 0.5)
                Say { id: words; anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: panel.u * 0.6 } text: panel.s.error ?? ""; color: panel.look.ink }
            }

            // ---- off, or nothing there
            ColumnLayout {
                visible: !panel.on
                Layout.fillWidth: true
                Layout.topMargin: panel.u * 0.4
                spacing: panel.u * 0.6
                Say { text: panel.s.there === false ? "No Bluetooth was found in this PC. A small Bluetooth adapter for USB adds it." : !panel.bluetooth.ready ? "Waiting for the Bluetooth service" : panel.s.hard ? "Bluetooth is switched off by a switch or key of this PC." : panel.s.airplane ? "Bluetooth is off, because airplane mode is on. You can still turn it on." : "Bluetooth is off." }
                Push { visible: panel.bluetooth.ready && panel.s.there === true && panel.s.hard !== true; look: panel.look; main: true; text: "Turn Bluetooth on"; onClicked: panel.bluetooth.tell(["power", true]) }
            }

            // ---- new devices
            ColumnLayout {
                visible: panel.adding
                Layout.fillWidth: true
                spacing: panel.u * 0.15
                HoverHandler { id: overNew; onHoveredChanged: if (!hovered) Qt.callLater(panel.take) }
                Head { text: "New devices"; turns: panel.open && panel.s.searching === true }
                Say { visible: !panel.s.pair; Layout.bottomMargin: panel.u * 0.3; text: "Turn on pairing mode on the device. Most have a button for it that has to be held for some seconds. A phone only has to show its Bluetooth page." }
                Repeater {
                    model: fresh.list
                    Entry {
                        required property string key
                        visible: panel.has(one)
                        look: panel.look
                        one: fresh.by[key] ?? ({})
                        below: one.gone ? "Not there any more" : one.says ?? ""
                        does: "Pair"
                        can: !one.gone && !panel.s.pair
                        onPressed: panel.bluetooth.tell(["pair", key])
                    }
                }
                Say { visible: panel.s.searching === true && fresh.list.count === 0; text: "Searching" }
                Say { visible: panel.find !== "" && fresh.list.count > 0 && !panel.any(fresh.by); text: `No device with "${search.text.trim()}" in its name.` }
                Flow {
                    readonly property int hidden: (panel.s.found ?? []).filter(d => !d.named).length
                    Layout.fillWidth: true
                    Layout.topMargin: panel.u * 0.4
                    spacing: panel.u * 0.35
                    Push { visible: panel.s.searching !== true && !panel.s.pair; look: panel.look; text: "Search again"; onClicked: panel.bluetooth.tell(["search", true]) }
                    Push { visible: parent.hidden > 0 || panel.nameless; look: panel.look; text: panel.nameless ? "Hide those without a name" : `Show ${parent.hidden} without a name`; onClicked: panel.nameless = !panel.nameless }
                }
            }

            // ---- paired devices
            ColumnLayout {
                visible: panel.on && !panel.adding
                Layout.fillWidth: true
                spacing: panel.u * 0.15
                HoverHandler { id: over; onHoveredChanged: if (!hovered) Qt.callLater(panel.take) }
                Head { visible: panel.any(here.by); text: "Connected" }
                Repeater { model: here.list; Known { from: here } }
                Head { visible: panel.any(near.by); text: "Paired" }
                Repeater { model: near.list; Known { from: near } }
                Say { visible: panel.find !== "" && !(panel.s.devices ?? []).some(panel.has); text: `No device with "${search.text.trim()}" in its name.` }
                Say { visible: (panel.s.devices ?? []).length === 0 && panel.find === ""; Layout.topMargin: panel.u * 0.4; text: "Nothing is paired yet. Headsets, controllers, keyboards, mice and phones work." }
                Push { visible: (panel.s.devices ?? []).length === 0 && panel.find === ""; Layout.topMargin: panel.u * 0.4; look: panel.look; main: true; text: "Add your first device"; onClicked: panel.bluetooth.tell(["search", true]) }
            }
        }
    }
}
