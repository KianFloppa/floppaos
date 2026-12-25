/* FloppaOS Dual Boot: the "Before you start" page when the installer was started by the Windows app.
 * SPDX-License-Identifier: GPL-3.0-or-later */
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Pane {
    ColumnLayout {
        anchors.fill: parent
        spacing: 16

        Label {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            font.bold: true
            font.pointSize: 15
            text: "FloppaOS will be installed next to Windows"
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            text: "The disk is already set up. FloppaOS goes only into the empty partition that the Windows app made. "
                + "There is no disk page, and Windows and your files are not erased."
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            text: "After the installation a menu asks at every start whether you want FloppaOS or Windows."
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            text: "FloppaOS is a free hobby project and comes with no warranty. Installing it is at your own risk, "
                + "so have a backup of your important files."
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            font.bold: true
            text: "FloppaOS is made for AMD graphics cards (Radeon) and for NVIDIA from GTX 16 and RTX 20 on. NVIDIA support "
                + "is new: the driver is installed by itself."
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            opacity: 0.75
            text: "Changed your mind? Close the installer and restart. The PC starts Windows again."
        }
        Item { Layout.fillHeight: true }
    }
}
