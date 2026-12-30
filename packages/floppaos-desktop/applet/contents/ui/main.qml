// SPDX-License-Identifier: GPL-3.0-or-later
// The desktop: icons (../ui, ../core) and the widgets that Plasma puts on it. The picture behind it is a wallpaper of Plasma, any of them
import QtQuick
import org.floppaos.desktop as Floppa
import org.kde.draganddrop as DragDrop
import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid
import org.kde.plasma.private.containmentlayoutmanager as Widgets

ContainmentItem {
    id: root
    // without the taskbar
    readonly property rect free: availableScreenRect && availableScreenRect.width > 0 ? availableScreenRect : Qt.rect(0, 0, width, height)
    property bool ready: Plasmoid.corona ? Plasmoid.corona.isScreenUiReady(root.screen) : true
    onScreenChanged: ready = Plasmoid.corona ? Plasmoid.corona.isScreenUiReady(root.screen) : true
    Connections {
        target: Plasmoid.corona
        ignoreUnknownSignals: true
        function onScreenUiReadyChanged(screen, is) { if (screen === root.screen) root.ready = is }
        function onEditModeChanged() { widgets.editMode = Plasmoid.corona.editMode }
    }

    // widgets and texts from elsewhere. Files are taken by the icons, which lie above
    DragDrop.DropArea {
        anchors.fill: parent
        preventStealing: true
        onDragEnter: e => { if (Plasmoid.immutable || e.mimeData.formats.indexOf("application/x-moz-tabbrowser-tab") !== -1) e.ignore() }
        onDragMove: e => { const w = widgets.minimumItemWidth, h = widgets.minimumItemHeight; widgets.showPlaceHolderAt(Qt.rect(e.x - root.free.x - w / 2, e.y - root.free.y - h / 2, w, h)) }
        onDragLeave: widgets.hidePlaceHolder()
        onDrop: e => {
            root.processMimeData(e.mimeData, e.x - widgets.placeHolder.width / 2, e.y - widgets.placeHolder.height / 2)
            e.accept(e.proposedAction)
            widgets.hidePlaceHolder()
        }

        Widgets.AppletsLayout {
            id: widgets
            x: root.free.x; y: root.free.y; width: root.free.width; height: root.free.height
            containment: Plasmoid
            containmentItem: root
            // where the widgets are: under the same names as in KDE's desktop
            configKey: `ItemGeometries-${Math.round(root.screenGeometry.width)}x${Math.round(root.screenGeometry.height)}`
            fallbackConfigKey: root.free.width > root.free.height ? "ItemGeometriesHorizontal" : "ItemGeometriesVertical"
            relayoutLock: width !== root.availableScreenRect.width || height !== root.availableScreenRect.height
            focusPolicy: Qt.StrongFocus
            editModeCondition: Plasmoid.immutable ? Widgets.AppletsLayout.Locked : Widgets.AppletsLayout.AfterPressAndHold
            onEditModeChanged: if (Plasmoid.corona) Plasmoid.corona.editMode = editMode
            minimumItemWidth: Kirigami.Units.gridUnit * 3; minimumItemHeight: minimumItemWidth
            cellWidth: Kirigami.Units.iconSizes.small; cellHeight: cellWidth
            defaultItemWidth: cellWidth * 6; defaultItemHeight: cellHeight * 6
            eventManagerToFilter: icons
            placeHolder: Widgets.PlaceHolder { }
            appletContainerComponent: Widgets.BasicAppletContainer {
                id: box
                editModeCondition: Plasmoid.immutable ? Widgets.ItemContainer.Locked : Widgets.ItemContainer.AfterPressAndHold
                configOverlaySource: "WidgetEdit.qml"
                onAppletChanged: if (applet) applet.visible = true
                Connections { target: widgets; function onEditModeChanged() { if (!widgets.editMode) box.cancelEdit() } }
                // onto another screen
                Drag.dragType: Drag.Automatic
                Drag.supportedActions: Qt.MoveAction
                Drag.mimeData: ({ "text/x-plasmoidinstanceid": applet ? Plasmoid.id + ":" + applet.plasmoid.id : "" })
                Drag.onDragFinished: { visible = true; if (applet) applet.visible = true }
                onUserDrag: (to, center) => {
                    const p = mapToItem(root.parent, center.x, center.y), other = root.containmentItemAt(p.x, p.y)
                    if (!other || other.plasmoid === Plasmoid) return
                    cancelEdit()
                    widgets.hidePlaceHolder()
                    grabToImage(r => { box.Drag.imageSource = r.url; box.visible = false; box.Drag.active = true })
                }
            }

            Floppa.Icons {
                id: icons
                anchors.fill: parent
                focus: true
                settings: Plasmoid.configuration
                place: Plasmoid
                screen: root.screen
                activity: Plasmoid.activity
                size: `${Math.round(root.screenGeometry.width)}x${Math.round(root.screenGeometry.height)}`
                ready: root.ready && root.screen >= 0 && root.screenGeometry.width > 0
            }
        }
    }

    Component.onCompleted: {
        for (const a of icons.desk.actions()) Plasmoid.contextualActions.push(a)
        const c = Plasmoid.internalAction("configure")
        if (c) c.text = "Desktop and wallpaper"
    }
}
