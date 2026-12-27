// SPDX-License-Identifier: GPL-3.0-or-later
// Colors and sizes, given by whoever shows a page (the taskbar, System Settings, the test)
import QtQuick

QtObject {
    property color accent: "#ee7a2a"
    property color ink: "#f2f2f2"
    property color dim: "#a0a0a8"
    property color hot: "#ff5c5c"
    property real u: 18
    // shows an icon, by its name in "source"
    property Component picture: null
}
