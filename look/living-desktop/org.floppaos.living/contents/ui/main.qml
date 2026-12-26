// FloppaOS "Living desktop": time and PC numbers on the black desktop (View.qml draws them).
// It reads and moves nothing while a full screen or maximized window covers it. SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Window
import org.kde.ksysguard.sensors as Sensors
import org.kde.plasma.plasma5support as Plasma5Support
import org.kde.plasma.plasmoid
import org.kde.taskmanager as TaskManager
import "Esports.js" as Esports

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
        const list = [], add = (wanted, sensor, label, text, part, more) => {
            if (wanted) list.push(Object.assign({ color: cfg.Colorful ? tint(colors[label]) : undefined, label: label, text: sensor && sensor.ready ? text(Number(sensor.value)) : "–", part: sensor && sensor.ready ? part(Number(sensor.value)) : 0 }, more || {}))
        }
        const percent = v => Math.round(v) + " %", degrees = v => Math.round(v) + " °C", gb = v => (v / 1073741824).toFixed(1) + " GB"
        const colors = { "CPU": "#ff9a2e", "GPU": "#ff5d6c", "RAM": "#5aa9ff", "VRAM": "#b58cff", "CPU temp": "#ffc24a", "GPU temp": "#ff8a5c", "Down": "#3ee58f", "Up": "#4fd8ff" }
        const light = 0.25 + cfg.Brightness / 100 * 0.75, tint = c => { const k = Qt.color(c); return Qt.rgba(k.r * light, k.g * light, k.b * light, 1) }
        const warm = v => (v - 25) / 70
        const card = [gpu0, gpu1, gpu2].find(s => s.ready && Number(s.value) > 0)
        add(cfg.ShowCpu, cpu, "CPU", percent, v => v / 100)
        add(cfg.ShowGpu, gpu, "GPU", percent, v => v / 100)
        add(cfg.ShowRam, ram, "RAM", gb, v => ramAll.ready ? v / Number(ramAll.value) : 0)
        add(cfg.ShowVram, vram, "VRAM", gb, v => vramAll.ready ? v / Number(vramAll.value) : 0)
        add(cfg.ShowCpuTemp, Number(cpuTemp.value) > 0 ? cpuTemp : null, "CPU temp", degrees, warm)
        add(cfg.ShowGpuTemp, card, "GPU temp", degrees, warm)
        const speed = v => v < 1000000 ? Math.round(v / 1000) + " KB/s" : (v / 1000000).toFixed(1) + " MB/s"
        const p = cfg.ShowPing && playing ? playing.ping : null
        if (p) {
            const tone = (bad, wait) => bad ? "#ff5c5c" : wait ? "#f5c542" : cfg.Colorful ? "#3ddc84" : undefined, own = c => c ? tint(c) : undefined
            list.push({ label: "Ping", text: p.now + " ms", part: p.now / 100, color: own(tone(p.now > 70, p.now > 35)) },
                      { label: "Packet loss", text: p.lost.toFixed(1) + " %", part: p.lost / 5, color: own(tone(p.lost >= 2, p.lost >= 0.5)) })
        }
        add(cfg.ShowNet, down, "Down", speed, v => v / 25000000, { arrow: "down", busy: down.value > 20000 })
        add(cfg.ShowNet, up, "Up", speed, v => v / 5000000, { arrow: "up", busy: up.value > 20000 })
        return list
    }

    // ---- Game Mode: its two services write down which game runs, and how the connection is ----
    property var playing: null          // Esports.read()
    property string said: ""
    Plasma5Support.DataSource {
        engine: "executable"
        readonly property string file: "cat /run/floppaos-gamemode/status /run/floppaos-gamenet/status 2>/dev/null"
        connectedSources: root.cfg.ShowGame && root.running ? [file] : []
        interval: root.playing && root.playing.game ? 3000 : 5000
        onNewData: (source, data) => {
            if (data.stdout === root.said) return   // nothing new: nothing to draw
            root.said = data.stdout
            root.playing = Esports.read(data.stdout)
        }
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
        gameOn: root.cfg.ShowGame && !!root.playing && root.playing.game !== ""
        game: gameOn ? root.playing.game : ""
        played: gameOn ? Esports.played(root.playing.since, root.now.getTime()) : ""
        overclock: gameOn ? root.playing.overclock : ""
        signs: root.cfg.ShowGame && root.playing ? root.playing.signs : []
    }
}
