// SPDX-License-Identifier: GPL-3.0-or-later
import org.floppaos.notifications

Host {
    id: host
    NotificationPanel {
        core: Notifications; menus: Menus
        open: host.open
        look: Look { u: host.u; accent: host.accent; ink: host.ink; dim: host.dim; hot: host.hot; picture: host.picture }
        onUsed: host.done()
    }
}
