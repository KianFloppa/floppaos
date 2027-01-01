// SPDX-License-Identifier: GPL-3.0-or-later
import org.floppaos.bluetooth

Host {
    id: host
    readonly property Bluetooth core: Bluetooth { }
    BluetoothPanel {
        bluetooth: core
        open: host.open
        look: Look { u: host.u; accent: host.accent; ink: host.ink; dim: host.dim; hot: host.hot; picture: host.picture }
    }
}
