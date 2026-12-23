// FloppaOS: the logo on black while the desktop loads. A still picture, no animation.
import QtQuick

Rectangle {
    color: "black"
    property int stage
    Image {
        anchors.centerIn: parent
        source: "images/logo.svg"
        sourceSize: Qt.size(96, 96)
    }
}
