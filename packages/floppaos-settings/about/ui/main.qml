// SPDX-License-Identifier: GPL-2.0-or-later
import QtQuick
import org.kde.kcmutils as KCM
import org.kde.kirigami as Kirigami

KCM.SimpleKCM {
    title: "About this PC"
    implicitWidth: Kirigami.Units.gridUnit * 50
    implicitHeight: Kirigami.Units.gridUnit * 32

    AboutPage {
        service: kcm
        ink: Kirigami.Theme.textColor
        dim: Kirigami.Theme.disabledTextColor
        good: Kirigami.Theme.positiveTextColor
        bad: Kirigami.Theme.negativeTextColor
        unit: Kirigami.Units.gridUnit
        picture: Component { Kirigami.Icon { } }
    }
}
