// SPDX-License-Identifier: GPL-2.0-or-later
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kcmutils as KCM
import org.kde.kirigami as Kirigami

KCM.SimpleKCM {
    id: root
    title: "Clock"
    implicitWidth: Kirigami.Units.gridUnit * 50
    implicitHeight: Kirigami.Units.gridUnit * 34

    // the bar makes the page narrower: "as needed" would come and go forever when the page only just fits
    verticalScrollBarPolicy: inside.tooLong ? QQC2.ScrollBar.AlwaysOn : QQC2.ScrollBar.AlwaysOff

    // KDE's add-ons for the calendar and its field for keys: without them the page just has less on it
    function part(code) { try { return Qt.createQmlObject(code, root) } catch (e) { return null } }
    readonly property var addons: part("import org.floppaos.clock; Events { }")

    ClockPage {
        id: inside
        service: kcm
        accent: Kirigami.Theme.highlightColor
        ink: Kirigami.Theme.textColor
        dim: Kirigami.Theme.disabledTextColor
        good: Kirigami.Theme.positiveTextColor
        wait: Kirigami.Theme.neutralTextColor
        bad: Kirigami.Theme.negativeTextColor
        unit: Kirigami.Units.gridUnit
        // exactly what can be seen: a guess that is a little too big makes every page scroll a little
        room: Math.floor((root.flickable ? root.flickable.height : root.height - Kirigami.Units.gridUnit * 3) - root.topPadding - root.bottomPadding)
        open: root.visible && Qt.application.state === Qt.ApplicationActive
        picture: Component { Kirigami.Icon { } }
        plugins: root.addons ? root.addons.all : []
        // the add-on's own settings, as in KDE's window. It keeps them itself when it is told to
        pluginPage: Component {
            Rectangle {
                id: frame
                property var plugin
                radius: 8
                color: "transparent"
                border.color: Qt.alpha(Kirigami.Theme.textColor, 0.12)
                clip: true
                Loader {
                    id: own
                    anchors { fill: parent; margins: 1; bottomMargin: save.height + Kirigami.Units.smallSpacing * 2 }
                    readonly property var what: frame.plugin
                    onWhatChanged: if (what?.page) source = what.page; else if (what?.module) sourceComponent = Qt.createComponent(what.module, what.component)
                }
                QQC2.Label { visible: own.status === Loader.Error; anchors.centerIn: parent; text: "This add-on's settings could not be opened." }
                QQC2.Button {
                    id: save
                    anchors { right: parent.right; bottom: parent.bottom; margins: Kirigami.Units.smallSpacing }
                    text: enabled ? "Save" : "Saved"
                    enabled: own.item?.unsavedChanges ?? false
                    onClicked: own.item.saveConfig()
                }
            }
        }
        keyField: Component {
            Loader {
                id: keys
                property string keys: ""
                signal chosen(string k)
                Component.onCompleted: setSource("KeyField.qml")
                Binding { target: keys.item; property: "keys"; value: keys.keys; when: keys.item !== null }
                Connections { target: keys.item; ignoreUnknownSignals: true; function onChosen(k) { keys.chosen(k) } }
            }
        }
    }
}
