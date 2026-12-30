// SPDX-License-Identifier: GPL-3.0-or-later
// The letters of a keyboard layout, or its flag, or both
import QtQuick
import QtQuick.Controls as QQC2

Item {
    id: sign
    property string text
    property int style: 0               // 0 letters, 1 flag, 2 letters on the flag: the same as KDE's
    property var flag: null             // an Item with the picture, or nothing
    property color ink: "white"
    readonly property bool flies: style > 0 && !!flag && flag.valid
    implicitWidth: Math.max(implicitHeight, words.implicitWidth); implicitHeight: 22
    QQC2.Label {
        id: words
        visible: !sign.flies || sign.style === 2
        anchors.centerIn: parent
        width: Math.min(parent.width, implicitWidth); height: parent.height
        verticalAlignment: Text.AlignVCenter; horizontalAlignment: Text.AlignHCenter
        text: sign.text; textFormat: Text.PlainText; color: sign.ink
        font.weight: Font.DemiBold; font.pixelSize: Math.round(Math.min(sign.height, sign.width * 0.98) * (sign.text.length > 2 ? 0.44 : 0.6))
        style: sign.flies ? Text.Outline : Text.Normal; styleColor: "black"
        z: 1
    }
}
