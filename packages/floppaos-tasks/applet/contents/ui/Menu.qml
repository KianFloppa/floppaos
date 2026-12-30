// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import org.kde.plasma.extras as Extras

Extras.Menu {
    property string edge: "bottom"
    readonly property Component entry: Component { Extras.MenuItem { } }
    placement: edge === "top" ? Extras.Menu.BottomPosedLeftAlignedPopup : edge === "left" ? Extras.Menu.RightPosedTopAlignedPopup : edge === "right" ? Extras.Menu.LeftPosedTopAlignedPopup : Extras.Menu.TopPosedLeftAlignedPopup
}
