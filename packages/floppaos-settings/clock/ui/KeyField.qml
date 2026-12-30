// SPDX-License-Identifier: GPL-2.0-or-later
// KDE's field for a key: click it, press the keys
import QtQuick
import org.kde.kquickcontrols as KQC

KQC.KeySequenceItem {
    property string keys
    signal chosen(string k)
    keySequence: keys
    onCaptureFinished: chosen(String(keySequence))
    onKeySequenceModified: if (String(keySequence) === "") chosen("")
}
