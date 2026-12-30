// SPDX-License-Identifier: GPL-3.0-or-later
// The two choices are KDE's own (klipperrc), the core writes them there
import QtQuick
import QtQuick.Controls as QQC2
import org.floppaos.clipboard
import org.kde.kcmutils as KCM
import org.kde.kirigami as Kirigami

KCM.SimpleKCM {
    id: root
    signal configurationChanged()
    readonly property var s: Clipboard.state ?? ({})
    function saveConfig() { Clipboard.tell(["set", { max: most.value, keep: keep.checked }]) }
    Kirigami.FormLayout {
        QQC2.SpinBox { id: most; Kirigami.FormData.label: "Keep this many:"; from: 1; to: 2048; editable: true; value: root.s.max ?? 20; onValueModified: root.configurationChanged() }
        QQC2.CheckBox { id: keep; text: "Also after signing out"; checked: root.s.keep ?? true; onToggled: root.configurationChanged() }
        QQC2.Label { text: "What you pinned is kept on top of that. Passwords from password managers are never kept."; wrapMode: Text.Wrap; opacity: 0.7 }
    }
}
