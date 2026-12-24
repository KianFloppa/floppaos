import QtQuick 2.15
import QtQuick.Layouts 1.15
import QtQuick.Controls 2.15
import QtCore

import org.kde.plasma.plasmoid
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.extras as PlasmaExtras

import org.kde.plasma.private.kicker 0.1 as Kicker
import org.kde.coreaddons 1.0 as KCoreAddons
import org.kde.plasma.private.shell

import org.kde.kwindowsystem
import org.kde.kquickcontrolsaddons

import org.kde.plasma.components as PlasmaComponents3


import org.kde.kirigami as Kirigami
import org.kde.plasma.private.sessions
import org.kde.plasma.plasma5support as Plasma5Support

RowLayout{
    id: footer

    spacing: Kirigami.Units.largeSpacing

    KCoreAddons.KUser {   id: kuser  }
    Logic {   id: logic }

    SessionManagement {
        id: sessionManager
    }

    RowLayout{
        Image {
            id: iconUser
            source: {
                var faceUrl = kuser.faceIconUrl.toString()
                if (faceUrl !== "") {
                    return faceUrl
                }
                return "file:///usr/share/icons/Fluent-dark/scalable/places/user-identity.svg"
            }
            cache: false
            visible: source !== ""
            sourceSize.height: 24
            sourceSize.width: 24
            fillMode: Image.PreserveAspectFit
            Layout.alignment: Qt.AlignVCenter
            layer.enabled: true
            
            MouseArea {
                cursorShape: Qt.PointingHandCursor
                anchors.fill: parent
                onClicked: logic.runCommand("systemsettings kcm_users")
            }
        }

        PlasmaExtras.Heading {
            wrapMode: Text.NoWrap
            color: Kirigami.Theme.textColor
            level: 3
            font.bold: true
            text: qsTr(kuser.fullName)
            
            MouseArea {
                cursorShape: Qt.PointingHandCursor
                anchors.fill: parent
                onClicked: logic.runCommand("systemsettings kcm_users")
            }
        }   
    }


    PlasmaComponents3.ToolButton {
        icon.width: 24
        icon.height: 24
        icon.name:  "user-home"
        
        Layout.leftMargin: 10
        PlasmaComponents3.ToolTip.delay: 1000
        PlasmaComponents3.ToolTip.timeout: 1000
        PlasmaComponents3.ToolTip.visible: hovered
        PlasmaComponents3.ToolTip.text: i18n("User Home")
        
        onClicked: logic.openUrl(StandardPaths.writableLocation(StandardPaths.HomeLocation).toString())
    }

    PlasmaComponents3.ToolButton {
        icon.width: 24
        icon.height: 24
        icon.name:  "configure"
        Layout.leftMargin: 10
        PlasmaComponents3.ToolTip.delay: 1000
        PlasmaComponents3.ToolTip.timeout: 1000
        PlasmaComponents3.ToolTip.visible: hovered
        PlasmaComponents3.ToolTip.text: i18n("System Preferences")
        
        onClicked: logic.runCommand("systemsettings")
    }

    Item{
        Layout.fillWidth: true
    }

    PlasmaComponents3.ToolButton {
        icon.width: 24
        icon.height: 24
        icon.name: "system-lock-screen"
        
        Layout.rightMargin: 10
        PlasmaComponents3.ToolTip.delay: 1000
        PlasmaComponents3.ToolTip.timeout: 1000
        PlasmaComponents3.ToolTip.visible: hovered
        PlasmaComponents3.ToolTip.text: i18n("Logout")
        visible: sessionManager.canLock
        
        onClicked: sessionManager.requestLogout()
    }
    
    PlasmaComponents3.ToolButton {
        icon.width: 24
        icon.height: 24
        icon.name:  "system-suspend"
        Layout.rightMargin: 10
        PlasmaComponents3.ToolTip.delay: 1000
        PlasmaComponents3.ToolTip.timeout: 1000
        PlasmaComponents3.ToolTip.visible: hovered
        PlasmaComponents3.ToolTip.text: i18n("Sleep")
        
        onClicked: sessionManager.suspend()
    }

    // an update that needs a restart leaves this note until the PC has restarted (floppaos-setup, restart-needed)
    property bool restartNeeded: false
    property var restartInto: []   // "windows" and "menu", as far as this PC can do it
    Plasma5Support.DataSource {
        id: restartNote
        engine: "executable"
        connectedSources: []
        readonly property string note: "test -e /run/floppaos-restart-needed"
        readonly property string list: "/usr/lib/floppaos/restart-into list"
        function look() { connectSource(note); connectSource(list) }
        // once: what the PC starts next, FloppaOS stays the default
        function into(what) {
            connectSource("pkexec /usr/lib/floppaos/restart-into " + what + " && gdbus call --session --dest org.kde.Shutdown "
                          + "--object-path /Shutdown --method org.kde.Shutdown.logoutAndReboot")
        }
        onNewData: (source, data) => {
            if (source === note) footer.restartNeeded = data["exit code"] === 0
            if (source === list) footer.restartInto = data["stdout"].trim().split("\n")
            disconnectSource(source)
        }
        Component.onCompleted: look()
    }
    PlasmaExtras.Menu {
        id: restartMenu
        visualParent: restartButton
        placement: PlasmaExtras.Menu.TopPosedLeftAlignedPopup
        PlasmaExtras.MenuItem { text: i18n("Restart"); icon: "system-reboot"; onClicked: sessionManager.requestReboot() }
        PlasmaExtras.MenuItem { text: i18n("Restart into Windows"); icon: "computer"; onClicked: restartNote.into("windows") }
        PlasmaExtras.MenuItem {
            text: i18n("Restart to the boot menu"); icon: "view-list-text"
            visible: footer.restartInto.includes("menu")
            onClicked: restartNote.into("menu")
        }
    }
    Connections {
        target: kicker
        function onExpandedChanged() { if (kicker.expanded) restartNote.look() }
    }

    PlasmaComponents3.ToolButton {
        icon.width: 24
        icon.height: 24
        icon.name:  "system-reboot"
        Rectangle {
            visible: footer.restartNeeded
            width: 10; height: 10; radius: 5
            anchors { top: parent.top; right: parent.right; margins: 2 }
            color: "#ff9a2e"
            border { width: 1; color: Kirigami.Theme.backgroundColor }
        }
        Layout.rightMargin: 10
        PlasmaComponents3.ToolTip.delay: 1000
        PlasmaComponents3.ToolTip.timeout: 1000
        PlasmaComponents3.ToolTip.visible: hovered
        PlasmaComponents3.ToolTip.text: footer.restartNeeded ? i18n("Restart to finish the update") : i18n("Restart")
        
        id: restartButton
        onClicked: footer.restartInto.includes("windows") ? restartMenu.open() : sessionManager.requestReboot()
    }
    
    PlasmaComponents3.ToolButton {
        icon.width: 24
        icon.height: 24
        icon.name:  "system-shutdown"
        Layout.rightMargin: 10
        PlasmaComponents3.ToolTip.delay: 1000
        PlasmaComponents3.ToolTip.timeout: 1000
        PlasmaComponents3.ToolTip.visible: hovered
        PlasmaComponents3.ToolTip.text: i18n("Shutdown")
        
        onClicked: sessionManager.requestShutdown()
    }
}
