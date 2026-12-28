/* FloppaOS Dual Boot: the page "Read first" when the installer was started by the Windows app. Made from the installer's own parts
 * (installer/calamares/branding/floppaos/FPage.qml, FCard.qml), so it needs an image that has them (0.6.41 on).
 * SPDX-License-Identifier: GPL-3.0-or-later */
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

FPage {
    title: "FloppaOS goes next to Windows"
    say: "Changed your mind? Close the installer and restart. The PC starts Windows again."
    FCard {
        picture: "backup"
        head: "Windows and your files stay"
        say: "The disk is already set up, so there is no disk page. FloppaOS goes only into the empty partition that the Windows app made. Still have a backup of your important files."
    }
    FCard {
        picture: "card"
        head: "Best with AMD Radeon, also for NVIDIA from GTX 16 and RTX 20 on"
        say: "The right driver is installed by itself. NVIDIA support is new and not confirmed on a real card yet. Games will not run well on older NVIDIA cards or on Intel graphics."
    }
    FCard {
        picture: "free"
        head: "A menu at every start"
        say: "It asks whether you want FloppaOS or Windows. FloppaOS is an early version and comes without a warranty, so you install it at your own risk."
    }
    Item { Layout.fillHeight: true }
}
