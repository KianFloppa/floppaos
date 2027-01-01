// SPDX-License-Identifier: GPL-3.0-or-later
import org.floppaos.clipboard

Host {
    id: host
    ClipboardPanel {
        clipboard: Clipboard
        open: host.open
        look: Look { u: host.u; accent: host.accent; ink: host.ink; dim: host.dim; hot: host.hot; picture: host.picture }
        onUsed: host.done()
    }
}
