// SPDX-License-Identifier: GPL-3.0-or-later
// One message or job: on the screen, or in the list of all (listed). Everything in it comes from an app, so it is only shown, never believed
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

FocusScope {
    id: card
    required property var core          // notifications.h
    required property var menus         // files.h
    required property Look look
    property var one: ({})              // from the core
    property bool listed: false
    property bool head: !listed         // with the name of the app
    property bool window: false         // the app has a window, which a click brings to the front
    property bool line: true            // how long it stays
    property bool calm: false           // no movement
    property double now: Date.now()
    readonly property real u: look.u
    readonly property var job: one.job ?? null
    readonly property bool runs: !!job && job.state !== "done"
    readonly property bool paused: !!job && job.state === "paused"
    readonly property bool clicks: !!one.default || window
    readonly property string file: (one.urls ?? [])[0] ?? ""
    property bool all: false            // the whole text
    property bool more: false           // details of a job
    property bool answers: false
    readonly property bool busy: over.hovered || answers && (answer.activeFocus || answer.text !== "") || drop.waits || !!menus?.open && mine || view.Drag.active || opens.Drag.active
    property bool mine: false           // the open menu is about this one
    signal wantsKeys()
    onBusyChanged: if (!listed) core.tell(["hold", one.k, busy])
    Connections { target: card.menus; ignoreUnknownSignals: true; function onOpenChanged() { if (!card.menus.open) card.mine = false } function onUsed(at, gone) { if (card.mine) card.core.tell([gone ? "dismiss" : "expire", card.one.k]) } }

    implicitHeight: all_.implicitHeight + u * 1.1
    activeFocusOnTab: listed
    Accessible.role: listed ? Accessible.ListItem : Accessible.Notification
    Accessible.name: `${one.app ?? ""}: ${one.title ?? ""}`
    Accessible.description: one.plain ?? ""
    Keys.onDeletePressed: if (one.closes) close()
    Keys.onReturnPressed: go()
    Keys.onEnterPressed: go()

    // the message itself, not the button in it that was used last
    Item { id: me; focus: true }
    function take() { me.forceActiveFocus(Qt.TabFocusReason) }
    function close() { core.tell(["dismiss", one.k]) }
    function go() {
        if (one.default) core.act(card, one, "default")
        else if (window) card.showWindow()
        else if (listed && file !== "") open(file)
        else if (listed && job?.open) open(job.open)
    }
    signal showWindow()
    function open(url) { core.openUrl(card, url); core.tell(["expire", one.k]) }
    function when(t) {
        const m = Math.floor((now - t) / 60000), d = new Date(t)
        if (runs) return ""
        if (m < 1) return listed ? "Now" : ""
        if (m < 60) return `${m} min ago`
        if (m < 60 * 22) return Qt.formatTime(d, Qt.locale().timeFormat(Locale.ShortFormat).replace(/.ss?/i, ""))
        const days = Math.round((new Date(now).setHours(0, 0, 0, 0) - new Date(t).setHours(0, 0, 0, 0)) / 86400000)
        return days <= 1 ? "Yesterday" : days < 7 ? Qt.locale().dayName(d.getDay()) : Qt.formatDate(d, Qt.locale().dateFormat(Locale.ShortFormat))
    }
    function remaining() {
        const s = job && job.state === "runs" && job.speed > 0 ? (job.bytes[1] - job.bytes[0]) / job.speed : 0
        return s < 0.5 || s > 18000 ? "" : s < 60 ? `${Math.round(s)} s left` : s < 3600 ? `${Math.round(s / 60)} min left` : `${Math.round(s / 3600)} h left`
    }
    function size(b) {
        for (const [n, name] of [[1024 ** 4, "TiB"], [1024 ** 3, "GiB"], [1024 ** 2, "MiB"], [1024, "KiB"]]) if (b >= n) return `${(b / n).toFixed(b / n < 10 ? 1 : 0)} ${name}`
        return `${Math.round(b)} B`
    }
    // how fast it was, for the picture in the details
    property var past: []
    property var before: null
    onOneChanged: {
        if (!one.reply && answers) answers = false      // the app has ended, nobody would get the answer
        if (runs && job.bytes[0] > 0 && job.bytes[0] !== before) { before = job.bytes[0]; past = [...past.slice(-79), job.speed] }
        if (!listed && ring.running) ring.restart()
    }

    component Words: QQC2.Label { textFormat: Text.PlainText; color: card.look.ink; elide: Text.ElideRight; font.pixelSize: card.u * 0.76 }
    component Icon: Loader {
        property string source_
        active: source_ !== ""
        sourceComponent: card.look.picture
        onLoaded: item.source = Qt.binding(() => source_)
    }
    component Mini: Push { look: card.look; implicitHeight: card.u * 1.35 }

    HoverHandler { id: over; onHoveredChanged: if (hovered && !card.listed) card.core.tell(["seen", card.one.k]) }
    Rectangle {
        anchors.fill: parent
        radius: card.u * 0.45
        color: card.listed ? Qt.alpha(card.look.ink, over.hovered ? 0.085 : 0.05) : "#0c0c0d"
        border.color: card.activeFocus && card.listed ? card.look.accent : Qt.alpha(card.look.ink, card.listed ? 0 : 0.16)
        border.width: 1
        // something important
        Rectangle { visible: card.one.urgent === 2; x: 1; y: card.u * 0.45; width: Math.max(3, card.u * 0.18); height: parent.height - 2 * y; radius: width / 2; color: card.look.hot }
        // how long it stays. In steps: a smooth line would draw the screen anew the whole time
        Rectangle {
            id: rest
            property real part: 1
            visible: ring.running
            anchors { left: parent.left; bottom: parent.bottom; leftMargin: card.u * 0.45; bottomMargin: 1 }
            height: 2; radius: 1
            width: Math.round((parent.width - card.u * 0.9) * part)
            color: Qt.alpha(card.look.accent, 0.8)
            Timer {
                id: ring
                property double from: 0
                interval: Math.max(50, (card.one.stays ?? 0) / 100); repeat: true
                running: !card.listed && card.visible && card.line && !card.calm && (card.one.stays ?? 0) > 0 && !card.busy
                onRunningChanged: { from = Date.now(); rest.part = 1 }
                onTriggered: rest.part = Math.max(0, 1 - (Date.now() - from) / card.one.stays)
            }
        }
    }
    TapHandler {
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton
        onTapped: (p, b) => { if (b === Qt.MiddleButton) { if (card.one.closes) card.close() } else if (!card.listed && card.clicks) card.go() }
    }
    HoverHandler { enabled: !card.listed && card.clicks; cursorShape: Qt.PointingHandCursor }
    // with a finger: away to the side
    DragHandler {
        enabled: !!card.one.closes
        acceptedDevices: PointerDevice.TouchScreen
        yAxis.enabled: false
        onActiveChanged: if (!active) { if (Math.abs(card.x) > card.width * 0.3) card.close(); card.x = 0 }
    }
    // a file that is dragged over it: the app comes to the front, to take it
    DropArea {
        id: drop
        property bool waits: false
        anchors.fill: parent
        enabled: !card.listed && card.clicks && !view.Drag.active && !opens.Drag.active
        onEntered: { waits = true; soon.restart() }
        onPositionChanged: if (waits) soon.restart()
        onExited: { waits = false; soon.stop() }
        onDropped: waits = false
        Timer { id: soon; interval: 250; onTriggered: { drop.waits = false; card.go() } }
    }

    ColumnLayout {
        id: all_
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: card.u * 0.55; leftMargin: card.u * (card.one.urgent === 2 ? 0.75 : 0.65) }
        spacing: card.u * 0.4

        RowLayout {
            visible: card.head
            Layout.fillWidth: true
            Layout.topMargin: -card.u * 0.15
            spacing: card.u * 0.4
            Icon { source_: card.one.icon ?? ""; visible: active; Layout.preferredWidth: Math.round(card.u * 0.9); Layout.preferredHeight: Layout.preferredWidth }
            Words { Layout.fillWidth: true; text: (card.one.app ?? "") + (card.one.origin ? ` on ${card.one.origin}` : ""); color: card.look.dim; font.pixelSize: card.u * 0.68 }
            Words { text: card.remaining() || card.when(card.one.t ?? 0); visible: text !== ""; color: card.look.dim; font.pixelSize: card.u * 0.66 }
            Row {
                spacing: card.u * 0.15
                Mini { visible: !!card.one.gear; icon_: "configure-symbolic"; text: card.one.gearWords || "Settings for this app"; onClicked: card.core.settings(card, card.one) }
                Mini { visible: !!card.one.hides; icon_: "window-minimize-symbolic"; text: "Hide, it goes on"; onClicked: card.core.tell(["hide", card.one.k, true]) }
                Mini { visible: !!card.one.closes; icon_: "window-close-symbolic"; text: "Close"; onClicked: card.close() }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: card.u * 0.6
            // the picture of the message: who wrote, what cover. It is made small while it is read
            Item {
                readonly property string what: card.one.image ?? ""
                readonly property bool real: what.startsWith("file:")
                visible: what !== "" && card.file === ""
                Layout.preferredWidth: Math.round(card.u * 2.3); Layout.preferredHeight: Layout.preferredWidth
                Layout.alignment: Qt.AlignTop
                Image { anchors.fill: parent; visible: parent.real; source: parent.real ? parent.what : ""; sourceSize: Qt.size(192, 192); asynchronous: true; fillMode: Image.PreserveAspectFit; mipmap: true }
                Icon { anchors { fill: parent; margins: card.u * 0.1 } source_: parent.real ? "" : parent.what }
            }
            ColumnLayout {
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignTop
                spacing: card.u * 0.15
                RowLayout {
                    Layout.fillWidth: true
                    spacing: card.u * 0.4
                    Words { Layout.fillWidth: true; visible: text !== ""; text: card.one.title ?? ""; font.pixelSize: card.u * 0.8; font.weight: Font.DemiBold; wrapMode: Text.Wrap; maximumLineCount: 3 }
                    Item { Layout.fillWidth: true; visible: !card.head && !card.one.title }
                    Words { visible: !card.head && text !== ""; Layout.alignment: Qt.AlignTop; Layout.topMargin: card.u * 0.1; text: card.remaining() || card.when(card.one.t ?? 0); color: card.look.dim; font.pixelSize: card.u * 0.66 }
                    Mini { visible: !card.head && !!card.one.hidden; Layout.alignment: Qt.AlignTop; icon_: "window-restore-symbolic"; text: "Show it on the screen again"; onClicked: card.core.tell(["hide", card.one.k, false]) }
                    Mini { visible: !card.head && !!card.one.closes; Layout.alignment: Qt.AlignTop; Layout.topMargin: -card.u * 0.15; Layout.rightMargin: -card.u * 0.15; icon_: "window-close-symbolic"; text: "Close"; onClicked: card.close() }
                }
                Item {
                    id: place
                    readonly property real most: body.lineHeight * (card.listed ? 8 : 6)
                    readonly property bool longer: body.contentHeight > most + body.lineHeight * 0.6
                    Layout.fillWidth: true
                    visible: (card.one.body ?? "") !== ""
                    implicitHeight: longer && !card.all ? most : Math.min(body.contentHeight, body.lineHeight * 40)
                    clip: longer
                    // to mark and to copy
                    TextEdit {
                        id: body
                        readonly property string plain: card.one.plain ?? ""
                        readonly property real lineHeight: letters.lineSpacing
                        FontMetrics { id: letters; font: body.font }
                        width: parent.width
                        text: card.one.tags ? `<style>a{color:${card.look.accent}}</style>${card.one.body}` : plain
                        textFormat: card.one.tags ? TextEdit.RichText : TextEdit.PlainText
                        readOnly: true
                        selectByMouse: true
                        activeFocusOnPress: card.listed
                        wrapMode: TextEdit.Wrap
                        color: Qt.alpha(card.look.ink, 0.78)
                        selectionColor: card.look.accent
                        font.pixelSize: card.u * 0.74
                        onLinkActivated: l => card.open(l)
                        HoverHandler { cursorShape: body.hoveredLink !== "" || !card.listed && card.clicks ? Qt.PointingHandCursor : Qt.IBeamCursor }
                        TapHandler { acceptedButtons: Qt.LeftButton; enabled: !card.listed && card.clicks; onTapped: if (body.hoveredLink === "" && body.selectedText === "") card.go() }
                        TapHandler { acceptedButtons: Qt.MiddleButton; onTapped: if (card.one.closes) card.close() }
                        TapHandler { acceptedButtons: Qt.RightButton; onTapped: { card.mine = false; card.menus.text(body, body.hoveredLink) } }
                    }
                }
                Mini { visible: place.longer; text: card.all ? "Show less" : "Show all"; onClicked: card.all = !card.all }
            }
        }

        // pictures from inside of the text
        Repeater {
            model: card.one.pictures ?? []
            Image { required property string modelData; Layout.fillWidth: true; Layout.preferredHeight: status === Image.Ready ? Math.min(card.u * 9, implicitHeight * Math.min(1, width / implicitWidth)) : 0; source: modelData; sourceSize: Qt.size(640, 640); asynchronous: true; fillMode: Image.PreserveAspectFit; horizontalAlignment: Image.AlignLeft }
        }

        // what is in the file: click opens it, it can be dragged away
        Item {
            id: view
            visible: card.file !== ""
            Layout.fillWidth: true
            implicitHeight: card.file === "" ? 0 : card.u * (shown_ ? 7.5 : 3)
            readonly property bool shown_: !!inside.item?.shown
            Rectangle { anchors.fill: parent; radius: card.u * 0.35; color: Qt.alpha(card.look.ink, 0.05) }
            Loader { id: inside; anchors { fill: parent; margins: card.u * 0.25 } active: card.file !== ""; sourceComponent: card.look.preview; onLoaded: item.url = Qt.binding(() => card.file) }
            RowLayout {
                visible: !view.shown_
                anchors { fill: parent; margins: card.u * 0.5; rightMargin: card.u * 2.2 }
                spacing: card.u * 0.5
                Icon { source_: inside.item?.icon || "text-x-generic"; Layout.preferredWidth: Math.round(card.u * 1.7); Layout.preferredHeight: Layout.preferredWidth }
                Words { Layout.fillWidth: true; elide: Text.ElideMiddle; text: decodeURIComponent(card.file.replace(/\/$/, "").split("/").pop()) }
            }
            HoverHandler { cursorShape: Qt.OpenHandCursor }
            TapHandler { onTapped: card.open(card.file) }
            TapHandler { acceptedButtons: Qt.RightButton; onTapped: { card.mine = true; card.menus.file(view, card.file, false) } }
            TapHandler { acceptedDevices: PointerDevice.TouchScreen | PointerDevice.Stylus; onLongPressed: { card.mine = true; card.menus.file(view, card.file, false) } }
            Drag.dragType: Drag.Automatic
            Drag.supportedActions: Qt.CopyAction
            Drag.mimeData: ({ "text/uri-list": card.file })
            DragHandler { target: null; onActiveChanged: view.Drag.active = active }
            Mini { id: menu; anchors { right: parent.right; top: parent.top; margins: card.u * 0.3 } icon_: "overflow-menu-symbolic"; text: "More"; onClicked: { card.mine = true; card.menus.file(menu, card.file, true) } }
        }

        // a job
        ColumnLayout {
            visible: card.runs
            Layout.fillWidth: true
            spacing: card.u * 0.45
            RowLayout {
                Layout.fillWidth: true
                spacing: card.u * 0.5
                Rectangle {
                    id: bar
                    readonly property bool unknown: card.runs && !card.paused && (card.job.percent ?? 0) < 1 && (card.job.bytes[0] === 0 || card.job.bytes[1] === 0) && card.job.files[0] === 0
                    Layout.fillWidth: true
                    implicitHeight: Math.max(4, Math.round(card.u * 0.28)); radius: height / 2
                    color: Qt.alpha(card.look.ink, 0.14)
                    clip: true
                    Rectangle { visible: !bar.unknown; height: parent.height; radius: parent.radius; width: parent.width * (card.job?.percent ?? 0) / 100; color: card.paused ? card.look.dim : card.look.accent }
                    Rectangle {
                        visible: bar.unknown; height: parent.height; radius: parent.radius; width: parent.width * 0.3; color: card.look.accent
                        x: parent.width * 0.35
                        // ten steps a second are enough
                        Timer { property int step: 0; interval: 100; repeat: true; running: bar.unknown && card.visible && !card.calm; onTriggered: { step = (step + 1) % 26; parent.x = bar.width * (step / 20 - 0.3) } }
                    }
                }
                Words { visible: !bar.unknown; text: `${card.job?.percent ?? 0} %`; color: card.look.dim; font.pixelSize: card.u * 0.7; Layout.minimumWidth: card.u * 1.7; horizontalAlignment: Text.AlignRight }
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: card.u * 0.35
                Mini { visible: (card.job?.rows ?? []).length > 0 || (card.job?.speed ?? 0) > 0 || (card.job?.bytes[1] ?? 0) > 0; text: card.more ? "Less" : "Details"; onClicked: card.more = !card.more }
                Item { Layout.fillWidth: true }
                Mini { visible: !!card.job?.pause; text: card.paused ? "Go on" : "Pause"; onClicked: card.core.tell(["pause", card.one.k, !card.paused]) }
                Mini { visible: !!card.job?.cancel; text: "Cancel"; onClicked: card.core.tell(["cancel", card.one.k]) }
            }
            ColumnLayout {
                visible: card.more
                Layout.fillWidth: true
                spacing: card.u * 0.2
                Chart { visible: card.past.length > 1; Layout.fillWidth: true; look: card.look; points: card.past; words: b => card.size(b) + "/s" }
                Repeater {
                    model: {
                        const j = card.job
                        if (!card.more || !j) return []
                        const of = (p, one, many) => p[0] > 0 || p[1] > 1 ? [["", (p[0] > 0 && p[0] <= p[1] ? `${p[0]} of ${p[1]} ` : `${p[0] || p[1]} `) + ((p[1] || p[0]) === 1 ? one : many)]] : []
                        return [...(j.rows ?? []), ...(j.bytes[1] > 0 ? [["", `${card.size(j.bytes[0])} of ${card.size(j.bytes[1])}`]] : j.bytes[0] > 0 ? [["", card.size(j.bytes[0])]] : []), ...of(j.files, "file", "files"), ...of(j.dirs, "folder", "folders"), ...of(j.items, "item", "items"),
                            ...(j.speed > 0 ? [["", `${card.size(j.speed)}/s` + (j.elapsed > 0 && j.bytes[0] > 0 ? `, ${card.size(j.bytes[0] / j.elapsed * 1000)}/s on average` : "")]] : [])]
                    }
                    Words { required property var modelData; readonly property string plain: modelData[1]; Layout.fillWidth: true; text: (modelData[0] ? modelData[0].replace(/:$/, "") + ": " : "") + modelData[1]; color: card.look.dim; font.pixelSize: card.u * 0.68; elide: Text.ElideMiddle; wrapMode: Text.WrapAtWordBoundaryOrAnywhere; maximumLineCount: 4; TapHandler { acceptedButtons: Qt.RightButton; onTapped: { card.mine = false; card.menus.text(parent, "") } } }
                }
            }
        }
        RowLayout {
            id: result
            readonly property string url: card.job?.open ?? ""
            visible: url !== ""
            Layout.fillWidth: true
            spacing: card.u * 0.35
            Mini { id: opens; Layout.fillWidth: true; text: card.job?.one ? card.menus.openWords(result.url) : "Open the folder"; onClicked: card.open(result.url); Drag.dragType: Drag.Automatic; Drag.supportedActions: Qt.CopyAction; Drag.mimeData: ({ "text/uri-list": result.url }); DragHandler { target: null; onActiveChanged: opens.Drag.active = active } }
            Mini { id: menu2; icon_: "overflow-menu-symbolic"; text: "More"; onClicked: { card.mine = true; card.menus.file(menu2, result.url, true) } }
        }

        // buttons of the app
        GridLayout {
            id: buttons
            readonly property var l: [...(card.one.reply ? [["inline-reply", card.one.reply.words || "Reply"]] : []), ...(card.listed && card.one.default && !(card.one.actions ?? []).some(a => a[1] === (card.one.view || "Open")) ? [["default", card.one.view || "Open"]] : []), ...(card.one.actions ?? [])]
            visible: l.length > 0 && !card.answers
            Layout.fillWidth: true
            // long words get a line of their own
            columns: { const most = Math.max(...l.map(b => b[1].length), 1); return Math.max(1, Math.min(l.length, 3, Math.floor(card.width / (card.u * (1.6 + most * 0.42))))) }
            columnSpacing: card.u * 0.35; rowSpacing: columnSpacing
            Repeater {
                model: buttons.l.length
                Push {
                    required property int index
                    readonly property var b: buttons.l[index] ?? ["", ""]
                    look: card.look; text: b[1]; Layout.fillWidth: true; Layout.preferredWidth: 1
                    onClicked: if (b[0] === "inline-reply") card.beginAnswer(); else card.core.act(card, card.one, b[0])
                }
            }
        }
        RowLayout {
            visible: card.answers && !!card.one.reply
            Layout.fillWidth: true
            spacing: card.u * 0.35
            Field {
                id: answer
                Layout.fillWidth: true
                look: card.look
                placeholderText: card.one.reply?.hint || "Type a reply"
                Accessible.name: placeholderText
                Keys.onEscapePressed: card.answers = false
                onAccepted: send.clicked()
            }
            Push { id: send; look: card.look; main: true; implicitHeight: answer.implicitHeight; enabled: answer.text.trim() !== ""; text: card.one.reply?.button || "Send"; onClicked: if (enabled) { card.core.tell(["reply", card.one.k, answer.text]); card.answers = false; answer.clear() } }
        }
    }
    function beginAnswer() { answers = true; wantsKeys(); answer.forceActiveFocus() }
}
