// SPDX-License-Identifier: GPL-3.0-or-later
// The apps on the taskbar. What is seen is ../ui, the windows are watched by a small program of its own (../core). Here is only what needs Plasma:
// settings, where the taskbar is, the window of the preview, the menu.
// It is installed under three names: ours, and the two of KDE's taskbar (icons, names) that are in everybody's settings already.
import QtQuick
import QtQuick.Layouts
import org.floppaos.tasks
import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid
import "menu.js" as Menus

PlasmoidItem {
    id: root
    readonly property var c: Plasmoid.configuration
    readonly property bool upright: Plasmoid.formFactor === PlasmaCore.Types.Vertical
    readonly property bool names: Plasmoid.pluginName === "org.kde.plasma.taskmanager" || c.names
    readonly property string edge: { switch (Plasmoid.location) { case PlasmaCore.Types.TopEdge: return "top"; case PlasmaCore.Types.LeftEdge: return "left"; case PlasmaCore.Types.RightEdge: return "right"; default: return "bottom" } }
    readonly property bool locked: Plasmoid.immutability === PlasmaCore.Types.SystemImmutable
    readonly property real gap: Kirigami.Units.gridUnit

    preferredRepresentation: fullRepresentation
    Plasmoid.constraintHints: Plasmoid.CanFillArea
    Plasmoid.icon: "preferences-system-windows"
    Plasmoid.status: list.attention && c.unhideOnAttention ? PlasmaCore.Types.NeedsAttentionStatus : PlasmaCore.Types.PassiveStatus
    toolTipMainText: ""
    toolTipSubText: ""

    Layout.fillWidth: upright || c.fill
    Layout.fillHeight: !upright || c.fill
    Layout.minimumWidth: upright ? 0 : Math.min(bar.length, gap * 2)
    Layout.minimumHeight: upright ? Math.min(bar.length, gap * 2) : 0
    Layout.preferredWidth: upright ? gap * 3 : Math.max(1, bar.length)
    Layout.preferredHeight: upright ? Math.max(1, bar.length) : gap * 2

    // the start menu pins apps with these
    readonly property bool supportsLaunchers: true
    function hasLauncher(url: url): bool { return list.pinned(url) }
    function addLauncher(url: url): void { if (!locked) list.pinUrls([url], -1) }
    function removeLauncher(url: url): void { if (!locked) list.unpinUrl(url) }

    Tasks {
        id: list
        launchers: root.c.launchers
        onLaunchersEdited: list => root.c.launchers = list
        onlyScreen: root.c.showOnlyCurrentScreen
        onlyDesktop: root.c.showOnlyCurrentDesktop
        onlyMinimized: root.c.showOnlyMinimized
        group: root.c.groupingStrategy > 0
        apart: root.c.groupingAppIdBlacklist
        room: root.names && root.c.onlyGroupWhenFull ? Math.max(1, bar.fitting) : 0
        sorting: root.c.sortingStrategy
        toFront: root.names && root.c.separateLaunchers
    }

    Look {
        id: colors
        u: Kirigami.Units.gridUnit * 1.05
        accent: Kirigami.Theme.highlightColor
        ink: Kirigami.Theme.textColor
        dim: Kirigami.Theme.disabledTextColor
        hot: Kirigami.Theme.negativeTextColor
        back: Kirigami.Theme.backgroundColor
        // gone for a moment: everybody who shows one makes it anew
        property bool fresh: true
        picture: fresh ? drawn : null
        readonly property Component drawn: Component { Kirigami.Icon { roundToIconSize: false; fallback: "application-x-executable" } }
        film: Component { Loader { property string window; readonly property bool there: item?.there ?? false; source: "Film.qml"; onLoaded: item.window = Qt.binding(() => window) } }
    }

    Connections { target: list; function onIconsNew() { colors.fresh = false; colors.fresh = true } }

    Bar {
        id: bar
        anchors.fill: parent
        tasks: list
        look: colors
        edge: root.edge
        names: root.names
        room: root.c.iconSpacing
        widest: root.c.taskMaxWidth
        lines: root.c.maxTextLines
        rows: root.c.maxStripes
        alwaysRows: root.c.forceStripes
        backwards: root.c.reverseMode !== (!root.upright && Application.layoutDirection === Qt.RightToLeft)
        showSound: root.c.indicateAudioStreams
        earWorks: root.c.interactiveMute
        hoverLight: root.c.taskHoverEffect
        wheelDoes: root.c.wheelEnabled
        wheelSkips: root.c.wheelSkipMinimized
        middleDoes: root.c.middleClickAction
        groupDoes: root.c.groupedTaskVisualization
        againMinimizes: root.c.minimizeActiveTaskOnClick
        previewed: popup.tile
        onPreviewWanted: (tile, now) => popup.want(tile, now)
        onPreviewUnwanted: tile => popup.leave(tile)
        onPreviewOver: popup.end()
        onMenuWanted: (tile, window) => menu.show(tile, window)
        onSplitWanted: tile => root.apart(tile.app, !root.isApart(tile.app))
    }
    onEdgeChanged: bar.placeAgain()
    Component.onCompleted: { list.showIn(bar); Qt.callLater(ownMenu) }

    // a right click anywhere on the taskbar: "Taskbar settings" in place of KDE's two windows (panel configuration, widgets)
    function ownMenu() { const p = Plasmoid.containment; if (p) list.ownMenu(p.internalAction("configure"), p.internalAction("add widgets"), Array.from(p.applets).map(a => a.internalAction("alternatives")).filter(a => a)) }
    Connections { target: Plasmoid.containment; function onContextualActionsAboutToShow() { root.ownMenu() } }

    function isApart(app) { return Array.from(c.groupingAppIdBlacklist).some(a => a === app || a + ".desktop" === app) }
    function apart(app, on) {
        const l = Array.from(c.groupingAppIdBlacklist).filter(a => a !== app && a + ".desktop" !== app && a !== "")
        if (on) l.push(app)
        c.groupingAppIdBlacklist = l
    }

    // the core does not start: say so, and offer KDE's taskbar
    Kirigami.Icon {
        visible: list.broken && !list.ready
        anchors.centerIn: parent
        width: Math.min(parent.width, parent.height, Kirigami.Units.iconSizes.medium); height: width
        source: "dialog-warning"
        PlasmaCore.ToolTipArea { anchors.fill: parent; mainText: "The apps cannot be shown"; subText: "Click here to go back to KDE's taskbar" }
        TapHandler { onTapped: list.useOld() }
    }

    // ---- the preview. It stands in Plasma's window for tips: that one never takes the keyboard away from the window in front (a game)
    Item {
        id: popup
        property Tile tile: null
        property Tile next: null
        property bool stay: false       // the mouse is in it
        property bool shown: false
        property bool second: false
        readonly property bool ours: shown && inside.Window.window !== null     // another tip can take the window over

        function want(t, now) {
            away.stop()
            if (menu.item || bar.dragging) return
            next = t
            if (now || shown) open()
            else soon.restart()
        }
        function open() {
            soon.stop()
            if (!next || next === tile && ours) return
            tile = next
            shown = true
            // two places by turns: the window moves along only when it gets another one
            second = !second
            const at = second ? here : there
            at.parent = tile
            at.showToolTip()
        }
        function leave(t) { if (next !== t) return; soon.stop(); next = null; if (shown) away.restart() }
        function end() {
            soon.stop(); away.stop()
            next = null; stay = false
            if (ours) here.hideImmediately()
            shown = false
            tile = null
        }
        onTileChanged: if (!tile && shown) end()        // the app is gone

        component Place: PlasmaCore.ToolTipArea {
            anchors.fill: parent
            z: -5
            interactive: true
            timeout: -1
            location: Plasmoid.location
            mainItem: inside
            onToolTipVisibleChanged: v => { if (!v && popup.shown && !popup.away.running) popup.end() }
        }
        Place { id: here }
        Place { id: there }

        property Timer soon: Timer { interval: Math.max(Kirigami.Units.toolTipDelay / 2, 200); onTriggered: popup.open() }
        property Timer away: Timer { interval: 220; onTriggered: if (!popup.stay) popup.end() }

        // its content is only there while somebody looks: no picture of a window is made for nothing
        Item {
            id: inside
            visible: false
            implicitWidth: content.item?.implicitWidth ?? 10
            implicitHeight: content.item?.implicitHeight ?? 10
            HoverHandler { onHoveredChanged: { popup.stay = hovered; if (hovered) popup.away.stop(); else popup.away.restart() } }
            Loader {
                id: content
                active: popup.shown
                anchors.fill: parent
                sourceComponent: Preview {
                    tasks: list
                    look: colors
                    tile: popup.tile
                    upright: root.upright
                    films: root.c.showToolTips && root.c.groupedTaskVisualization !== 3
                    controls: root.c.tooltipControls
                    lights: root.c.highlightWindows
                    widest: root.Screen.width - root.gap * 2
                    tallest: root.Screen.height - (root.upright ? 0 : bar.height) - root.gap * 3
                    onDone: popup.end()
                    onMenuWanted: window => menu.show(popup.tile, window)
                }
            }
        }
    }

    // ---- the menu
    QtObject {
        id: menu
        property QtObject item: null
        property Player player: null
        property Tile tile: null
        property string window
        readonly property Component sound: Component { Player { } }
        // what it plays is asked first. It answers in a few milliseconds; a player that hangs does not hold the menu up
        property Timer late: Timer { interval: 120; onTriggered: menu.open() }

        function show(t, w) {
            popup.end()
            tile = t; window = w
            player?.destroy()
            player = sound.createObject(root, { app: t.app, pids: t.windows.map(x => x.pid ?? 0) })
            player.looked.connect(() => { if (late.running) { late.stop(); open() } })
            late.restart()
        }
        function open() {
            if (!tile) return
            Plasmoid.contextualActionsAboutToShow()
            const about = list.at(tile.index), t = tile
            const all = Entries.entries(list, t.index, about, window, { kill: root.c.showKill, pins: !root.locked, group: root.c.groupingStrategy > 0, apart: root.isApart(t.app), player }, { apart: on => root.apart(t.app, on) })
            item?.destroy()
            item = Menus.build(root, t, all, root.edge)
            item.statusChanged.connect(() => { if (menu.item && Menus.closed(menu.item)) { menu.item.destroy(); menu.item = null } })
            item.openRelative()
        }
    }
}
