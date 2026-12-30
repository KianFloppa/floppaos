// SPDX-License-Identifier: GPL-3.0-or-later
// How loud an app is, 0 to 100
import QtQuick
import QtQuick.Templates as T

T.Slider {
    id: slide
    required property Look look
    from: 0; to: 100; stepSize: 1
    implicitHeight: look.u * 1.3
    implicitWidth: look.u * 6
    leftPadding: look.u * 0.3; rightPadding: leftPadding
    Accessible.name: "Volume of this app"
    wheelEnabled: true
    background: Rectangle {
        x: slide.leftPadding; y: Math.round((slide.height - height) / 2); width: slide.availableWidth; height: Math.max(3, Math.round(slide.look.u * 0.18)); radius: height / 2
        color: Qt.alpha(slide.look.ink, 0.2)
        Rectangle { width: parent.width * slide.visualPosition; height: parent.height; radius: parent.radius; color: slide.look.accent }
    }
    handle: Rectangle {
        x: slide.leftPadding + slide.visualPosition * (slide.availableWidth - width); y: Math.round((slide.height - height) / 2)
        width: Math.round(slide.look.u * 0.7); height: width; radius: width / 2; color: slide.look.ink
        border.width: slide.visualFocus ? 2 : 0; border.color: slide.look.accent
    }
}
