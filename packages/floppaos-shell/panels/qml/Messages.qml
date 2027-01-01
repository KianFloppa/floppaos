// SPDX-License-Identifier: GPL-3.0-or-later
// New messages, in a corner of the screen
import QtQuick
import QtQuick.Window
import org.floppaos.notifications
import org.kde.kirigami as Kirigami

Popups {
    readonly property int place: Notifications.state?.place ?? 0
    core: Notifications; menus: Menus
    upper: place > 0 && place < 4
    room: Screen.height * 0.8
    look: Look {
        u: Kirigami.Units.gridUnit * 1.05
        accent: Kirigami.Theme.highlightColor; ink: Kirigami.Theme.textColor; dim: Kirigami.Theme.disabledTextColor; hot: Kirigami.Theme.negativeTextColor
        picture: Component { Kirigami.Icon { fallback: "application-x-executable" } }
    }
}
