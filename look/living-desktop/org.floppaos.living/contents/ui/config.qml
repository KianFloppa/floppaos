// Settings of the living desktop, in System Settings, Wallpaper: a big picture of how it will look, and what is on it as tiles.
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kquickcontrols as KQuickControls

ColumnLayout {
    id: root
    property var parentLayout
    property string cfg_Style
    property int cfg_Place
    property alias cfg_Color: other.color
    property int cfg_Size
    property int cfg_Brightness
    property alias cfg_ShowTime: timeBox.checked
    property alias cfg_ShowDate: dateBox.checked
    property alias cfg_ShowCpu: cpu.checked
    property alias cfg_ShowGpu: gpu.checked
    property alias cfg_ShowRam: ram.checked
    property alias cfg_ShowVram: vram.checked
    property alias cfg_ShowCpuTemp: cpuTemp.checked
    property alias cfg_ShowGpuTemp: gpuTemp.checked
    property alias cfg_ShowNet: net.checked
    property alias cfg_ShowDisk: disk.checked
    property alias cfg_ShowClock: clock.checked
    property alias cfg_ShowPower: power.checked
    property alias cfg_ShowWho: who.checked
    property alias cfg_WhoThree: three.checked
    property alias cfg_ShowMusic: music.checked
    property alias cfg_ShowGame: gameBox.checked
    property alias cfg_ShowPing: ping.checked
    property alias cfg_ShowFps: fps.checked
    property alias cfg_Colorful: colorful.checked
    property alias cfg_Center: centered.checked
    property alias cfg_Move: move.checked
    property alias cfg_Pause: pause.checked

    readonly property real unit: Kirigami.Units.gridUnit
    readonly property color ink: Kirigami.Theme.textColor
    readonly property color accent: Kirigami.Theme.highlightColor
    readonly property bool wide: width > unit * 52
    spacing: unit * 0.7

    // what the big picture shows: the same numbers in the same order as main.qml
    readonly property var apps: ({ "CPU": [["THE FINALS", "31 %"], ["Floppa Studio", "4 %"], ["Discord", "2 %"]], "GPU": [["THE FINALS", "88 %"], ["Desktop", "2 %"], ["Discord", "1 %"]],
        "RAM": [["THE FINALS", "7.9 GB"], ["Floppa Browser", "1.2 GB"], ["Discord", "0.6 GB"]], "VRAM": [["THE FINALS", "4.4 GB"], ["Desktop", "0.3 GB"], ["Discord", "0.1 GB"]],
        "Down": [["Steam", "3.1 MB/s"], ["Discord", "12 KB/s"], ["", ""]], "Up": [["Floppa Studio", "220 KB/s"], ["Discord", "11 KB/s"], ["", ""]], "Disk": [["Steam", "9.8 MB/s"], ["THE FINALS", "2.1 MB/s"], ["", ""]] })
    readonly property var example: [[fps, "FPS", "165", 0.69, "", "#f4f4f5"], [cpu, "CPU", "37 %", 0.37, "", "#ff9a2e"], [gpu, "GPU", "91 %", 0.91, "", "#ff5d6c"], [ram, "RAM", "12.6 GB", 0.4, "", "#5aa9ff"], [vram, "VRAM", "5.1 GB", 0.32, "", "#b58cff"],
        [cpuTemp, "CPU temp", "68 °C", 0.6, "", "#ffc24a"], [gpuTemp, "GPU temp", "57 °C", 0.46, "", "#ff8a5c"], [clock, "CPU clock", "5.21 GHz", 0.86, "", "#ffb56b"], [clock, "GPU clock", "3.29 GHz", 0.94, "", "#ff8f9a"],
        [power, "GPU power", "181 W", 0.52, "", "#ffd84a"], [ping, "Ping", "14 ms", 0.14, "", "#3ddc84"], [ping, "Packet loss", "0.0 %", 0, "", "#3ddc84"], [net, "Down", "3.2 MB/s", 0.13, "down", "#3ee58f"],
        [net, "Up", "240 KB/s", 0.05, "up", "#4fd8ff"], [disk, "Disk", "12.0 MB/s", 0.02, "", "#9ad0ff"]]
        .filter(n => n[0].checked && (n[0] !== ping && n[0] !== fps || gameBox.checked))
        .map(n => ({ label: n[1], text: n[2], part: n[3], arrow: n[4], busy: true, color: colorful.checked ? n[5] : undefined, who: who.checked && apps[n[1]] ? apps[n[1]].slice(0, three.checked ? 3 : 1) : [] }))

    component Words: QQC2.Label { color: root.ink; textFormat: Text.PlainText }
    // the desktop as it is on a screen, only smaller
    component Picture: Rectangle {
        id: picture
        property string look: root.cfg_Style
        property bool all: true
        color: "black"
        clip: true
        View {
            width: 1920
            height: 1080
            scale: picture.width / 1920
            transformOrigin: Item.TopLeft
            look: picture.look
            quiet: true
            running: false
            move: false
            place: root.cfg_Place
            accent: root.cfg_Color
            size: picture.all ? root.cfg_Size / 100 : 1.5
            brightness: root.cfg_Brightness / 100
            showTime: timeBox.checked
            showDate: dateBox.checked
            center: centered.checked
            numbers: picture.all ? root.example : root.example.slice(0, 4).map(n => Object.assign({}, n, { who: [] }))
            gameOn: picture.all && gameBox.checked
            game: "THE FINALS"
            played: "1:24 h"
            overclock: "FULL POWER"
            song: picture.all && music.checked ? ({ title: "A song", artist: "Who made it", length: 214000, playing: true, cover: null }) : null
            songAt: 83000
            signs: picture.all && gameBox.checked ? [{ text: "NETWORK OPTIMIZED: GAME AND STREAM", tone: "good" }, { text: "CONNECTION STABLE", tone: "good" }] : []
        }
    }
    component Card: Rectangle {
        id: card
        property string title
        property string say
        default property alias content: inside.data
        Layout.fillWidth: true
        Layout.fillHeight: true
        Layout.minimumHeight: implicitHeight
        implicitHeight: inside.implicitHeight + root.unit * 1.4
        radius: 10
        color: Qt.alpha(root.ink, 0.045)
        border.color: Qt.alpha(root.ink, 0.12)
        ColumnLayout {
            id: inside
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: root.unit * 0.7 }
            spacing: root.unit * 0.5
            RowLayout {
                Layout.fillWidth: true
                Words { text: card.title; font.weight: Font.DemiBold; font.pixelSize: root.unit * 0.95 }
                Words { Layout.fillWidth: true; text: card.say; opacity: 0.6; elide: Text.ElideRight }
            }
        }
    }
    // something that is on the desktop or not: its name and what it looks like there
    component Tile: QQC2.AbstractButton {
        id: tile
        property string say
        checkable: true
        Layout.fillWidth: true
        Layout.preferredWidth: 1
        implicitHeight: root.unit * 2.7
        opacity: enabled ? 1 : 0.4
        Accessible.role: Accessible.CheckBox
        Accessible.name: text
        background: Rectangle {
            radius: 8
            color: tile.checked ? Qt.alpha(root.accent, tile.hovered ? 0.26 : 0.17) : Qt.alpha(root.ink, tile.hovered ? 0.09 : 0.03)
            border.width: tile.visualFocus ? 2 : 1
            border.color: tile.checked || tile.visualFocus ? root.accent : Qt.alpha(root.ink, 0.12)
        }
        contentItem: ColumnLayout {
            spacing: 0
            Item { Layout.fillHeight: true }
            Words { Layout.fillWidth: true; Layout.leftMargin: root.unit * 0.5; Layout.rightMargin: root.unit * 0.3; text: tile.text; elide: Text.ElideRight; font.weight: Font.DemiBold; opacity: tile.checked ? 1 : 0.6 }
            Words { Layout.fillWidth: true; Layout.leftMargin: root.unit * 0.5; Layout.rightMargin: root.unit * 0.3; visible: tile.say !== ""; text: tile.say; elide: Text.ElideRight; font.pixelSize: root.unit * 0.66; opacity: 0.6 }
            Item { Layout.fillHeight: true }
        }
    }

    GridLayout {
        Layout.fillWidth: true
        Layout.fillHeight: false
        columns: root.wide ? 2 : 1
        columnSpacing: root.spacing
        rowSpacing: root.spacing

        Picture {
            id: big
            Layout.preferredWidth: root.wide ? Math.min(root.width * 0.5, (Kirigami.Units.gridUnit * 27) * 16 / 9) : root.width
            Layout.preferredHeight: width * 9 / 16
            Layout.alignment: Qt.AlignTop
            Rectangle { anchors.fill: parent; z: 1; color: "transparent"; border.color: Qt.alpha(root.ink, 0.2) }
        }
        ColumnLayout {
            spacing: root.spacing
            Layout.fillWidth: true
            Layout.fillHeight: true
            Card {
                title: "Style"
                Layout.fillHeight: false
                RowLayout {
                    Layout.fillWidth: true
                    spacing: root.unit * 0.4
                    Repeater {
                        model: [["clock", "Clock"], ["corner", "Corner"], ["wander", "Wander"], ["outline", "Outline"], ["console", "Console"]]
                        QQC2.AbstractButton {
                            id: pick
                            required property var modelData
                            readonly property bool chosen: root.cfg_Style === modelData[0]
                            Layout.fillWidth: true
                            Layout.preferredWidth: 1
                            implicitHeight: small.height + name.implicitHeight + 6
                            text: modelData[1]
                            Accessible.name: modelData[1]
                            onClicked: root.cfg_Style = modelData[0]
                            contentItem: Item {
                                Picture {
                                    id: small
                                    width: parent.width
                                    height: width * 9 / 16
                                    look: pick.modelData[0]
                                    all: false
                                }
                                Rectangle {
                                    anchors.fill: small
                                    color: "transparent"
                                    radius: 4
                                    border.width: pick.chosen || pick.visualFocus ? 2 : 1
                                    border.color: pick.chosen ? root.accent : Qt.alpha(root.ink, pick.hovered || pick.visualFocus ? 0.6 : 0.25)
                                }
                                Words { id: name; anchors { bottom: parent.bottom; horizontalCenter: parent.horizontalCenter } text: pick.text; font.weight: pick.chosen ? Font.DemiBold : Font.Normal }
                            }
                        }
                    }
                }
                RowLayout {
                    visible: root.cfg_Style === "corner"
                    Layout.fillWidth: true
                    spacing: root.unit * 0.4
                    Repeater {
                        model: ["Bottom left", "Bottom right", "Top left", "Top right"]
                        Tile {
                            id: corner
                            required property int index
                            required property string modelData
                            text: modelData
                            checkable: false
                            checked: root.cfg_Place === index
                            implicitHeight: root.unit * 1.9
                            onClicked: root.cfg_Place = index
                        }
                    }
                }
            }
            Card {
                title: "Look"
                Flow {
                    Layout.fillWidth: true
                    spacing: root.unit * 0.4
                    Repeater {
                        model: ["#f58220", "#eceae7", "#5aa9ff", "#3ecfae", "#39ff88", "#ff5d6c", "#b58cff"]
                        QQC2.AbstractButton {
                            id: swatch
                            required property string modelData
                            implicitWidth: root.unit * 1.7
                            implicitHeight: implicitWidth
                            Accessible.name: "Color " + modelData
                            onClicked: root.cfg_Color = modelData
                            contentItem: Rectangle {
                                radius: width / 2
                                color: swatch.modelData
                                border.width: Qt.colorEqual(root.cfg_Color, swatch.modelData) ? 3 : swatch.hovered ? 1 : 0
                                border.color: Qt.colorEqual(root.cfg_Color, swatch.modelData) ? root.accent : root.ink
                            }
                        }
                    }
                    KQuickControls.ColorButton {
                        id: other
                        dialogTitle: "Your own color"
                    }
                }
                GridLayout {
                    Layout.fillWidth: true
                    columns: 3
                    columnSpacing: root.unit * 0.6
                    rowSpacing: root.unit * 0.2
                    Words { text: "Size" }
                    QQC2.Slider { Layout.fillWidth: true; from: 60; to: 160; stepSize: 10; value: root.cfg_Size; onMoved: root.cfg_Size = value; Accessible.name: "Size" }
                    Words { Layout.preferredWidth: root.unit * 2.4; horizontalAlignment: Text.AlignRight; text: root.cfg_Size + " %"; opacity: 0.7 }
                    Words { text: "Brightness" }
                    QQC2.Slider { Layout.fillWidth: true; from: 20; to: 100; stepSize: 5; value: root.cfg_Brightness; onMoved: root.cfg_Brightness = value; Accessible.name: "Brightness" }
                    Words { Layout.preferredWidth: root.unit * 2.4; horizontalAlignment: Text.AlignRight; text: root.cfg_Brightness + " %"; opacity: 0.7 }
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: root.unit * 0.4
                    Tile { id: colorful; text: "Colorful"; say: "Each number its own color" }
                    Tile { id: centered; text: "Centered"; say: "Clock and Outline"; enabled: root.cfg_Style === "clock" || root.cfg_Style === "outline" }
                    Tile { id: move; text: "Protect OLED"; say: "Moves a little every minute" }
                    Tile { id: pause; text: "Pause when covered"; say: "By a game or big window" }
                }
            }
        }
    }

    Card {
        title: "What it shows"
        say: "Click to turn on or off"
        Layout.fillHeight: false
        GridLayout {
            Layout.fillWidth: true
            columns: root.width > root.unit * 88 ? 9 : root.width > root.unit * 58 ? 6 : root.width > root.unit * 40 ? 5 : 3
            columnSpacing: root.unit * 0.4
            rowSpacing: columnSpacing
            uniformCellWidths: true
            Tile { id: timeBox; text: "Time"; say: "22:22" }
            Tile { id: dateBox; text: "Date"; say: "Saturday 26 December" }
            Tile { id: music; text: "Music"; say: "What plays right now" }
            Tile { id: cpu; text: "CPU"; say: "37 %" }
            Tile { id: gpu; text: "GPU"; say: "91 %" }
            Tile { id: ram; text: "RAM"; say: "12.6 GB" }
            Tile { id: vram; text: "VRAM"; say: "Graphics memory" }
            Tile { id: cpuTemp; text: "CPU temperature"; say: "68 °C" }
            Tile { id: gpuTemp; text: "GPU temperature"; say: "57 °C" }
            Tile { id: clock; text: "Clocks"; say: "CPU and GPU, in GHz" }
            Tile { id: power; text: "GPU power"; say: "181 W" }
            Tile { id: net; text: "Internet"; say: "Down and up right now" }
            Tile { id: disk; text: "Disk"; say: "Reading and writing" }
            Tile { id: gameBox; text: "Game Mode"; say: "And the network, in games" }
            Tile { id: ping; text: "Ping"; say: "And packet loss, in games"; enabled: gameBox.checked }
            Tile { id: fps; text: "FPS"; say: "What the game makes, exactly"; enabled: gameBox.checked }
            Tile { id: who; text: "Which app"; say: "Uses the most of each" }
            Tile { id: three; text: "Top 3 apps"; say: "Instead of only one"; enabled: who.checked }
        }
    }
    Item { Layout.fillHeight: true }   // what is left of the window stays at the bottom
}
