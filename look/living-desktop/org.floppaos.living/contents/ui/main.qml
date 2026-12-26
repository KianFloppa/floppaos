// FloppaOS "Living desktop": time and PC numbers on the black desktop (View.qml draws them).
// It reads and moves nothing while a full screen or maximized window covers it. SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Window
import org.kde.ksysguard.sensors as Sensors
import org.kde.plasma.plasmoid
import org.kde.taskmanager as TaskManager

WallpaperItem {
    id: root
    readonly property var cfg: root.configuration
    property bool covered: false
    readonly property bool running: !(cfg.Pause && covered)
    accentColor: "#f58220"

    // ---- is a window over the whole screen? ----
    TaskManager.VirtualDesktopInfo { id: desktops }
    TaskManager.ActivityInfo { id: activities }
    TaskManager.TasksModel {
        id: windows
        groupMode: TaskManager.TasksModel.GroupDisabled
        filterByScreen: true
        filterByVirtualDesktop: true
        filterByActivity: true
        screenGeometry: Qt.rect(root.Screen.virtualX, root.Screen.virtualY, root.Screen.width, root.Screen.height)
        virtualDesktop: desktops.currentDesktop
        activity: activities.currentActivity
        onDataChanged: look.restart()
        onCountChanged: look.restart()
    }
    Timer {
        id: look
        interval: 300
        running: true
        onTriggered: {
            let found = false
            for (let i = 0; i < windows.count && !found; i++) {
                const w = windows.makeModelIndex(i), is = role => windows.data(w, role) === true
                found = is(TaskManager.AbstractTasksModel.IsWindow) && !is(TaskManager.AbstractTasksModel.IsMinimized)
                    && (is(TaskManager.AbstractTasksModel.IsFullScreen) || is(TaskManager.AbstractTasksModel.IsMaximized))
            }
            root.covered = found
        }
    }

    // ---- numbers ----
    component Reading: Sensors.Sensor {
        property bool wanted: true
        enabled: wanted && root.running
        updateRateLimit: 2500
        readonly property bool ready: status === Sensors.Sensor.Ready && value !== undefined && !isNaN(Number(value))
    }
    Reading { id: cpu; sensorId: "cpu/all/usage"; wanted: root.cfg.ShowCpu }
    Reading { id: cpuTemp; sensorId: "cpu/all/averageTemperature"; wanted: root.cfg.ShowCpuTemp }
    Reading { id: gpu; sensorId: "gpu/all/usage"; wanted: root.cfg.ShowGpu }
    Reading { id: vram; sensorId: "gpu/all/usedVram"; wanted: root.cfg.ShowVram }
    Reading { id: vramAll; sensorId: "gpu/all/totalVram"; wanted: root.cfg.ShowVram }
    // the graphics card's number depends on the PC
    Reading { id: gpu0; sensorId: "gpu/gpu0/temperature"; wanted: root.cfg.ShowGpuTemp }
    Reading { id: gpu1; sensorId: "gpu/gpu1/temperature"; wanted: root.cfg.ShowGpuTemp }
    Reading { id: gpu2; sensorId: "gpu/gpu2/temperature"; wanted: root.cfg.ShowGpuTemp }
    Reading { id: ram; sensorId: "memory/physical/used"; wanted: root.cfg.ShowRam }
    Reading { id: ramAll; sensorId: "memory/physical/total"; wanted: root.cfg.ShowRam }
    Reading { id: downAll; sensorId: "network/all/totalDownload"; wanted: root.cfg.ShowNet; updateRateLimit: 1000 }
    Reading { id: upAll; sensorId: "network/all/totalUpload"; wanted: root.cfg.ShowNet; updateRateLimit: 1000 }
    Rate { id: down; sensor: downAll; running: downAll.enabled }
    Rate { id: up; sensor: upAll; running: upAll.enabled }

    readonly property var numbers: {
        const list = [], add = (wanted, sensor, label, text, part) => {
            if (wanted) list.push({ label: label, text: sensor && sensor.ready ? text(Number(sensor.value)) : "–", part: sensor && sensor.ready ? part(Number(sensor.value)) : 0 })
        }
        const percent = v => Math.round(v) + " %", degrees = v => Math.round(v) + " °C", gb = v => (v / 1073741824).toFixed(1) + " GB"
        const warm = v => (v - 25) / 70
        const card = [gpu0, gpu1, gpu2].find(s => s.ready && Number(s.value) > 0)
        add(cfg.ShowCpu, cpu, "CPU", percent, v => v / 100)
        add(cfg.ShowGpu, gpu, "GPU", percent, v => v / 100)
        add(cfg.ShowRam, ram, "RAM", gb, v => ramAll.ready ? v / Number(ramAll.value) : 0)
        add(cfg.ShowVram, vram, "VRAM", gb, v => vramAll.ready ? v / Number(vramAll.value) : 0)
        add(cfg.ShowCpuTemp, Number(cpuTemp.value) > 0 ? cpuTemp : null, "CPU temp", degrees, warm)
        add(cfg.ShowGpuTemp, card, "GPU temp", degrees, warm)
        const speed = v => v < 1000000 ? Math.round(v / 1000) + " KB/s" : (v / 1000000).toFixed(1) + " MB/s"
        add(cfg.ShowNet, down, "Down", speed, v => v / 25000000)
        add(cfg.ShowNet, up, "Up", speed, v => v / 5000000)
        return list
    }

    // ---- time: on the minute ----
    property date now: new Date()
    Timer {
        running: root.running
        triggeredOnStart: true
        interval: 60050 - root.now.getSeconds() * 1000 - root.now.getMilliseconds()
        repeat: true
        onTriggered: root.now = new Date()
    }

    View {
        anchors.fill: parent
        free: Qt.rect(0, 0, width, height - 56)   // above the taskbar
        look: root.cfg.Style
        place: root.cfg.Place
        accent: root.cfg.Color
        size: root.cfg.Size / 100
        brightness: root.cfg.Brightness / 100
        showTime: root.cfg.ShowTime
        showDate: root.cfg.ShowDate
        move: root.cfg.Move
        running: root.running
        numbers: root.numbers
        now: root.now
    }
}
