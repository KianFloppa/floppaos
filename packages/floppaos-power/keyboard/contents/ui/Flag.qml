// SPDX-License-Identifier: GPL-3.0-or-later
// The flag of a layout. The pictures are those of the keyboard page in System Settings; without that page there are only letters
import QtQuick
import org.kde.kirigami as Kirigami
import org.kde.plasma.private.kcm_keyboard as Keyboard

Kirigami.Icon {
    property string code
    source: Keyboard.Flags.getIcon(code)
}
