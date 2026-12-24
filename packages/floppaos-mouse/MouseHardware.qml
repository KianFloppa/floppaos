// FloppaOS: DPI and polling rate of a Logitech mouse, saved for that mouse and applied at once (floppaos-mouse).
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.plasma.plasma5support as P5Support

Kirigami.FormGroup {
    id: hardware

    property var info: ({ found: false })
    property bool busy: false
    readonly property var dpiList: info.dpiList ?? []
    readonly property var rates: info.rates ?? []

    function hertz(name: string): int {
        const value = parseInt(name)
        return Math.round(name.endsWith("us") ? 1000000 / value : 1000 / value)
    }

    function nearest(value: int): int {
        return dpiList.reduce((best, c) => Math.abs(c - value) < Math.abs(best - value) ? c : best, dpiList[0])
    }

    function call(args: string) {
        busy = true
        runner.connectSource("floppaos-mouse " + args + " #" + Date.now())
    }

    Component.onCompleted: call("get")

    property P5Support.DataSource runner: P5Support.DataSource {
        engine: "executable"
        onNewData: (source, data) => {
            disconnectSource(source)
            hardware.busy = false
            try {
                hardware.info = JSON.parse(data["stdout"])
            } catch (e) {
                hardware.info = { found: false, reason: "The mouse could not be read." }
            }
        }
    }

    // never just empty: say why DPI and polling rate are missing
    Kirigami.FormEntry {
        visible: hardware.dpiList.length === 0 && hardware.rates.length === 0
        contentItem: RowLayout {
            Kirigami.FormData.label: "DPI and polling rate:"
            QQC2.Label {
                Layout.maximumWidth: Kirigami.Units.gridUnit * 20
                text: hardware.busy ? "Looking for your mouse…"
                    : hardware.info.found ? (hardware.info.name ?? "This mouse") + " does not offer them."
                    : hardware.info.reason ?? ""
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
            }
            QQC2.Button {
                visible: !hardware.busy
                text: "Try again"
                onClicked: hardware.call("get")
            }
        }
    }

    Kirigami.FormEntry {
        visible: hardware.dpiList.length > 0
        contentItem: RowLayout {
            Kirigami.FormData.label: "DPI:"
            QQC2.SpinBox {
                enabled: !hardware.busy
                editable: true
                from: hardware.dpiList.length ? hardware.dpiList[0] : 0
                to: hardware.dpiList.length ? hardware.dpiList[hardware.dpiList.length - 1] : 100000
                stepSize: 50
                value: hardware.info.dpi ?? 0
                textFromValue: (val) => val.toString()
                valueFromText: (text) => parseInt(text) || 0
                onValueModified: apply.restart()
                Timer {
                    id: apply
                    interval: 700
                    onTriggered: hardware.call("dpi " + hardware.nearest(parent.value))
                }
            }
            QQC2.Label {
                text: hardware.info.name ?? ""
                textFormat: Text.PlainText
                opacity: 0.7
            }
        }
    }

    Kirigami.FormEntry {
        visible: hardware.rates.length > 0
        contentItem: RowLayout {
            Kirigami.FormData.label: "Polling rate:"
            QQC2.ComboBox {
                enabled: !hardware.busy
                model: hardware.rates.map(r => hardware.hertz(r) + " Hz")
                currentIndex: hardware.rates.indexOf(hardware.info.rate ?? "")
                onActivated: index => hardware.call("rate " + hardware.rates[index])
            }
            QQC2.Label {
                text: hardware.rates.length ? "Maximum: " + Math.max(...hardware.rates.map(r => hardware.hertz(r))) + " Hz" : ""
                textFormat: Text.PlainText
                opacity: 0.7
            }
        }
    }
}
