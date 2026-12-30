// SPDX-License-Identifier: GPL-3.0-or-later
// What opens over the taskbar. Only Qt's own parts, so it can be looked at without KDE (test-panel.py)
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

Item {
    id: panel
    required property var network       // network.h
    required property Look look
    property bool open: true
    readonly property real u: look.u
    readonly property var s: network.state ?? ({})
    readonly property bool wifi: typeof s.wifi === "boolean"    // there is a Wi-Fi chip
    readonly property var spot: s.hotspot ?? ({})
    readonly property bool narrow: width < u * 21
    property string asking: ""          // the network whose password is asked for
    property string tried: ""           // a password was given for it
    property var code: null             // {key, text, qr} to share
    property var speeds: ({})           // device: {down, up, past: [[down, up], ...]}
    readonly property string find: search.text.trim().toLowerCase()
    implicitWidth: u * 23
    implicitHeight: u * 32              // always the same: networks come and go, the panel stays

    Binding { target: panel.network; property: "watch"; value: panel.open }
    onOpenChanged: {
        code = null; speeds = ({}); search.clear()
        if (open) { search.forceActiveFocus(); flick.contentY = 0 }
    }
    Component.onCompleted: { take(); search.forceActiveFocus() }

    Rows { id: here }
    Rows { id: near; hold: panel.open && (over.hovered || panel.asking !== "") }
    function same(n, key) { return !!n && (n.key === key || n.kind === "wifi" && n.name === key) }
    function take() {
        const on = s.active ?? []
        here.take(on)
        // connected or connecting: it is in the other list
        near.take(s.available, (s.available ?? []).filter(n => on.some(a => a.key === n.key || a.kind === n.kind && a.name === n.name)).map(n => n.key))
        if (code && !on.some(a => a.key === code.key)) code = null
        if (asking !== "" && on.some(a => a.state === "on" && same(a, asking))) asking = ""
        if (tried !== "" && on.some(a => a.state === "on" && same(a, tried))) tried = ""
    }
    Connections {
        target: panel.network
        function onStateChanged() { panel.take() }
        function onSpeed(device, down, up) { panel.speeds = Object.assign({}, panel.speeds, { [device]: { down: down, up: up, past: [...(panel.speeds[device]?.past ?? []).slice(-59), [down, up]] } }) }
        function onShare(what) { panel.code = what }
        function onPassword(key) { panel.asking = key }
    }
    function connect(n) {
        // asking the core first would only cost time: a new network with a lock needs a password
        if (n.kind === "wifi" && n.secured && !n.known && !n.enterprise) { tried = ""; asking = n.key }
        else { asking = ""; network.tell(["connect", n.key]) }
    }
    function give(key, password) { tried = key; asking = ""; network.tell(["connect", key, password]) }
    function wrong(n) { return !same(n, asking) ? "" : tried !== "" && same(n, tried) ? s.error || "This password did not work. Try it again." : n.known ? "The saved password does not work any more. Type the new one." : "" }
    function rate(b) {
        for (const [size, name] of [[1e9, "GB/s"], [1e6, "MB/s"], [1e3, "KB/s"]]) if (b >= size) return `${b / size < 10 ? Math.round(b / size * 10) / 10 : Math.round(b / size)} ${name}`
        return "0 KB/s"
    }
    function about(a) {
        if (a.state === "connecting") return "Connecting"
        if (a.state === "leaving") return "Disconnecting"
        const v = speeds[a.device]
        return v ? `Down ${rate(v.down)}, up ${rate(v.up)}` : "Connected"
    }
    function kindOf(n) {
        if (n.gone) return "Out of reach"
        if (n.kind === "vpn") return "VPN"
        if (n.kind === "cable") return "Cable"
        return (n.known ? ["Saved"] : []).concat(n.enterprise ? ["Company network"] : !n.secured ? ["Open, no password"] : []).join(", ")
    }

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
    // something that has to be read: what is wrong, or what to do now
    component Note: Rectangle {
        id: note
        property string text
        property string does
        property color tone: panel.look.hot
        signal pressed()
        Layout.fillWidth: true
        implicitHeight: Math.max(words.implicitHeight, does !== "" ? panel.u * 1.6 : 0) + panel.u * 0.9
        radius: panel.u * 0.4
        color: Qt.alpha(tone, 0.12)
        border.color: Qt.alpha(tone, 0.5)
        RowLayout {
            anchors { fill: parent; leftMargin: panel.u * 0.6; rightMargin: panel.u * 0.45 }
            spacing: panel.u * 0.5
            Say { id: words; text: note.text; color: panel.look.ink }
            Push { visible: note.does !== ""; look: panel.look; text: note.does; onClicked: note.pressed() }
        }
    }

    GridLayout {
        id: top
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: panel.u * 0.8 }
        columns: panel.narrow ? 4 : 5
        columnSpacing: panel.u * 0.35; rowSpacing: columnSpacing
        Flip { visible: panel.wifi; look: panel.look; text: "Wi-Fi"; say: shown ? "Turn Wi-Fi off" : "Turn Wi-Fi on"; icon_: "network-wireless-symbolic"; on: panel.s.wifi === true; enabled: panel.s.airplane !== true; onFlipped: to => panel.network.tell(["wifi", to]) }
        Flip { visible: panel.wifi || panel.s.airplane === true; look: panel.look; text: "Airplane mode"; say: shown ? "Turn airplane mode off" : "Airplane mode: everything without a cable off"; icon_: "network-flightmode-on-symbolic"; on: panel.s.airplane === true; onFlipped: to => panel.network.tell(["airplane", to]) }
        Flip { visible: panel.wifi; look: panel.look; text: "Hotspot"; say: !enabled ? "A hotspot is not possible right now" : shown ? "Turn the hotspot off" : "Hotspot: share this PC's internet over Wi-Fi"; icon_: "network-wireless-hotspot-symbolic"; on: panel.spot.on === true; enabled: panel.spot.can === true || panel.spot.on === true; onFlipped: to => panel.network.tell(["hotspot", to]) }
        Field {
            id: search
            Layout.fillWidth: true
            Layout.row: panel.narrow ? 1 : 0
            Layout.column: panel.narrow ? 0 : 3
            Layout.columnSpan: panel.narrow ? 4 : 1
            look: panel.look
            before: panel.u * 1.75
            placeholderText: "Search"
            Accessible.name: "Search for a network"
            Keys.onEscapePressed: e => { if (text !== "") clear(); else e.accepted = false }
            Loader { anchors { left: parent.left; leftMargin: panel.u * 0.5; verticalCenter: parent.verticalCenter } width: Math.round(panel.u * 0.9); height: width; opacity: 0.7; sourceComponent: panel.look.picture; onLoaded: item.source = "edit-find-symbolic" }
        }
        Push { Layout.row: 0; Layout.column: panel.narrow ? 3 : 4; Layout.alignment: Qt.AlignRight; look: panel.look; implicitHeight: panel.u * 2; icon_: "configure-symbolic"; text: "Network settings"; onClicked: panel.network.settings() }
    }

    Flickable {
        id: flick
        anchors { left: parent.left; right: parent.right; top: top.bottom; bottom: parent.bottom; leftMargin: panel.u * 0.8; rightMargin: panel.u * 0.15; topMargin: panel.u * 0.4; bottomMargin: panel.u * 0.3 }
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

            Note { Layout.topMargin: panel.u * 0.3; visible: text !== "" && !(panel.asking !== "" && panel.tried !== ""); text: panel.s.error ?? "" }
            Note { Layout.topMargin: panel.u * 0.3; visible: panel.s.online === "portal"; tone: panel.look.accent; text: "This network wants you to sign in on its page first."; does: "Open the page"; onPressed: panel.network.signIn() }
            Note { Layout.topMargin: panel.u * 0.3; visible: ["limited", "none"].includes(panel.s.online) && (panel.s.active ?? []).some(a => a.state === "on" && a.kind !== "vpn"); text: "Connected, but there is no internet behind this network." }
            Note {
                Layout.topMargin: panel.u * 0.3
                visible: panel.spot.on === true
                tone: panel.look.accent
                text: `Your hotspot is on: ${panel.spot.name ?? ""}` + (panel.spot.password ? `\nPassword: ${panel.spot.password}` : "")
            }

            Head { text: here.list.count ? "Connected" : "Not connected" }
            Repeater {
                model: here.list
                Entry {
                    id: con
                    onGrown: flick.show(con)
                    onNowChanged: if (open) flick.show(con)
                    required property string key
                    readonly property var speed: panel.speeds[one.device] ?? null
                    readonly property var parts: [{ id: "speed", name: "Speed", there: !!one.device }, { id: "details", name: "Details", there: (one.details ?? []).length > 0 }, { id: "share", name: "Share", there: one.kind === "wifi" }].filter(p => p.there)
                    property string part: "speed"
                    readonly property string now: parts.some(p => p.id === part) ? part : parts[0]?.id ?? ""
                    readonly property bool shares: open && now === "share" && panel.open
                    onSharesChanged: if (shares) panel.network.tell(["share", key])
                    look: panel.look
                    one: here.by[key] ?? ({})
                    below: panel.about(one)
                    busy: one.state === "connecting" || one.state === "leaving"
                    opens: one.state === "on" && parts.length > 0
                    does: one.state === "connecting" ? "Cancel" : "Disconnect"
                    can: one.state !== "leaving"
                    asks: panel.same(one, panel.asking)
                    wrong: panel.wrong(one)
                    onPressed: { panel.asking = ""; panel.network.tell(["disconnect", key]) }
                    onGiven: p => panel.give(panel.asking, p)
                    onCancelled: panel.asking = ""
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: panel.u * 0.35
                        Repeater {
                            model: con.parts.length
                            Push { required property int index; readonly property var p: con.parts[index] ?? ({}); Layout.fillWidth: true; Layout.preferredWidth: 1; look: panel.look; main: con.now === p.id; text: p.name ?? ""; onClicked: con.part = p.id }
                        }
                    }
                    Graph { visible: con.now === "speed"; Layout.fillWidth: true; look: panel.look; points: con.speed?.past ?? []; words: panel.rate }
                    GridLayout {
                        visible: con.now === "details"
                        Layout.fillWidth: true
                        columns: 2
                        columnSpacing: panel.u * 0.8; rowSpacing: panel.u * 0.25
                        Repeater {
                            model: con.open && con.now === "details" ? (con.one.details ?? []).length * 2 : 0
                            // can be marked and copied
                            TextEdit {
                                required property int index
                                readonly property bool name: index % 2 === 0
                                Layout.fillWidth: !name
                                Layout.alignment: Qt.AlignTop
                                text: con.one.details?.[Math.floor(index / 2)]?.[index % 2] ?? ""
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
                    ColumnLayout {
                        readonly property bool there: panel.code?.key === con.key && (panel.code?.qr ?? []).length > 0
                        visible: con.now === "share"
                        Layout.fillWidth: true
                        spacing: panel.u * 0.4
                        Code { visible: parent.there; Layout.alignment: Qt.AlignHCenter; most: panel.u * 11; lines: parent.there ? panel.code.qr : [] }
                        Say { horizontalAlignment: Text.AlignHCenter; text: parent.there ? "Point the camera of a phone at it to connect. It holds the password: only show it to people who may use this network." : panel.s.error ? "There is no code for this network." : "One moment" }
                    }
                }
            }
            Say { visible: here.list.count === 0; text: !panel.network.ready ? "Waiting for the network service" : panel.s.airplane ? "Airplane mode is on." : panel.s.wifi === false ? "Wi-Fi is off." : panel.wifi ? "Pick a network below." : "Plug in a cable. No Wi-Fi chip was found." }

            Head { visible: near.list.count > 0 || panel.s.wifi === true; text: "Available"; turns: panel.open && panel.s.scanning === true }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: panel.u * 0.15
                HoverHandler { id: over }
                Repeater {
                    id: found
                    model: near.list
                    Entry {
                        id: net
                        onGrown: flick.show(net)
                        required property string key
                        visible: panel.find === "" || String(one.name ?? "").toLowerCase().includes(panel.find)
                        look: panel.look
                        one: near.by[key] ?? ({})
                        busy: panel.s.busy === key
                        below: busy ? "Connecting" : panel.kindOf(one)
                        opens: !!one.known && one.kind === "wifi"
                        does: "Connect"
                        can: !one.gone && !busy && panel.asking !== key
                        asks: panel.same(one, panel.asking)
                        wrong: panel.wrong(one)
                        onPressed: panel.connect(one)
                        onGiven: p => panel.give(key, p)
                        onCancelled: panel.asking = ""
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: panel.u * 0.6
                            Say { text: "This PC knows the password and connects by itself." }
                            Push { look: panel.look; text: "Forget"; Accessible.name: `Forget: ${net.one.name ?? ""}`; onClicked: { net.open = false; panel.network.tell(["forget", net.key]) } }
                        }
                    }
                }
            }
            Say { visible: near.list.count === 0 && panel.s.wifi === true; text: panel.s.scanning ? "Searching for networks" : "No networks found nearby." }
            Say { visible: panel.find !== "" && near.list.count > 0 && !Object.values(near.by).some(n => n.name.toLowerCase().includes(panel.find)); text: `No network with "${search.text.trim()}" in its name.` }
        }
    }
}
