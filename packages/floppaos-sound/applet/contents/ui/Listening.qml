// SPDX-License-Identifier: GPL-3.0-or-later
// KDE's own sign in the taskbar while a program listens to the microphone. In a file of its own: without it the panel still works
import QtQuick
import org.kde.plasma.private.volume

QtObject {
    Component.onCompleted: MicrophoneIndicator.init()
}
