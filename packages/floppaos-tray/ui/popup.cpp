// SPDX-License-Identifier: GPL-3.0-or-later
#include "popup.h"
#include <QMenu>
#include <QGuiApplication>
#include <QPointer>
#include <QQuickItem>
#include <QQuickWindow>
#include <QTimer>
#include <QVariant>
#include <QWindow>

void openMenu(QMenu *menu, QQuickItem *at, Qt::Edge side)
{
    QQuickWindow *over = at ? at->window() : nullptr;
    if (!over) {
        return;
    }
    menu->setAttribute(Qt::WA_TranslucentBackground); // round corners
    menu->winId();
    QWindow *w = menu->windowHandle();
    w->setTransientParent(over);
    // On Wayland a program does not know where its windows are: it says next to what a menu opens, and the window manager finds the place.
    // These are the names by which Qt takes that
    const bool rtl = QGuiApplication::isRightToLeft(), flat = side == Qt::TopEdge || side == Qt::BottomEdge;
    const Qt::Edge begin = rtl ? Qt::RightEdge : Qt::LeftEdge, end = rtl ? Qt::LeftEdge : Qt::RightEdge;
    w->setProperty("_q_waylandPopupAnchorRect", at->mapRectToScene(at->boundingRect()).toRect());
    w->setProperty("_q_waylandPopupAnchor", QVariant::fromValue(Qt::Edges(side) | (flat ? begin : Qt::TopEdge)));
    w->setProperty("_q_waylandPopupGravity", QVariant::fromValue(Qt::Edges(side) | (flat ? end : Qt::BottomEdge)));
    // Qt believes that the button is still pressed when a menu opens over a window without focus: the next click would be lost
    QTimer::singleShot(0, at, [o = QPointer(over)] {
        if (o && o->mouseGrabberItem()) {
            o->mouseGrabberItem()->ungrabMouse();
        }
    });
    const QPointF corner(flat ? 0 : side == Qt::RightEdge ? at->width() : -menu->sizeHint().width(), side == Qt::BottomEdge ? at->height() : side == Qt::TopEdge ? -menu->sizeHint().height() : 0);
    menu->popup(at->mapToGlobal(corner).toPoint());
}
