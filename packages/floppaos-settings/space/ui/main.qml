// SPDX-License-Identifier: GPL-2.0-or-later
import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kcmutils as KCM
import org.kde.kirigami as Kirigami

KCM.SimpleKCM {
    id: root
    title: "More space for FloppaOS"
    implicitWidth: Kirigami.Units.gridUnit * 50
    implicitHeight: Kirigami.Units.gridUnit * 34

    // the bar makes the page narrower: "as needed" would come and go forever when the page only just fits
    verticalScrollBarPolicy: inside.tooLong ? QQC2.ScrollBar.AlwaysOn : QQC2.ScrollBar.AlwaysOff

    SpacePage {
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
    }
}
