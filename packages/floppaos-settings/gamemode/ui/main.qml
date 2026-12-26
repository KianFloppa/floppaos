// SPDX-License-Identifier: GPL-2.0-or-later
import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kcmutils as KCM
import org.kde.kirigami as Kirigami

KCM.SimpleKCM {
    id: root
    title: "Game Mode"
    implicitWidth: Kirigami.Units.gridUnit * 40
    implicitHeight: Kirigami.Units.gridUnit * 30

    // the bar makes the page narrower: "as needed" would come and go forever when the page only just fits
    verticalScrollBarPolicy: inside.tooLong ? QQC2.ScrollBar.AlwaysOn : QQC2.ScrollBar.AlwaysOff

    GameModePage {
        id: inside
        service: kcm
        ink: Kirigami.Theme.textColor
        dim: Kirigami.Theme.disabledTextColor
        good: Kirigami.Theme.positiveTextColor
        wait: Kirigami.Theme.neutralTextColor
        bad: Kirigami.Theme.negativeTextColor
        unit: Kirigami.Units.gridUnit
        // exactly what can be seen: a guess that is a little too big makes every page scroll a little
        room: Math.floor((root.flickable ? root.flickable.height : root.height - Kirigami.Units.gridUnit * 3) - root.topPadding - root.bottomPadding)
    }
}
