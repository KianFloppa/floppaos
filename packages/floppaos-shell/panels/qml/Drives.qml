// SPDX-License-Identifier: GPL-3.0-or-later
import org.floppaos.drives

Host {
    id: host
    readonly property Drives core: Drives { which: host.conf.which ?? "removable"; onOpened: host.done() }
    DrivesPanel {
        drives: core
        open: host.open
        look: Look { u: host.u; accent: host.accent; ink: host.ink; dim: host.dim; hot: host.hot; picture: host.picture }
    }
}
