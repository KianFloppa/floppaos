// SPDX-License-Identifier: GPL-3.0-or-later
#include "dropzone.h"
#include <KIO/DropJob>
#include <KIO/JobUiDelegateFactory>
#include <QCoreApplication>
#include <QJsonDocument>
#include <QMimeData>

using namespace Qt::StringLiterals;

DropZone::DropZone(QQuickItem *parent)
    : QQuickItem(parent)
{
    setFlag(ItemAcceptsDrops);
}

QPoint DropZone::cellAt(QPointF p) const
{
    const int x = int((m_mirrored ? width() - p.x() : p.x()) / std::max(m_w, 1.0)), y = int((p.y() + m_scrolled) / std::max(m_h, 1.0));
    return {std::max(x, 0), std::max(y, 0)};
}

void DropZone::leave()
{
    m_over = false;
    m_into = -1;
    m_own = {};
    Q_EMIT overChanged();
}

/// Where it would go; says whether it can be dropped here
bool DropZone::look(QDropEvent *e)
{
    m_cell = cellAt(e->position());
    m_over = true;
    m_into = m_desk->indexAt(m_cell.x(), m_cell.y());
    const Thing *t = m_desk->at(m_into);
    const bool here = m_own["view"_L1].toInt() == m_desk->view();
    // folders, programs and places take something; what is dragged itself does not
    if (t && (t->odd || t->broken || !(t->dir || t->kind == "Application"_L1 || (t->kind == "Link"_L1 && t->url.startsWith("trash:"_L1))) || (here && t->selected))) {
        m_into = -1;
    }
    Q_EMIT overChanged();
    return !(here && m_into < 0 && m_locked);
}

void DropZone::dragEnterEvent(QDragEnterEvent *e)
{
    // a widget may have an address too
    if (!m_desk || !m_desk->ready() || !e->mimeData()->hasUrls() || e->mimeData()->hasFormat(u"text/x-plasmoidservicename"_s) || e->mimeData()->hasFormat(u"text/x-plasmoidinstanceid"_s) || e->mimeData()->hasFormat(u"application/x-moz-tabbrowser-tab"_s)) {
        return e->ignore();
    }
    const QJsonObject o = QJsonDocument::fromJson(e->mimeData()->data(ours)).object();
    m_own = o["pid"_L1].toInteger() == QCoreApplication::applicationPid() ? o : QJsonObject();
    dragMoveEvent(e);
}

void DropZone::dragMoveEvent(QDragMoveEvent *e)
{
    if (look(e)) {
        e->acceptProposedAction();
    } else {
        e->ignore();
    }
}

void DropZone::dragLeaveEvent(QDragLeaveEvent *) { leave(); }

void DropZone::dropEvent(QDropEvent *e)
{
    if (!m_desk || !m_desk->ready() || !look(e)) {
        leave();
        return e->ignore();
    }
    const Thing *t = m_desk->at(m_into);
    const QPoint cell = m_cell;
    const QStringList keys = m_own["keys"_L1].toVariant().toStringList();
    const int from = m_own["view"_L1].toInt();
    // Ctrl and so on: a copy of it is wanted, not another place
    const bool plain = !(e->modifiers() & (Qt::ControlModifier | Qt::ShiftModifier | Qt::AltModifier));
    if (!t && plain && !m_own.isEmpty() && QUrl::fromLocalFile(m_own["path"_L1].toString()) == m_desk->folder()) {
        // our own icons: only their places are other ones, no file is touched
        if (from == m_desk->view()) {
            m_desk->moveBy(keys, cell.x() - m_own["col"_L1].toInt(), cell.y() - m_own["row"_L1].toInt());
        } else {
            m_desk->take(keys, cell);
        }
        e->setDropAction(Qt::IgnoreAction);
        e->accept();
        return leave();
    }
    // KIO asks what to do (move, copy, link), and what to do about names that are taken
    KIO::DropJob *job = KIO::drop(e, t ? m_desk->targetOf(*t) : m_desk->folder());
    job->setUiDelegate(KIO::createDefaultJobUiDelegate());
    m_desk->look(job);
    if (!t) {
        connect(job, &KIO::DropJob::itemCreated, m_desk, [d = m_desk, cell](const QUrl &u) {
            if (u.adjusted(QUrl::RemoveFilename | QUrl::StripTrailingSlash) == d->folder()) {
                d->take({QString::fromLatin1(u.fileName().toUtf8().toPercentEncoding(" ()+,=@&!$;:"))}, cell);
            }
        });
    }
    e->acceptProposedAction();
    leave();
}
