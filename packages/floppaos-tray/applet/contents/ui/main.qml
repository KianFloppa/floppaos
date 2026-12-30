// SPDX-License-Identifier: GPL-3.0-or-later
// The tray: icons of apps and our panels in the taskbar, the rest behind an arrow, and one window over it for all panels. What goes where says
// the core (../core), what an icon looks like is in ../ui, the panels are loaded by ../ui/applets.cpp
import QtQuick
import QtQuick.Layouts
import org.floppaos.tray
import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PC
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

ContainmentItem {
    id: root

    readonly property var c: Plasmoid.configuration
    readonly property bool upright: Plasmoid.formFactor === PlasmaCore.Types.Vertical
    // where there is room for a menu or a window
    readonly property int side: Plasmoid.location === PlasmaCore.Types.TopEdge ? Qt.BottomEdge : Plasmoid.location === PlasmaCore.Types.LeftEdge ? Qt.RightEdge : Plasmoid.location === PlasmaCore.Types.RightEdge ? Qt.LeftEdge : Qt.TopEdge
    Plasmoid.containmentDisplayHints: PlasmaCore.Types.ContainmentDrawsPlasmoidHeading | PlasmaCore.Types.ContainmentForcesSquarePlasmoids
    // a taskbar that hides stays while the window is open
    Plasmoid.status: open ? PlasmaCore.Types.RequiresAttentionStatus : PlasmaCore.Types.PassiveStatus

    readonly property Look colors: Look {
        u: Kirigami.Units.gridUnit * 1.05
        accent: Kirigami.Theme.highlightColor
        ink: Kirigami.Theme.textColor
        dim: Kirigami.Theme.disabledTextColor
        hot: Kirigami.Theme.negativeTextColor
        picture: Component { Kirigami.Icon { fallback: "application-x-executable" } }
    }

    // ---- what there is
    property var fresh: []
    Tray {
        id: core
        applets: panels.list
        wishes: ({ shown: root.c.shownItems, hidden: root.c.hiddenItems, off: root.c.disabledStatusNotifiers, all: root.c.showAllItems })
        side: root.side
        still: root.open
        onItemsChanged: root.sort()
    }
    Applets {
        id: panels
        on: root.c.extraItems
        onLeaving: item => { if (item === root.active) root.close() }
        onTrayChanged: root.offer()
    }
    Component.onCompleted: {
        offer()
        panels.tray = root
    }
    // A panel that is new on this PC is switched on once. Not when it does the same as one that is there: ours and KDE's clipboard for example
    function offer() {
        const all = panels.all(), known = id => c.knownItems.includes(id) || c.extraItems.includes(id)
        const twice = p => p.replaces.some(known) || all.some(o => o.replaces.includes(p.id))
        const l = all.filter(p => p.plain && !c.knownItems.includes(p.id) && !twice(p)).map(p => p.id)
        if (!l.length) return
        const on = l.filter(id => !c.extraItems.includes(id))
        c.knownItems = [...c.knownItems, ...l]
        if (on.length) c.extraItems = [...c.extraItems, ...on]
    }
    Rows { id: bar }
    Rows { id: rest }
    function sort() {
        const l = core.items, a = l.filter(i => i.place === "bar"), b = l.filter(i => i.place === "behind")
        bar.take(a, b.map(i => i.key))
        rest.take(b, a.map(i => i.key))
    }

    // ---- the window over it: one panel, or what is behind the arrow
    property bool open: false
    property Item active: null
    function show(item) {
        const old = active
        active = item
        if (old && old !== item) old.expanded = false
        open = true
    }
    function close() {
        const old = active
        active = null
        open = false
        if (old) old.expanded = false
    }
    function toggle() { if (open && !active) close(); else show(null) }
    Connections { target: Plasmoid; function onActivated() { root.toggle() } }
    // every panel says itself when it wants to be seen: a click on its icon, a shortcut, a new device
    Instantiator {
        model: panels.list.map(p => p.id)
        delegate: Connections {
            required property string modelData
            readonly property bool inside: target && target.preferredRepresentation === target.fullRepresentation && target.fullRepresentation
            target: panels.item(modelData)
            function onExpandedChanged() {
                if (!target || inside) return
                if (target.expanded) root.show(target)
                else if (target === root.active) root.close()
            }
        }
    }

    // ---- in the taskbar
    Layout.minimumWidth: upright ? 0 : grid.width + (arrow.visible ? arrow.width : 0) + Kirigami.Units.smallSpacing
    Layout.minimumHeight: upright ? grid.height + (arrow.visible ? arrow.height : 0) + Kirigami.Units.smallSpacing : 0
    readonly property int thick: upright ? width : height
    readonly property int lines: c.scaleIconsToFit ? 1 : Math.max(1, Math.min(bar.list.count, Math.floor(thick / (Kirigami.Units.iconSizes.smallMedium + Kirigami.Units.smallSpacing))))
    readonly property int size: c.scaleIconsToFit ? Kirigami.Units.iconSizes.roundedIconSize(Math.min(thick, Kirigami.Units.iconSizes.enormous)) : Kirigami.Units.iconSizes.smallMedium
    readonly property int step: size + (thick < size ? 0 : Kirigami.Units.smallSpacing * c.iconSpacing)
    readonly property bool turned: c.reverseIconOrder !== (!upright && Application.layoutDirection === Qt.RightToLeft)

    component Place: PlasmaCore.ToolTipArea {
        id: place
        required property string key
        property Rows from
        property alias list: cell.list
        property alias size: cell.size
        readonly property var one: from.by[key] ?? ({})
        readonly property Item panel: one.kind === "applet" ? panels.item(key) : null
        active: panel ? !(root.open && root.active === panel) : mainText !== ""
        mainText: panel ? panel.toolTipMainText : one.tip?.[0] || one.title || ""
        subText: panel ? panel.toolTipSubText : one.tip?.[1] ?? ""
        textFormat: panel ? panel.toolTipTextFormat : Text.PlainText
        mainItem: panel?.toolTipItem ?? null
        location: list ? PlasmaCore.Types.RightEdge : Plasmoid.location
        Cell {
            id: cell
            anchors.fill: parent
            look: root.colors; tray: core
            one: place.one
            panel: place.panel
            on: root.open && !!panel && root.active === panel
            onPressed: panel?.Plasmoid.activated()
            onMenu: {
                place.hideImmediately()
                if (panel) panels.menu(place.key, cell, list ? Qt.BottomEdge : root.side)
                else if (one.kind === "background") quit.popup()
            }
            PC.Menu { id: quit; PC.MenuItem { text: "Open"; onClicked: core.bring(place.key) } PC.MenuItem { text: "Close this app"; onClicked: core.quit(place.key) } }
        }
        PC.BusyIndicator { anchors.centerIn: cell; width: cell.size; height: width; visible: running; running: place.panel?.Plasmoid.busy ?? false }
    }

    Item {
        id: grid
        readonly property int rows: Math.ceil(bar.list.count / root.lines)
        width: root.upright ? root.width : rows * root.step
        height: root.upright ? rows * root.step : root.height
        x: !root.upright && root.turned && arrow.visible ? arrow.width : 0
        y: root.upright && root.turned && arrow.visible ? arrow.height : 0
        Repeater {
            model: bar.list
            Place {
                required property int index
                readonly property int along: root.turned ? grid.rows - 1 - Math.floor(index / root.lines) : Math.floor(index / root.lines)
                readonly property real across: root.thick / root.lines
                from: bar
                size: root.size
                x: root.upright ? (index % root.lines) * across : along * root.step
                y: root.upright ? along * root.step : (index % root.lines) * across
                width: root.upright ? across : root.step
                height: root.upright ? root.step : across
            }
        }
    }
    PlasmaCore.ToolTipArea {
        id: arrow
        visible: rest.list.count > 0
        x: root.upright || root.turned ? 0 : grid.width
        y: root.upright && !root.turned ? grid.height : 0
        width: root.upright ? root.width : root.size; height: root.upright ? root.size : root.height
        mainText: root.open && !root.active ? "Hide" : "Show hidden icons"
        location: Plasmoid.location
        activeFocusOnTab: true
        Accessible.role: Accessible.Button
        Accessible.name: mainText
        Accessible.onPressAction: root.toggle()
        Keys.onPressed: e => { if ([Qt.Key_Space, Qt.Key_Return, Qt.Key_Enter].includes(e.key)) { root.toggle(); e.accepted = true } }
        Rectangle { anchors { fill: parent; topMargin: root.upright ? 0 : (parent.height - root.size) / 2 - root.colors.u * 0.3; bottomMargin: anchors.topMargin } radius: root.colors.u * 0.35; color: Qt.alpha(root.colors.ink, press.containsMouse ? 0.09 : 0); border.width: arrow.activeFocus ? 2 : 0; border.color: root.colors.accent }
        MouseArea {
            id: press
            property bool was: false
            anchors.fill: parent
            hoverEnabled: true
            onPressed: { was = root.open && !root.active; arrow.hideImmediately() }
            onClicked: if (was) root.close(); else root.show(null)
        }
        Canvas {
            anchors.centerIn: parent
            width: Math.round(root.size * 0.5); height: Math.round(root.size * 0.3)
            readonly property color ink: root.colors.ink
            onInkChanged: requestPaint()
            rotation: ({ [Qt.TopEdge]: 0, [Qt.BottomEdge]: 180, [Qt.RightEdge]: 90, [Qt.LeftEdge]: -90 })[root.side] + (root.open && !root.active ? 180 : 0)
            Behavior on rotation { NumberAnimation { duration: 120 } }
            onPaint: { const p = getContext("2d"); p.reset(); p.strokeStyle = ink; p.lineWidth = Math.max(1.5, height * 0.22); p.lineCap = "round"; p.lineJoin = "round"; p.beginPath(); p.moveTo(1.5, height - 1.5); p.lineTo(width / 2, 1.5); p.lineTo(width - 1.5, height - 1.5); p.stroke() }
        }
    }
    // a panel from the list of widgets, dropped on the tray
    DropArea {
        anchors.fill: parent
        keys: ["text/x-plasmoidservicename"]
        onDropped: d => {
            const id = d.getDataAsString("text/x-plasmoidservicename")
            if (panels.all().some(p => p.id === id) && !root.c.extraItems.includes(id)) { root.c.extraItems = [...root.c.extraItems, id]; d.accept() }
        }
    }

    PlasmaCore.AppletPopup {
        id: popup
        objectName: "popupWindow"
        visualParent: root
        appletInterface: root       // keeps the size that somebody gave it
        popupDirection: root.side
        margin: Plasmoid.containmentDisplayHints & PlasmaCore.Types.ContainmentPrefersFloatingApplets ? Kirigami.Units.largeSpacing : 0
        floating: Plasmoid.location === PlasmaCore.Types.Floating
        removeBorderStrategy: floating ? PlasmaCore.AppletPopup.AtScreenEdges : PlasmaCore.AppletPopup.AtScreenEdges | PlasmaCore.AppletPopup.AtPanelEdges
        backgroundHints: Plasmoid.containmentDisplayHints & PlasmaCore.Types.ContainmentPrefersOpaqueBackground ? PlasmaCore.AppletPopup.SolidBackground : PlasmaCore.AppletPopup.StandardBackground
        // a panel can ask to stay, while a device is paired for example
        hideOnWindowDeactivate: !root.c.pin && (root.active?.hideOnWindowDeactivate ?? true) !== false
        visible: root.open
        onVisibleChanged: {
            if (visible) { requestActivate(); Qt.callLater(stage.focusIt) }
            else gone.restart()
        }
        mainItem: FocusScope {
            id: window
            Layout.minimumWidth: Kirigami.Units.gridUnit * 24
            Layout.minimumHeight: Kirigami.Units.gridUnit * 24
            focus: true
            Keys.onEscapePressed: root.close()

            RowLayout {
                id: head
                anchors { left: parent.left; right: parent.right; top: parent.top; margins: Kirigami.Units.smallSpacing }
                spacing: Kirigami.Units.smallSpacing
                component Tool: PC.ToolButton { display: PC.AbstractButton.IconOnly; PC.ToolTip { text: parent.text } }
                Tool {
                    visible: !!root.active && (rest.list.count > 0 || back)
                    readonly property var back: root.active?.backAction?.enabled ? root.active.backAction : null
                    icon.name: mirrored ? "go-previous-symbolic-rtl" : "go-previous-symbolic"
                    text: "Back"
                    onClicked: if (back) back.trigger(); else root.show(null)
                }
                Kirigami.Heading {
                    Layout.fillWidth: true
                    leftPadding: root.active ? 0 : Kirigami.Units.largeSpacing
                    level: 1; elide: Text.ElideRight; maximumLineCount: 1; textFormat: Text.PlainText
                    text: root.active ? root.active.Plasmoid.title : "Hidden icons"
                }
                Repeater {
                    model: root.active ? Array.from(root.active.Plasmoid.contextualActions).filter(a => a && !a.isSeparator && a.priority === PlasmaCore.Action.HighPriority) : []
                    Tool {
                        required property var modelData
                        visible: modelData.visible; enabled: modelData.enabled; checkable: modelData.checkable; checked: modelData.checked
                        icon.name: modelData.icon.name
                        text: modelData.text
                        onClicked: modelData.trigger()
                    }
                }
                Tool {
                    id: more
                    visible: !!root.active && Array.from(root.active.Plasmoid.contextualActions).some(a => a && !a.isSeparator && a.visible && a.priority !== PlasmaCore.Action.HighPriority)
                    icon.name: "application-menu"
                    text: "More"
                    onClicked: panels.menu(root.active.Plasmoid.pluginName, more, Qt.BottomEdge)
                }
                Tool {
                    readonly property var does: (root.active ?? root).Plasmoid.internalAction("configure")
                    visible: !!does && does.visible
                    icon.name: "configure"
                    text: does?.text ?? ""
                    onClicked: does.trigger()
                }
                Tool { checkable: true; checked: root.c.pin; icon.name: "window-pin"; text: "Keep open"; onToggled: root.c.pin = checked }
            }
            Rectangle { id: line; anchors { left: parent.left; right: parent.right; top: head.bottom; topMargin: Kirigami.Units.smallSpacing } height: 1; color: Qt.alpha(root.colors.ink, 0.1) }

            Behind {
                anchors { left: parent.left; right: parent.right; top: line.bottom; bottom: parent.bottom }
                visible: !root.active
                look: root.colors
                model: rest.list
                delegate: Place { from: rest; list: true; size: Kirigami.Units.iconSizes.medium; width: GridView.view.cellWidth; height: GridView.view.cellHeight }
            }
            FocusScope {
                id: stage
                anchors { left: parent.left; right: parent.right; top: line.bottom; bottom: parent.bottom }
                visible: !!root.active
                focus: true
                readonly property Item page: root.active?.fullRepresentationItem ?? null
                property Item last: null
                function focusIt() { if (root.open && page) page.forceActiveFocus() }
                onPageChanged: {
                    if (last && last !== page) { last.anchors.fill = undefined; last.visible = false; last.parent = null }
                    last = page
                    if (!page) return
                    page.anchors.fill = undefined
                    page.parent = stage
                    page.anchors.fill = stage
                    page.visible = true
                    if (page.header?.background) page.header.background.visible = false
                    if (page.footer?.background) page.footer.background.visible = false
                    Qt.callLater(focusIt)
                }
            }
        }
    }
    // it was closed from outside: a click somewhere else. A moment later, so that a click on the same icon does not open it again
    Timer { id: gone; interval: 100; onTriggered: if (!popup.visible && root.open) root.close() }
}
