// SPDX-License-Identifier: GPL-3.0-or-later
// What is in a window, live, as KWin sends it through PipeWire. Only made while the preview is open
import QtQuick
import org.kde.pipewire as PipeWire
import org.kde.taskmanager as Windows

PipeWire.PipeWireSourceItem {
    property alias window: ask.uuid
    readonly property bool there: ready
    nodeId: ask.nodeId
    Windows.ScreencastingRequest { id: ask }
}
