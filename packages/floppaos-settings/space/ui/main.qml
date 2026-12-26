// SPDX-License-Identifier: GPL-2.0-or-later
import QtQuick
import org.kde.kcmutils as KCM
import org.kde.kirigami as Kirigami

KCM.SimpleKCM {
    id: root
    title: "More space for FloppaOS"
    implicitWidth: Kirigami.Units.gridUnit * 50
    implicitHeight: Kirigami.Units.gridUnit * 34

    SpacePage {
        service: kcm
        accent: Kirigami.Theme.highlightColor
        ink: Kirigami.Theme.textColor
        dim: Kirigami.Theme.disabledTextColor
        good: Kirigami.Theme.positiveTextColor
        wait: Kirigami.Theme.neutralTextColor
        bad: Kirigami.Theme.negativeTextColor
        unit: Kirigami.Units.gridUnit
        room: root.height - Kirigami.Units.gridUnit * 4
        open: root.visible && Qt.application.state === Qt.ApplicationActive
        picture: Component { Kirigami.Icon { } }
    }
}
