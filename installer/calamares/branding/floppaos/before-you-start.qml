// SPDX-License-Identifier: GPL-3.0-or-later
// The page "Read first" (Calamares' module notesqml, instance beforeyoustart): the three things somebody has to know before anything is
// chosen. Short, but nothing important left out: back up, which graphics cards, no warranty. Nothing is stored
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

FPage {
    title: "Three things first"
    say: "Takes half a minute to read."
    FCard {
        picture: "backup"
        head: "Back up what you want to keep"
        say: "The installer changes your disk, and a wrong choice there can delete files. Copy what matters to a USB drive or the cloud first, especially if FloppaOS goes next to Windows."
    }
    FCard {
        picture: "card"
        head: "Best with AMD Radeon, also for NVIDIA from GTX 16 and RTX 20 on"
        say: "The right driver is installed by itself. NVIDIA support is new and not confirmed on a real card yet. Games will not run well on older NVIDIA cards or on Intel graphics."
    }
    FCard {
        picture: "free"
        head: "Free, open, no ads"
        say: "FloppaOS is an early version, made by one person. It comes without a warranty, so you install it at your own risk."
    }
    Item { Layout.fillHeight: true }
}
