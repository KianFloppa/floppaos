// SPDX-License-Identifier: GPL-3.0-or-later
// The clock in the taskbar and the calendar that opens over it. The core (../core) is inside of the parts in ../ui
import QtQuick
import QtQuick.Layouts
import org.floppaos.clock
import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

PlasmoidItem {
    id: root

    readonly property var c: Plasmoid.configuration
    readonly property bool desk: Plasmoid.formFactor !== PlasmaCore.Types.Horizontal && Plasmoid.formFactor !== PlasmaCore.Types.Vertical
    // somebody looks at what stands over the clock
    property bool tipShown: false
    property bool shown: root.expanded

    Clock {
        id: core
        conf: ({
            showDate: root.c.showDate, dateDisplayFormat: root.c.dateDisplayFormat, showSeconds: root.c.showSeconds, showLocalTimezone: root.c.showLocalTimezone, displayTimezoneFormat: root.c.displayTimezoneFormat,
            use24hFormat: root.c.use24hFormat, dateFormat: root.c.dateFormat, customDateFormat: root.c.customDateFormat, selectedTimeZones: Array.from(root.c.selectedTimeZones), lastSelectedTimezone: root.c.lastSelectedTimezone,
            autoFontAndSize: root.c.autoFontAndSize, fontFamily: root.c.fontFamily, fontWeight: root.c.fontWeight, italicText: root.c.italicText, fontSize: root.c.fontSize,
            showWeekNumbers: root.c.showWeekNumbers, firstDayOfWeek: root.c.firstDayOfWeek, enabledCalendarPlugins: Array.from(root.c.enabledCalendarPlugins)
        })
        // every second only while seconds can be seen somewhere, and nothing at all behind a game
        need: root.c.showSeconds === 2 && (seen || root.shown) || root.c.showSeconds > 0 && root.tipShown ? 2 : seen || root.shown || root.tipShown ? 1 : 0
    }
    Events { id: days }

    Plasmoid.backgroundHints: PlasmaCore.Types.ShadowBackground | PlasmaCore.Types.ConfigurableBackground
    Plasmoid.icon: "preferences-system-time"
    preferredRepresentation: compactRepresentation
    hideOnWindowDeactivate: !root.c.pin

    // the chosen place has to be one of the list
    function place() {
        const l = Array.from(root.c.selectedTimeZones)
        if (l.length && !l.includes(root.c.lastSelectedTimezone) && root.c.lastSelectedTimezone !== "Local") root.c.lastSelectedTimezone = l[0]
    }
    Connections {
        target: root.c
        function onSelectedTimeZonesChanged() { root.place() }
    }

    // Plasma gives every part of the taskbar a "Configure" entry with a window of KDE's. The settings of this one are the page Clock
    function noSettings() {
        const a = Plasmoid.internalAction("configure")
        if (a) { a.visible = false; a.enabled = false }
    }
    Component.onCompleted: { noSettings(); place(); core.copyMenu(copy) }
    Connections {
        target: Plasmoid
        function onContextualActionsAboutToShow() { root.noSettings() }
    }
    Plasmoid.contextualActions: [
        PlasmaCore.Action { id: copy; text: "Copy time or date"; icon.name: "edit-copy" },
        PlasmaCore.Action { text: "Adjust date and time"; icon.name: "preferences-system-time"; onTriggered: core.open("kcm_clock") },
        PlasmaCore.Action { text: "Clock settings"; icon.name: "configure"; onTriggered: core.open("kcm_floppaos_clock") }
    ]

    component Colors: Look {
        u: Kirigami.Units.gridUnit * 1.05
        accent: Kirigami.Theme.highlightColor
        ink: Kirigami.Theme.textColor
        dim: Kirigami.Theme.disabledTextColor
        hot: Kirigami.Theme.negativeTextColor
        slow: Kirigami.Units.longDuration
        picture: Component { Kirigami.Icon { } }
    }

    toolTipItem: Item {
        id: over
        implicitWidth: tip.implicitWidth + Kirigami.Units.gridUnit
        implicitHeight: tip.implicitHeight + Kirigami.Units.gridUnit
        Layout.minimumWidth: implicitWidth; Layout.maximumWidth: implicitWidth
        Layout.minimumHeight: implicitHeight; Layout.maximumHeight: implicitHeight
        readonly property bool there: Window.window?.visible ?? false
        property var said: ({ zones: [] })
        function look() { said = core.ask(["tip"]) ?? said }
        onThereChanged: { root.tipShown = there; if (there) look() }
        Component.onCompleted: look()
        Connections {
            target: core
            enabled: over.there
            function onTimeChanged() { over.look() }
        }
        Component.onDestruction: root.tipShown = false
        ClockTip {
            id: tip
            anchors.centerIn: parent
            look: Colors { }
            all: over.said
            more: [days.days[core.now.day]?.tip ?? "", core.calendar !== "" ? "Middle click: " + core.calendar : ""]
        }
    }

    compactRepresentation: MouseArea {
        id: place
        property bool was: false
        property int wheel: 0
        readonly property bool upright: Plasmoid.formFactor === PlasmaCore.Types.Vertical
        readonly property bool lost: core.now.lost === true
        Layout.fillWidth: upright
        Layout.fillHeight: !upright && !root.desk
        Layout.minimumWidth: root.desk ? Kirigami.Units.gridUnit * 3 : upright ? 0 : lost ? wrong.implicitWidth : Math.ceil(sign.implicitWidth)
        Layout.maximumWidth: root.desk || upright ? -1 : Layout.minimumWidth
        Layout.minimumHeight: root.desk ? Kirigami.Units.gridUnit * 3 : upright ? Math.ceil(lost ? wrong.implicitHeight : sign.implicitHeight) : 0
        Layout.maximumHeight: upright ? Layout.minimumHeight : -1
        hoverEnabled: true
        activeFocusOnTab: true
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton
        Accessible.role: Accessible.Button
        Accessible.name: `${core.time}, ${core.now.date}`
        Accessible.description: "Opens the calendar"
        Accessible.onPressAction: open()
        Keys.onReturnPressed: open()
        Keys.onSpacePressed: open()
        function open() { if (lost) core.open("kcm_clock"); else root.expanded = !root.expanded }
        onPressed: was = root.expanded
        onClicked: m => {
            if (m.button === Qt.MiddleButton) core.openCalendar()
            else if (lost) core.open("kcm_clock")
            else root.expanded = !was
        }
        // through the time zones
        onWheel: w => {
            if (!root.c.wheelChangesTimezone) { w.accepted = false; return }
            const l = core.ask(["sorted"]), d = (w.inverted ? -1 : 1) * (w.angleDelta.y || w.angleDelta.x)
            wheel = wheel * d < 0 ? d : wheel + d
            const steps = Math.trunc(wheel / 120)
            wheel -= steps * 120
            if (steps && l.length > 1) root.c.lastSelectedTimezone = l[((l.indexOf(root.c.lastSelectedTimezone) - steps) % l.length + l.length) % l.length]
        }
        Component.onCompleted: core.watch(place)
        ClockSign {
            id: sign
            visible: !place.lost
            anchors.fill: parent
            time: core.time
            now: core.now
            conf: core.conf
            ink: Kirigami.Theme.textColor
            plain: Kirigami.Theme.defaultFont
            small: Kirigami.Theme.smallFont.pixelSize
            dot: Screen.pixelDensity * 25.4 / 72
            kind: root.desk ? 2 : place.upright ? 1 : 0
        }
        Kirigami.Heading { id: wrong; visible: place.lost; anchors.fill: parent; level: 5; text: "Set a time zone"; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; wrapMode: Text.Wrap; textFormat: Text.PlainText }
    }

    fullRepresentation: Item {
        Layout.preferredWidth: panel.implicitWidth
        Layout.minimumWidth: panel.two ? Kirigami.Units.gridUnit * 38 : Kirigami.Units.gridUnit * 18
        Layout.maximumWidth: Kirigami.Units.gridUnit * 80
        Layout.preferredHeight: panel.implicitHeight
        Layout.minimumHeight: Kirigami.Units.gridUnit * 18
        Layout.maximumHeight: Kirigami.Units.gridUnit * 50
        ClockPanel {
            id: panel
            anchors.fill: parent
            clock: core
            events: days
            open: root.expanded
            pinned: root.c.pin
            onPin: on => root.c.pin = on
            look: Colors { }
        }
    }
}
