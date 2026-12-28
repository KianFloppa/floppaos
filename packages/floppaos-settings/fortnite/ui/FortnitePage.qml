// SPDX-License-Identifier: GPL-2.0-or-later
// What is on the page Secure Boot: Secure Boot for the normal FloppaOS, and Fortnite mode. Only one of the two can be on. Only Qt's own parts, so it can be looked at without KDE (test.py).
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

ColumnLayout {
    id: page
    required property var service       // fortnite.cpp
    property color ink
    property color dim
    property color good
    property color wait
    property color bad
    property real unit: 18
    readonly property var s: service.status
    readonly property bool known: s.uefi !== undefined

    // the next step: [headline, color, text, button, action]
    readonly property var step: {
        if (!known) return ["Looking at this PC", wait, "", "", ""]
        if (service.working) return ["Working", wait, "This can take a few minutes. The page may be closed.", "", ""]
        if (!s.uefi) return ["Not possible on this PC", bad, "It starts the old way (BIOS). Fortnite needs UEFI.", "", ""]
        if (s.old_card) return ["Not possible with this card", bad, "NVIDIA's current driver does not support it any more.", "", ""]
        if (s.no_start && !s.on) return ["Not possible on this PC yet", bad, "It only starts systems with Microsoft's key from 2023. The signed start file for NVIDIA cards does not have it yet.", "", ""]
        if (!(s.on && s.installed)) return ["Off", wait, `Turning it on downloads about ${s.nvidia ? "500" : "250"} MB and adds a second way to start. Your normal FloppaOS stays exactly as it is: it starts whenever Secure Boot is off.` + (s.nvidia ? "\n\nNew for NVIDIA cards and not yet tested on a real one. If there is no picture: turn Secure Boot off again and everything is as before." : ""), "Turn on Fortnite mode", "on"]
        if (s.error) return ["Something went wrong", bad, s.error, "Try again", "on"]
        if (s.own_key && !s.removing_key) return ["One key has to go", bad, "It was made for \"Secure Boot for the normal FloppaOS\". Without it, Secure Boot on always means Fortnite mode.", "Remove the key", "forget-key"]
        if (s.own_key) return ["Restart once", wait, "A blue screen appears. Press any key, choose \"Delete MOK\", Continue, Yes, type the code, then Reboot.", "Restart", "restart"]
        const missing = [["Secure Boot", s.secure_boot], ["TPM 2.0", s.tpm], ["IOMMU", s.iommu]].filter(x => !x[1]).map(x => x[0])
        if (missing.length) return ["Now the PC's settings", wait, "Turn on there: " + missing.join(", ") + ". Save and leave, often with F10. FloppaOS then starts in Fortnite mode by itself. To go back to the normal, faster FloppaOS, turn Secure Boot off again.", "Restart into the PC's settings", "firmware"]
        if (!s.running) return ["Ready", wait, "Restart, then you are in Fortnite mode.", "Restart into Fortnite mode", "next"]
        if (!(s.lockdown && s.kexec_off && s.bpf) || s.other_keys.length) return ["Not everything is right yet", bad, "The red ones show what is missing.", "", ""]
        return ["Everything Fortnite asks for is on", good, "Start it from the Epic Games Launcher. This is a beta from Epic, and FloppaOS is not on their list of tested systems: tell us if it still refuses.", "Open Epic Games", "epic"]
    }
    // [name, what it is, state, color]
    readonly property var parts: {
        if (!known) return []
        const l = [
            ["Secure Boot", "The PC only starts signed systems. A switch in the PC's settings (BIOS).", s.secure_boot ? "On" : "Off", s.secure_boot ? good : bad],
            ["TPM 2.0", "A security chip. AMD calls it fTPM, Intel PTT. A switch in the PC's settings.", s.tpm ? "On" : "Not found", s.tpm ? good : bad],
            ["IOMMU", "Keeps cheating hardware out of the memory. In the PC's settings: IOMMU or SVM on AMD, VT-d on Intel.", s.iommu ? "On" : "Not found", s.iommu ? good : bad],
            ["Signed kernel", `FloppaOS starts with ${s.nvidia ? "Ubuntu's kernel and NVIDIA driver, signed by Canonical" : "Fedora's kernel"}. Epic accepts ${s.nvidia ? "that" : "its"} signature.`, s.running ? "Running" : s.on && s.installed ? "Ready" : "Not set up", s.running || s.on && s.installed && !s.secure_boot ? good : s.on && s.installed ? wait : bad]]
        if (s.running) {
            const ok = s.lockdown && s.kexec_off && s.bpf
            l.push(["Kernel protection", "Lockdown, no kexec, BPF. That is what the Fortnite error messages are about.", ok ? "On" : "Incomplete", ok ? good : bad])
        }
        if (s.own_key || s.other_keys.length)
            l.push(["Keys", "A key made on this PC is stored in its start list. The anti-cheat does not accept that: " + (s.other_keys.length ? s.other_keys.join(", ") : "FloppaOS's own key for Secure Boot"), s.removing_key ? "Goes at the next start" : "Has to go", s.removing_key ? wait : bad])
        return l
    }

    // Secure Boot for the normal FloppaOS, the same way: [headline, color, text, button, action]
    readonly property var own: {
        if (!known || !s.uefi || !s.can_own || s.on) return null       // with Fortnite mode on, Secure Boot always means Fortnite mode
        if (service.working) return ["Working", wait, "This can take a few minutes. The page may be closed.", "", ""]
        if (s.own_key && s.secure_boot) return ["On", good, "FloppaOS and Windows both start with Secure Boot on. Nothing left to do.", "", ""]
        if (s.own_key) return ["Ready", wait, "FloppaOS can start with Secure Boot on. Now turn it on in the PC's settings.", "Restart into the PC's settings", "firmware"]
        if (s.own_set && s.own_code) return ["Restart once", wait, "A blue screen appears, press any key within 10 seconds. Then: \"Enroll MOK\", Continue, Yes, type this code, Reboot.", "Restart", "restart"]
        if (s.own_set) return ["Not confirmed yet", wait, "The blue screen was missed. Make a new code and try once more.", "New code", "own-code"]
        return ["Off", dim, "Only needed if Windows on this PC has games that want Secure Boot. Then it can stay on for both. It is no help for Fortnite on FloppaOS, that is Fortnite mode below.", "Set up", "own-key"]
    }

    spacing: unit

    component Tile: Rectangle {
        radius: 10
        color: Qt.alpha(page.ink, 0.045)
        border.color: Qt.alpha(page.ink, 0.12)
        Layout.fillWidth: true
    }

    QQC2.Label {
        Layout.fillWidth: true
        wrapMode: Text.Wrap
        color: page.dim
        text: "Secure Boot is a switch in the PC's settings (BIOS). FloppaOS does not need it. There are two reasons to use it, and only one of them can be set up at a time."
    }
    Tile {
        visible: page.own !== null
        implicitHeight: normal.implicitHeight + page.unit * 1.8
        ColumnLayout {
            id: normal
            anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: page.unit * 0.9 }
            spacing: page.unit * 0.5
            RowLayout {
                Layout.fillWidth: true
                QQC2.Label { Layout.fillWidth: true; text: "Secure Boot for the normal FloppaOS"; color: page.ink; font.pixelSize: page.unit * 1.15; font.weight: Font.DemiBold; elide: Text.ElideRight }
                QQC2.Label { text: page.own ? page.own[0] : ""; color: page.own ? page.own[1] : page.dim; font.weight: Font.DemiBold }
            }
            QQC2.Label { Layout.fillWidth: true; wrapMode: Text.Wrap; text: page.own ? page.own[2] : ""; color: page.dim }
            QQC2.Label { visible: page.own !== null && page.own[4] === "restart"; text: "Code: " + String(page.s.own_code || "").replace(/(....)/, "$1 "); color: page.wait; font.pixelSize: page.unit * 1.5; font.weight: Font.Bold }
            QQC2.Button { visible: page.own !== null && page.own[3] !== ""; text: page.own ? page.own[3] : ""; onClicked: page.service.act(page.own[4]) }
        }
    }
    QQC2.Label { Layout.topMargin: page.unit * 0.3; text: "Fortnite mode"; color: page.ink; font.pixelSize: page.unit * 1.15; font.weight: Font.DemiBold }
    QQC2.Label {
        Layout.fillWidth: true
        wrapMode: Text.Wrap
        color: page.dim
        text: "Epic's anti-cheat only lets Fortnite start on a PC that starts in a certain way. This sets it up. Secure Boot on: Fortnite mode. "
            + "Secure Boot off: the normal FloppaOS. Your apps, games and files are the same in both."
    }
    Tile {
        implicitHeight: now.implicitHeight + page.unit * 1.8
        ColumnLayout {
            id: now
            anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: page.unit * 0.9 }
            spacing: page.unit * 0.5
            RowLayout {
                spacing: page.unit * 0.6
                QQC2.Label { text: page.step[0]; color: page.step[1]; font.pixelSize: page.unit * 1.15; font.weight: Font.DemiBold }
                QQC2.BusyIndicator { visible: page.service.working || !page.known; running: visible; implicitWidth: page.unit * 1.4; implicitHeight: implicitWidth }
            }
            QQC2.Label { Layout.fillWidth: true; visible: text !== ""; wrapMode: Text.Wrap; text: page.step[2]; color: page.ink }
            QQC2.Label { Layout.fillWidth: true; visible: text !== ""; wrapMode: Text.Wrap; text: page.service.problem; color: page.bad }
            QQC2.Label { visible: page.service.code !== "" && page.s.own_key === true; text: "Code: " + page.service.code; color: page.wait; font.pixelSize: page.unit * 1.5; font.weight: Font.Bold }
            RowLayout {
                spacing: page.unit * 0.5
                visible: page.known && !page.service.working
                QQC2.Button { visible: page.step[3] !== ""; text: page.step[3]; onClicked: page.service.act(page.step[4]) }
                QQC2.Button { visible: page.s.on === true && !page.s.secure_boot; text: "Turn off and remove"; onClicked: page.service.act("off") }
            }
        }
    }
    GridLayout {
        Layout.fillWidth: true
        columns: page.width > page.unit * 56 ? 4 : page.width > page.unit * 30 ? 2 : 1
        columnSpacing: page.unit * 0.7
        rowSpacing: columnSpacing
        uniformCellWidths: true
        Repeater {
            model: page.parts
            Tile {
                id: part
                required property var modelData
                Layout.fillHeight: true
                implicitHeight: about.implicitHeight + page.unit * 1.6
                ColumnLayout {
                    id: about
                    anchors { left: parent.left; right: parent.right; top: parent.top; margins: page.unit * 0.8 }
                    spacing: page.unit * 0.3
                    RowLayout {
                        Layout.fillWidth: true
                        QQC2.Label { Layout.fillWidth: true; text: part.modelData[0]; color: page.ink; font.weight: Font.DemiBold; elide: Text.ElideRight }
                        QQC2.Label { text: part.modelData[2]; color: part.modelData[3]; font.weight: Font.DemiBold }
                    }
                    QQC2.Label { Layout.fillWidth: true; text: part.modelData[1]; color: page.dim; wrapMode: Text.Wrap }
                }
            }
        }
    }
}
