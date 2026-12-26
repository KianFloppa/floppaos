// Settings of the living desktop, in System Settings, Wallpaper. SPDX-License-Identifier: GPL-3.0-or-later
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
    property alias cfg_ShowSum: sum.checked
    property alias cfg_ShowWho: who.checked
    property alias cfg_WhoThree: three.checked
    property alias cfg_ShowGame: game.checked
    property alias cfg_ShowPing: ping.checked
    property alias cfg_Colorful: colorful.checked
    property alias cfg_Move: move.checked
    property alias cfg_Pause: pause.checked
    spacing: Kirigami.Units.largeSpacing

    readonly property var example: [[cpu, "CPU", "24 %", 0.24, "", "#ff9a2e"], [gpu, "GPU", "61 %", 0.61, "", "#ff5d6c"], [ram, "RAM", "12.6 GB", 0.4, "", "#5aa9ff"], [vram, "VRAM", "5.1 GB", 0.32, "", "#b58cff"],
        [cpuTemp, "CPU temp", "48 °C", 0.33, "", "#ffc24a"], [gpuTemp, "GPU temp", "57 °C", 0.46, "", "#ff8a5c"], [net, "Down", "3.2 MB/s", 0.13, "down", "#3ee58f"], [net, "Up", "240 KB/s", 0.05, "up", "#4fd8ff"]]
        .filter(n => n[0].checked).map(n => ({ label: n[1], text: n[2], part: n[3], arrow: n[4], busy: true, color: colorful.checked ? n[5] : undefined }))

    GridLayout {
        Layout.alignment: Qt.AlignHCenter
        columns: root.width > 950 ? 5 : root.width > 570 ? 3 : 2
        columnSpacing: Kirigami.Units.largeSpacing
        rowSpacing: Kirigami.Units.largeSpacing
        Repeater {
            model: [["clock", "Clock"], ["corner", "Corner"], ["wander", "Wander"], ["outline", "Outline"], ["console", "Console"]]
            QQC2.AbstractButton {
                id: pick
                required property var modelData
                readonly property bool chosen: root.cfg_Style === modelData[0]
                Layout.preferredWidth: 176
                Layout.preferredHeight: 99 + name.implicitHeight + 8
                Accessible.name: modelData[1]
                onClicked: root.cfg_Style = modelData[0]
                contentItem: Item {
                    View {
                        width: parent.width
                        height: 99
                        look: pick.modelData[0]
                        still: true
                        move: false
                        place: root.cfg_Place
                        accent: root.cfg_Color
                        brightness: 0.45 + root.cfg_Brightness / 100 * 0.5
                        showTime: timeBox.checked
                        showDate: dateBox.checked
                        numbers: root.example.slice(0, 4)
                    }
                    Rectangle {
                        width: parent.width
                        height: 99
                        color: "transparent"
                        radius: 4
                        border.width: pick.chosen || pick.activeFocus ? 2 : 1
                        border.color: pick.chosen ? Kirigami.Theme.highlightColor : pick.hovered || pick.activeFocus ? Kirigami.Theme.hoverColor : Qt.alpha(Kirigami.Theme.textColor, 0.25)
                    }
                    QQC2.Label {
                        id: name
                        anchors { bottom: parent.bottom; horizontalCenter: parent.horizontalCenter }
                        text: pick.modelData[1]
                        font.bold: pick.chosen
                    }
                }
            }
        }
    }

    Kirigami.FormLayout {
        Layout.fillWidth: true
        twinFormLayouts: root.parentLayout ?? []

        QQC2.ComboBox {
            Kirigami.FormData.label: "Place:"
            visible: root.cfg_Style === "corner"
            model: ["Bottom left", "Bottom right", "Top left", "Top right"]
            currentIndex: root.cfg_Place
            onActivated: i => root.cfg_Place = i
        }
        RowLayout {
            Kirigami.FormData.label: "Color:"
            Repeater {
                model: ["#f58220", "#eceae7", "#5aa9ff", "#3ecfae", "#39ff88", "#ff5d6c", "#b58cff"]
                QQC2.AbstractButton {
                    id: swatch
                    required property string modelData
                    implicitWidth: 28
                    implicitHeight: 28
                    Accessible.name: "Color " + modelData
                    onClicked: root.cfg_Color = modelData
                    contentItem: Rectangle {
                        radius: width / 2
                        color: swatch.modelData
                        border.width: Qt.colorEqual(root.cfg_Color, swatch.modelData) ? 3 : 0
                        border.color: Kirigami.Theme.highlightColor
                    }
                }
            }
            KQuickControls.ColorButton {
                id: other
                dialogTitle: "Your own color"
            }
        }
        QQC2.CheckBox {
            id: colorful
            text: "Each number in its own color"
        }
        QQC2.Slider {
            Kirigami.FormData.label: "Size:"
            from: 60; to: 160; stepSize: 10
            value: root.cfg_Size
            onMoved: root.cfg_Size = value
        }
        QQC2.Slider {
            Kirigami.FormData.label: "Brightness:"
            from: 20; to: 100; stepSize: 5
            value: root.cfg_Brightness
            onMoved: root.cfg_Brightness = value
        }

        Item { Kirigami.FormData.isSection: true }
        GridLayout {
            Kirigami.FormData.label: "Show:"
            columns: 2
            columnSpacing: Kirigami.Units.gridUnit * 1.5
            QQC2.CheckBox { id: timeBox; text: "Time" }
            QQC2.CheckBox { id: dateBox; text: "Date" }
            QQC2.CheckBox { id: cpu; text: "CPU" }
            QQC2.CheckBox { id: cpuTemp; text: "CPU temperature" }
            QQC2.CheckBox { id: gpu; text: "GPU" }
            QQC2.CheckBox { id: gpuTemp; text: "GPU temperature" }
            QQC2.CheckBox { id: ram; text: "RAM" }
            QQC2.CheckBox { id: vram; text: "VRAM (graphics memory)" }
            QQC2.CheckBox { id: game; text: "GAME MODE ON and the network during a game" }
            QQC2.CheckBox { id: ping; text: "Ping and packet loss during a game"; enabled: game.checked }
            QQC2.CheckBox { id: net; text: "Internet, down and up" }
            QQC2.CheckBox { id: sum; text: "Internet since the PC started" }
            QQC2.CheckBox { id: disk; text: "Disk, reading and writing" }
            QQC2.CheckBox { id: clock; text: "Clock of CPU and GPU" }
            QQC2.CheckBox { id: power; text: "Power of the graphics card" }
        }

        QQC2.CheckBox {
            id: who
            Kirigami.FormData.label: "Which app:"
            text: "Under CPU, GPU, RAM, VRAM, internet and disk: the app that uses the most"
        }
        QQC2.CheckBox {
            id: three
            text: "The top three instead of one"
            enabled: who.checked
        }

        Item { Kirigami.FormData.isSection: true }
        QQC2.CheckBox {
            id: move
            Kirigami.FormData.label: "OLED screens:"
            text: "Move a little every minute, so nothing burns in"
        }
        QQC2.CheckBox {
            id: pause
            Kirigami.FormData.label: "Gaming:"
            text: "Stop while a game or a maximized window covers it"
        }
    }
}
