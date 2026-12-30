// SPDX-License-Identifier: GPL-3.0-or-later
// Colors and sizes, given by whoever shows the panel (the taskbar, the test). The same as in the sound and network panels
import QtQuick

QtObject {
    property color accent: "#ee7a2a"
    property color ink: "#f2f2f2"
    property color dim: "#a0a0a8"
    property color hot: "#ff5c5c"
    property real u: 18
    property int slow: 160              // how long something moves; 0 when animations are off
    // shows an icon, by its name in "source"
    property Component picture: null
}
