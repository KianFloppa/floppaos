// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import org.kde.kcmutils as KCM
import org.kde.kirigami as Kirigami

KCM.SimpleKCM {
    id: root
    title: "Sound"
    implicitWidth: Kirigami.Units.gridUnit * 60
    implicitHeight: Kirigami.Units.gridUnit * 34

    SoundPage {
        sound: kcm.sound
        open: root.visible && Qt.application.state === Qt.ApplicationActive
        look: Look {
            u: Kirigami.Units.gridUnit
            accent: Kirigami.Theme.highlightColor
            ink: Kirigami.Theme.textColor
            dim: Kirigami.Theme.disabledTextColor
            hot: Kirigami.Theme.negativeTextColor
            picture: Component { Kirigami.Icon { fallback: "application-x-executable" } }
        }
    }
}
