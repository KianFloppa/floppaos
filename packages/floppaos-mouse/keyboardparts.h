// FloppaOS: finds the entries of KDE's Mouse page that belong to a keyboard. Many gaming keyboards (Wooting, for example)
// also report a small mouse, which their software can use, and media keys that count as a pointer.
// SPDX-License-Identifier: GPL-2.0-or-later
#pragma once
#include <QMap>
#include <QStringList>

// pointers: sysName -> name of what counts as a pointer; keyboards: names of what counts as a keyboard, but not as a pointer
inline QStringList keyboardParts(const QMap<QString, QString> &pointers, const QStringList &keyboards)
{
    using namespace Qt::StringLiterals;
    QStringList media, mice;
    for (const auto &[sys, name] : pointers.asKeyValueRange()) {
        if (name.endsWith(u" Consumer Control"_s) || name.endsWith(u" System Control"_s)) {
            media << sys;
        } else if (name.endsWith(u" Mouse"_s)) {
            const QString base = name.chopped(6), low = base.toLower();
            // the receiver of a wireless mouse looks the same, and that is a real mouse
            bool wireless = false;
            for (const auto &word : {u"receiver"_s, u"wireless"_s, u"dongle"_s, u"2.4g"_s, u"combo"_s, u"bluetooth"_s, u"unifying"_s}) {
                wireless = wireless || low.contains(word);
            }
            if (!wireless && (keyboards.contains(base) || keyboards.contains(base + u" Keyboard"_s))) {
                mice << sys;
            }
        }
    }
    // never an empty page: with no other mouse, the keyboard's one stays
    return media.size() + mice.size() < pointers.size() ? media + mice : media;
}
