// SPDX-License-Identifier: GPL-3.0-or-later
// Colors and sizes, given by whoever shows the taskbar (the applet, the test). The same as in our other panels
import QtQuick

QtObject {
    property color accent: "#ee7a2a"
    property color ink: "#f2f2f2"
    property color dim: "#a0a0a8"
    property color hot: "#ff5c5c"
    property color back: "#000000"
    property real u: 18
    // shows an icon, by its name in "source"
    property Component picture: null
    // shows what is in a window, by its id in "window"; "there" once there is a picture
    property Component film: null
}
