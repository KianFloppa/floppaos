// SPDX-License-Identifier: GPL-3.0-or-later
// Takes files that are dragged onto the desktop. Everything else (widgets, text) is left to who is below.
#pragma once
#include "desk.h"
#include <QJsonObject>
#include <QQuickItem>

class DropZone : public QQuickItem
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(Desk *desk MEMBER m_desk)
    Q_PROPERTY(qreal cellWidth MEMBER m_w)
    Q_PROPERTY(qreal cellHeight MEMBER m_h)
    Q_PROPERTY(qreal scrolled MEMBER m_scrolled)
    Q_PROPERTY(bool mirrored MEMBER m_mirrored)
    Q_PROPERTY(bool locked MEMBER m_locked)
    // the cell under the mouse while something is dragged over it, and the icon that would take it
    Q_PROPERTY(QPoint cell MEMBER m_cell NOTIFY overChanged)
    Q_PROPERTY(bool over MEMBER m_over NOTIFY overChanged)
    Q_PROPERTY(int into MEMBER m_into NOTIFY overChanged)
public:
    static constexpr QLatin1String ours{"application/x-floppaos-desktop"};
    explicit DropZone(QQuickItem *parent = nullptr);
Q_SIGNALS:
    void overChanged();

protected:
    void dragEnterEvent(QDragEnterEvent *e) override;
    void dragMoveEvent(QDragMoveEvent *e) override;
    void dragLeaveEvent(QDragLeaveEvent *e) override;
    void dropEvent(QDropEvent *e) override;

private:
    QPoint cellAt(QPointF p) const;
    bool look(QDropEvent *e);
    void leave();
    Desk *m_desk = nullptr;
    qreal m_w = 1, m_h = 1, m_scrolled = 0;
    bool m_mirrored = false, m_locked = false, m_over = false;
    QPoint m_cell;
    int m_into = -1;
    QJsonObject m_own;
};
