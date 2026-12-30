// SPDX-License-Identifier: GPL-3.0-or-later
// Tells KWin where the icon of a window is, so that a window that is minimized goes there. Only plasmashell can: it needs the surface of the taskbar.
#pragma once
#include <QRect>
#include <QString>
class QWindow;

namespace Place
{
void set(const QString &window, QWindow *bar, const QRect &at);
}
