// SPDX-License-Identifier: GPL-3.0-or-later
// The apps on the taskbar. What is seen is ../ui, the windows are watched by a small program of its own (../core). Here is only what needs Plasma:
// settings, where the taskbar is, the window of the preview, the menu.
// It is installed under three names: ours, and the two of KDE's taskbar (icons, names) that are in everybody's settings already.
import QtQuick
import QtQuick.Layouts
import org.floppaos.tasks
import org.floppaos.tasks as Own
import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid
import "menu.js" as Menus

PlasmoidItem {
    id: root
    readonly property var c: Plasmoid.configuration
    readonly property bool upright: Plasmoid.formFactor === PlasmaCore.Types.Vertical
    readonly property bool names: Plasmoid.pluginName === "org.kde.plasma.taskmanager"
    readonly property string edge: { switch (Plasmoid.location) { case PlasmaCore.Types.TopEdge: return "top"; case PlasmaCore.Types.LeftEdge: return "left"; case PlasmaCore.Types.RightEdge: return "right"; default: return "bottom" } }
    readonly property bool locked: Plasmoid.immutability === PlasmaCore.Types.SystemImmutable
    readonly property real gap: Kirigami.Units.gridUnit

    preferredRepresentation: fullRepresentation
    Plasmoid.constraintHints: Plasmoid.CanFillArea
    Plasmoid.icon: "preferences-system-windows"
    Plasmoid.status: tasks.attention && c.unhideOnAttention ? PlasmaCore.Types.NeedsAttentionStatus : PlasmaCore.Types.PassiveStatus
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
    function hasLauncher(url: url): bool { return tasks.pinned(url) }
    function addLauncher(url: url): void { if (!locked) tasks.pinUrls([url], -1) }
    function removeLauncher(url: url): void { if (!locked) tasks.unpinUrl(url) }

    Tasks {
        id: tasks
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
        picture: Component { Kirigami.Icon { roundToIconSize: false; fallback: "application-x-executable" } }
        film: Component { Loader { property string window; readonly property bool there: item?.there ?? false; source: "Film.qml"; onLoaded: item.window = Qt.binding(() => window) } }
    }

    Bar {
        id: bar
        anchors.fill: parent
        tasks: tasks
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
        previewed: popup.item?.visible ? popup.tile : null
        onPreviewWanted: (tile, now) => popup.want(tile, now)
        onPreviewUnwanted: popup.leave()
        onPreviewOver: popup.end()
        onMenuWanted: (tile, window) => menu.show(tile, window)
        onSplitWanted: tile => root.apart(tile.app, !root.isApart(tile.app))
    }
    onEdgeChanged: bar.placeAgain()
    Component.onCompleted: tasks.showIn(bar)

    function isApart(app) { return Array.from(c.groupingAppIdBlacklist).some(a => a === app || a + ".desktop" === app) }
    function apart(app, on) {
        const l = Array.from(c.groupingAppIdBlacklist).filter(a => a !== app && a + ".desktop" !== app && a !== "")
        if (on) l.push(app)
        c.groupingAppIdBlacklist = l
    }

    // the core does not start: say so, and offer KDE's taskbar
    Kirigami.Icon {
        visible: tasks.broken && !tasks.ready
        anchors.centerIn: parent
        width: Math.min(parent.width, parent.height, Kirigami.Units.iconSizes.medium); height: width
        source: "dialog-warning"
        PlasmaCore.ToolTipArea { anchors.fill: parent; mainText: "The apps cannot be shown"; subText: "Click here to go back to KDE's taskbar" }
        TapHandler { onTapped: tasks.useOld() }
    }

    // ---- the preview: made when it is needed the first time, and gone from memory a while after
    Loader {
        id: popup
        property Tile tile: null
        property Tile next: null
        property bool stay: false       // the mouse is in it
        readonly property bool shown: item?.visible ?? false
        active: false

        function want(t, now) {
            away.stop()
            if (menu.item) return
            next = t
            if (now || shown) open()
            else soon.restart()
        }
        function open() {
            soon.stop()
            if (!next) return
            tile = next
            active = true
            item.show_()
            forget.stop()
        }
        function leave() { soon.stop(); next = null; if (shown) away.restart() }
        function end() { soon.stop(); away.stop(); next = null; stay = false; if (item) item.visible = false; forget.restart() }
        onTileChanged: if (!tile) end()     // the app is gone

        property Timer soon: Timer { interval: Math.max(Kirigami.Units.toolTipDelay / 2, 200); onTriggered: popup.open() }
        property Timer away: Timer { interval: 220; onTriggered: if (!popup.stay) popup.end() }
        property Timer forget: Timer { interval: 20000; onTriggered: popup.active = false }

        sourceComponent: PlasmaCore.PopupPlasmaWindow {
            id: win
            visible: false
            flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.WindowDoesNotAcceptFocus
            visualParent: popup.tile
            popupDirection: ({ bottom: Qt.TopEdge, top: Qt.BottomEdge, left: Qt.RightEdge, right: Qt.LeftEdge })[root.edge]
            margin: Kirigami.Units.smallSpacing
            animated: false
            width: mainItem.implicitWidth + leftPadding + rightPadding
            height: mainItem.implicitHeight + topPadding + bottomPadding
            function show_() { inside.live = true; visible = true }
            onVisibleChanged: if (!visible) inside.live = false
            mainItem: Item {
                id: inside
                property bool live: false
                implicitWidth: content.item?.implicitWidth ?? 10
                implicitHeight: content.item?.implicitHeight ?? 10
                HoverHandler { onHoveredChanged: { popup.stay = hovered; if (hovered) popup.away.stop(); else popup.away.restart() } }
                // no picture of a window is made while nobody looks
                Loader {
                    id: content
                    active: inside.live
                    anchors.fill: parent
                    sourceComponent: Preview {
                        tasks: tasks
                        look: colors
                        tile: popup.tile
                        upright: root.upright
                        films: root.c.showToolTips && root.c.groupedTaskVisualization !== 3
                        controls: root.c.tooltipControls
                        lights: root.c.highlightWindows
                        widest: (win.screen?.width ?? 1600) - root.gap
                        tallest: (win.screen?.height ?? 900) - (root.upright ? 0 : bar.height) - root.gap * 2
                        onDone: popup.end()
                        onMenuWanted: window => menu.show(popup.tile, window)
                    }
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
            const about = tasks.at(tile.index), t = tile
            const list = Menus.entries(tasks, t.index, about, window, { kill: root.c.showKill, pins: !root.locked, group: root.c.groupingStrategy > 0, apart: root.isApart(t.app), player }, { apart: on => root.apart(t.app, on) })
            item?.destroy()
            item = Menus.build(root, t, list, root.edge)
            item.statusChanged.connect(() => { if (menu.item && Menus.closed(menu.item)) { menu.item.destroy(); menu.item = null } })
            item.openRelative()
        }
    }
}
