// SPDX-License-Identifier: GPL-2.0-or-later
import QtQuick
import org.kde.kcmutils as KCM
import org.kde.kirigami as Kirigami

KCM.SimpleKCM {
    id: root
    title: "Home"
    implicitWidth: Kirigami.Units.gridUnit * 50
    implicitHeight: Kirigami.Units.gridUnit * 34

    HomePage {
        service: kcm
        accent: Kirigami.Theme.highlightColor
        ink: Kirigami.Theme.textColor
        dim: Kirigami.Theme.disabledTextColor
        unit: Kirigami.Units.gridUnit
        // exactly what can be seen: a guess that is a little too big makes every page scroll a little
        room: Math.floor((root.flickable ? root.flickable.height : root.height - Kirigami.Units.gridUnit * 3) - root.topPadding - root.bottomPadding)
        picture: Component { Kirigami.Icon { } }
    }
}
