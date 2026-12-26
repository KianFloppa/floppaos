// SPDX-License-Identifier: GPL-2.0-or-later
import QtQuick
import org.kde.kcmutils as KCM
import org.kde.kirigami as Kirigami

KCM.SimpleKCM {
    id: root
    title: "Power"
    implicitWidth: Kirigami.Units.gridUnit * 40
    implicitHeight: Kirigami.Units.gridUnit * 26

    PowerPage {
        service: kcm
        accent: Kirigami.Theme.highlightColor
        ink: Kirigami.Theme.textColor
        dim: Kirigami.Theme.disabledTextColor
        good: Kirigami.Theme.positiveTextColor
        unit: Kirigami.Units.gridUnit
    }
}
