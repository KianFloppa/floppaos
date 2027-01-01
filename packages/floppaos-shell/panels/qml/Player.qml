// SPDX-License-Identifier: GPL-3.0-or-later
import org.floppaos.player

Host {
    id: host
    readonly property Player core: Player { watch: host.open }
    PlayerPanel {
        player: core
        open: host.open
        look: Look { u: host.u; accent: host.accent; ink: host.ink; dim: host.dim; hot: host.hot; picture: host.picture }
    }
}
