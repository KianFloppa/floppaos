// SPDX-License-Identifier: GPL-3.0-or-later
// Turns the list of ../../../ui/Entries.js into a menu of Plasma
.import org.kde.plasma.extras as Extras

const MENU = Qt.createComponent("Menu.qml")

function fill(menu, list) {
    for (const e of list) {
        const i = menu.entry.createObject(menu, { separator: !!e.line, section: !!e.head, text: (e.text ?? "").replace(/&/g, "&&"), icon: e.icon ?? "", enabled: !e.off, checkable: e.on !== undefined, checked: !!e.on })
        if (e.act) i.clicked.connect(e.act)
        menu.addMenuItem(i)
        if (e.sub) fill(MENU.createObject(menu, { visualParent: i.action }), e.sub)
    }
}
function build(parent, tile, list, edge) {
    const m = MENU.createObject(parent, { visualParent: tile, edge })
    fill(m, list)
    return m
}
function closed(menu) { return menu.status === Extras.Menu.Closed }
