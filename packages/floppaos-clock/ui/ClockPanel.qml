// SPDX-License-Identifier: GPL-3.0-or-later
// The calendar that opens over the clock. Only Qt's own parts, so it can be looked at without KDE (test-panel.py)
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

Item {
    id: panel
    required property var clock         // clock.h
    required property var events        // events.h
    required property Look look
    property bool open: true
    property bool pinned: false
    signal pin(bool on)
    readonly property real u: look.u
    readonly property var conf: clock.conf ?? ({})
    readonly property string today: clock.now?.day ?? ""
    property string chosen: today
    property string kind: "days"
    property int year: 1970
    property int month: 1
    readonly property bool dated: (conf.enabledCalendarPlugins ?? []).length > 0
    readonly property bool several: places.length > 1
    readonly property bool two: dated || several
    property var places: []
    readonly property var about: { today; return chosen ? clock.ask(["day", chosen]) ?? ({}) : ({}) }
    readonly property var list: { events.days; conf; return dated && chosen ? clock.ask(["agenda", chosen, events.of(chosen)]) : [] }
    readonly property real wide: u * 21
    implicitWidth: two ? wide + u * 18 : wide
    implicitHeight: u * 22.5

    LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
    LayoutMirroring.childrenInherit: true

    Binding { target: panel.events; property: "on"; value: panel.open && panel.dated }
    Binding { target: panel.events; property: "plugins"; value: panel.conf.enabledCalendarPlugins ?? [] }
    onOpenChanged: if (open) { count(); home(false); pages.forceActiveFocus() }
    Component.onCompleted: { count(); home(false) }
    Connections {
        target: panel.clock
        function onTimeChanged() { if (panel.open && panel.several) panel.count() }
        function onConfChanged() { panel.count(); panel.turn(0) }
    }
    // the day ends while the calendar is open: today moves on, and what was chosen with it
    property string before: ""
    onTodayChanged: { if (chosen === before || chosen === "") { chosen = today; if (kind === "days") see(today, 0) } before = today }

    function count() { places = clock.ask(["zones"]) ?? [] }
    /// way: where the new page comes from. -1 left, 1 right, 0 it just appears
    function show(k, y, m, way) {
        const p = clock.ask(["page", k, y, m])
        if (!p) return
        kind = k; year = p.y; month = p.m
        if (k === "days") events.show(p.cells[0].id)
        pages.turn(p, way)
    }
    function turn(way) { show(kind, year + (kind === "months" ? way : kind === "years" ? way * 10 : 0), month + (kind === "days" ? way : 0), way) }
    function see(day, way) { show("days", Number(day.slice(0, 4)), Number(day.slice(5, 7)), way) }
    function home(moves) {
        chosen = today
        if (!today) return
        const there = Number(today.slice(0, 4)) * 12 + Number(today.slice(5, 7)), here = year * 12 + month
        see(today, moves && kind === "days" ? Math.sign(there - here) : 0)
    }
    function pick(id) {
        if (kind === "years") return show("months", Number(id), month, 0)
        if (kind === "months") return show("days", Number(id.slice(0, 4)), Number(id.slice(5, 7)), 0)
        chosen = id
        const way = Number(id.slice(0, 4)) * 12 + Number(id.slice(5, 7)) - year * 12 - month
        if (way) see(id, Math.sign(way))
    }
    // the keyboard moves what is chosen, also through months and years
    function step(days, months) {
        const to = clock.ask(["move", chosen || today, days, months])
        if (!to) return
        const way = to < chosen ? -1 : 1
        chosen = to
        const [y, m] = [Number(to.slice(0, 4)), Number(to.slice(5, 7))]
        if (kind === "days" ? y !== year || m !== month : kind === "months" ? y !== year : Math.floor(y / 10) !== Math.floor(year / 10)) show(kind, y, m, way)
    }
    readonly property string unit: ({ days: "month", months: "year", years: "ten years" })[kind]

    component Words: QQC2.Label { textFormat: Text.PlainText; color: panel.look.ink; font.pixelSize: panel.u * 0.8; elide: Text.ElideRight }
    component Head: RowLayout {
        id: head
        property string text
        property string does
        signal pressed()
        Layout.fillWidth: true
        spacing: panel.u * 0.5
        Words { text: head.text; color: panel.look.dim; font.pixelSize: panel.u * 0.72; font.weight: Font.DemiBold }
        Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Qt.alpha(panel.look.ink, 0.1) }
        Push { visible: head.does !== ""; look: panel.look; text: head.does; onClicked: head.pressed() }
    }
    component Arrow: Push {
        id: arrow
        property int way
        look: panel.look
        implicitWidth: panel.u * 1.7; implicitHeight: panel.u * 1.7
        contentItem: Canvas {
            readonly property var paint_: [arrow.look.ink, width, height, arrow.mirrored]
            onPaint_Changed: requestPaint()
            onPaint: { const c = getContext("2d"), s = arrow.u * 0.24, d = arrow.way * (arrow.mirrored ? -1 : 1); c.reset(); c.strokeStyle = arrow.look.ink; c.lineWidth = Math.max(1.5, arrow.u * 0.1); c.lineCap = "round"; c.lineJoin = "round"; c.beginPath(); c.moveTo(width / 2 - s * d * 0.5, height / 2 - s); c.lineTo(width / 2 + s * d * 0.5, height / 2); c.lineTo(width / 2 - s * d * 0.5, height / 2 + s); c.stroke() }
        }
        QQC2.ToolTip.visible: hovered; QQC2.ToolTip.delay: 600; QQC2.ToolTip.text: text
    }

    // ---- the chosen day, and the other places
    ColumnLayout {
        id: left
        visible: panel.two
        anchors { left: parent.left; top: parent.top; bottom: parent.bottom; margins: panel.u * 0.8; rightMargin: 0 }
        width: parent.width - right.width - panel.u * 2.8
        spacing: panel.u * 0.5
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 0
            Words { Layout.fillWidth: true; text: panel.about.title ?? ""; font.pixelSize: panel.u * 1.05; font.weight: Font.DemiBold; wrapMode: Text.Wrap; maximumLineCount: 2 }
            Words { Layout.fillWidth: true; text: ["Week " + (panel.about.week ?? ""), panel.events.days[panel.chosen]?.tip ?? ""].filter(t => t).join(", "); color: panel.look.dim; font.pixelSize: panel.u * 0.72 }
        }
        Head { visible: panel.dated; text: "Events"; does: panel.clock.calendar !== "" ? "Add" : ""; onPressed: panel.clock.openCalendar() }
        Agenda { visible: panel.dated; Layout.fillWidth: true; Layout.fillHeight: true; look: panel.look; events: panel.list; nothing: panel.chosen === panel.today ? "No events for today" : "No events for this day" }
        Head { visible: panel.several; text: "Time zones"; does: "Switch"; onPressed: panel.clock.open("kcm_clock") }
        Places { visible: panel.several; Layout.fillWidth: true; Layout.fillHeight: !panel.dated; Layout.preferredHeight: panel.dated ? Math.min(contentHeight, panel.u * 7) : -1; look: panel.look; model: panel.places }
    }
    Rectangle { visible: panel.two; anchors { right: right.left; rightMargin: panel.u * 0.6; top: parent.top; bottom: parent.bottom; margins: panel.u * 0.8 } width: 1; color: Qt.alpha(panel.look.ink, 0.1) }

    // ---- the calendar
    ColumnLayout {
        id: right
        anchors { right: parent.right; top: parent.top; bottom: parent.bottom; margins: panel.u * 0.8 }
        width: panel.two ? Math.round(Math.max(Math.min(panel.wide - panel.u * 1.6, parent.width * 0.55), parent.width * 0.5)) : parent.width - panel.u * 1.6
        spacing: panel.u * 0.55
        RowLayout {
            Layout.fillWidth: true
            spacing: panel.u * 0.35
            Words { id: title; objectName: "title"; Layout.fillWidth: true; text: pages.what.title ?? ""; fontSizeMode: Text.HorizontalFit; minimumPixelSize: panel.u * 0.8; font.pixelSize: panel.u * 1.2; font.weight: Font.DemiBold }
            Arrow { way: -1; text: "Previous " + panel.unit; onClicked: panel.turn(-1) }
            Push { look: panel.look; implicitHeight: panel.u * 1.7; text: "Today"; Accessible.description: "Back to today"; onClicked: panel.home(true) }
            Arrow { way: 1; text: "Next " + panel.unit; onClicked: panel.turn(1) }
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: panel.u * 0.35
            // days, months or years
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: panel.u * 1.7
                radius: panel.u * 0.4
                color: Qt.alpha(panel.look.ink, 0.05)
                RowLayout {
                    anchors.fill: parent
                    spacing: 0
                    Repeater {
                        model: [["days", "Days"], ["months", "Months"], ["years", "Years"]]
                        QQC2.AbstractButton {
                            id: tab
                            focusPolicy: Qt.TabFocus
                            required property var modelData
                            readonly property bool on: panel.kind === modelData[0]
                            Layout.fillWidth: true; Layout.fillHeight: true
                            Layout.preferredWidth: 1
                            text: modelData[1]
                            Accessible.role: Accessible.PageTab
                            Accessible.checked: on
                            onClicked: if (!on) panel.show(modelData[0], panel.year, panel.month, 0)
                            background: Rectangle { radius: panel.u * 0.4; color: Qt.alpha(panel.look.ink, tab.on ? 0.14 : tab.hovered ? 0.07 : 0); border.width: tab.visualFocus ? 2 : 0; border.color: panel.look.accent }
                            contentItem: Words { text: tab.text; color: tab.on ? panel.look.ink : panel.look.dim; font.pixelSize: panel.u * 0.74; font.weight: tab.on ? Font.DemiBold : Font.Normal; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                        }
                    }
                }
            }
            Push { look: panel.look; implicitHeight: panel.u * 1.7; icon_: "configure-symbolic"; text: "Clock settings"; onClicked: panel.clock.open("kcm_floppaos_clock") }
            Push { look: panel.look; implicitHeight: panel.u * 1.7; icon_: "window-pin-symbolic"; text: "Keep open"; main: panel.pinned; checkable: false; Accessible.role: Accessible.CheckBox; Accessible.checked: panel.pinned; onClicked: panel.pin(!panel.pinned) }
        }
        FocusScope {
            id: pages
            Layout.fillWidth: true
            Layout.fillHeight: true
            focus: true
            activeFocusOnTab: true
            clip: true
            property var what: ({})
            property Item front: one
            property real way: 0
            property real shift: 0          // 1: the old page, 0: the new one
            property bool keys: false
            function turn(p, w) {
                const old = front
                what = p
                if (old.what.kind === p.kind && old.what.cells?.[0].id === p.cells[0].id) { old.what = p; return }
                front = old === one ? other : one
                front.what = p
                way = w * (LayoutMirroring.enabled ? -1 : 1)
                slide.stop()
                shift = 1
                if (panel.look.slow > 0 && panel.open) slide.start(); else shift = 0
            }
            NumberAnimation { id: slide; target: pages; property: "shift"; to: 0; duration: panel.look.slow; easing.type: Easing.OutCubic }
            component Side: Page {
                readonly property bool first: pages.front === this
                width: pages.width; height: pages.height
                x: pages.way * (first ? pages.shift : pages.shift - 1) * width
                visible: first || pages.shift > 0
                enabled: first
                opacity: pages.way ? 1 : first ? 1 - pages.shift : pages.shift
                look: panel.look
                today: panel.today
                chosen: panel.chosen
                numbers: panel.conf.showWeekNumbers === true
                keys: pages.keys && pages.activeFocus
                marks: panel.dated ? panel.events.days : ({})
                onPicked: id => { pages.keys = false; pages.forceActiveFocus(); panel.pick(id) }
            }
            Side { id: one }
            Side { id: other }

            Keys.onPressed: e => {
                const far = e.modifiers & (Qt.ShiftModifier | Qt.ControlModifier), side = LayoutMirroring.enabled ? -1 : 1
                const go = (days, months, years) => panel.kind === "days" ? panel.step(days, 0) : panel.kind === "months" ? panel.step(0, months) : panel.step(0, years * 12)
                e.accepted = true
                switch (e.key) {
                case Qt.Key_Left: go(-side, -side, -side); break
                case Qt.Key_Right: go(side, side, side); break
                case Qt.Key_Up: go(-7, -3, -3); break
                case Qt.Key_Down: go(7, 3, 3); break
                case Qt.Key_PageUp: panel.kind === "days" ? panel.step(0, far ? -12 : -1) : panel.turn(-1); break
                case Qt.Key_PageDown: panel.kind === "days" ? panel.step(0, far ? 12 : 1) : panel.turn(1); break
                case Qt.Key_Home: panel.home(true); break
                case Qt.Key_Return: case Qt.Key_Enter: case Qt.Key_Space: panel.kind === "days" ? e.accepted = false : panel.pick(panel.chosen.slice(0, panel.kind === "months" ? 7 : 4)); break
                default: e.accepted = false
                }
                if (e.accepted) keys = true
            }
            WheelHandler {
                // one step for each notch, slowly for the fingers on a touchpad
                property real sum: 0
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                orientation: Qt.Vertical
                target: null
                onWheel: w => {
                    const d = w.angleDelta.y || w.angleDelta.x
                    sum = sum * d < 0 ? d : sum + d
                    for (; sum >= 120; sum -= 120) panel.turn(-1)
                    for (; sum <= -120; sum += 120) panel.turn(1)
                }
            }
            DragHandler {
                // a finger on a touch screen
                acceptedDevices: PointerDevice.TouchScreen | PointerDevice.Stylus
                target: null
                yAxis.enabled: false
                onActiveChanged: if (!active && Math.abs(activeTranslation.x) > pages.width * 0.15) panel.turn(activeTranslation.x < 0 ? 1 : -1)
            }
        }
        Words { visible: !panel.two; Layout.fillWidth: true; text: panel.about.title ? `${panel.about.title}, week ${panel.about.week}` : ""; color: panel.look.dim; font.pixelSize: panel.u * 0.74; horizontalAlignment: Text.AlignHCenter }
    }
}
