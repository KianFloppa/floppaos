// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once
#include <Qt>
class QMenu;
class QQuickItem;

// Opens a menu next to something in the taskbar, on that side of it
void openMenu(QMenu *menu, QQuickItem *at, Qt::Edge side);
